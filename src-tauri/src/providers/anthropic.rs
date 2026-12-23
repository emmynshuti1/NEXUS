//! Claude through Anthropic's official Rust SDK, which handles retries, stream decoding and message assembly.
use super::*;
use ::anthropic::{
    types::models::ModelListParams,
    types::messages::{
        Base64ImageSourceMediaType, ContentBlock, ContentBlockDelta, ContentBlockParam, EffortLevel, ImageBlockParam, MessageCreateParams,
        MessageParam, OutputConfig, StopReason, ThinkingConfigAdaptive, ThinkingDisplayMode, Tool, ToolInputSchema, ToolResultBlockParam,
    },
    ApiErrorKind, CallError, Client, StreamError,
};
use base64::{engine::general_purpose::STANDARD, Engine};

pub struct Anthropic {
    client: Client,
}

impl Anthropic {
    pub fn new(base: &str, key: String) -> Result<Self> {
        let client = Client::builder()
            .api_key(key)
            .base_url(base)
            .connect_timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|_| Error::invalid("The Claude connection settings are not valid."))?;
        Ok(Self { client })
    }
}

fn from_kind(k: ApiErrorKind, msg: &str) -> Error {
    let status = match k {
        ApiErrorKind::Authentication => 401,
        ApiErrorKind::PermissionDenied => 403,
        ApiErrorKind::PaymentRequired => 402,
        ApiErrorKind::NotFound => 404,
        ApiErrorKind::RequestTimeout => 408,
        ApiErrorKind::ContentTooLarge => 413,
        ApiErrorKind::RateLimit => 429,
        ApiErrorKind::BadRequest | ApiErrorKind::UnprocessableEntity => 400,
        _ => 503,
    };
    http_error(status, &serde_json::json!({"error":{"message": msg}}).to_string())
}

fn call_error(e: CallError) -> Error {
    match e {
        CallError::Api(e) => from_kind(e.kind(), &e.to_string()),
        CallError::Timeout(_) => Error::provider("timeout", "Claude took too long to respond."),
        CallError::Connection(_) => Error::provider("network", "Could not connect to Anthropic. Check your internet connection."),
        e => Error::provider("rejected", redact(&e.to_string())),
    }
}

fn stream_error(e: StreamError) -> Error {
    match e {
        StreamError::Event(e) => from_kind(e.kind(), &e.to_string()),
        StreamError::Timeout(_) => Error::provider("timeout", "Claude stopped responding."),
        StreamError::Connection(_) => Error::provider("network", "The connection closed before the reply was complete."),
        e => Error::provider("rejected", redact(&e.to_string())),
    }
}

/// Capabilities as published by the Models API.
pub fn caps(v: &Value) -> Caps {
    let c = &v["capabilities"];
    let on = |x: &Value| x["supported"] == true;
    Caps {
        streaming: true,
        vision: on(&c["image_input"]),
        tools: true,
        reasoning: on(&c["thinking"]["types"]["adaptive"]),
        structured: on(&c["structured_outputs"]),
        // Current Claude models reject temperature and top_p.
        sampling: false,
        context: v["max_input_tokens"].as_u64(),
        max_output: v["max_tokens"].as_u64(),
        inferred: c.is_null(),
    }
}

#[async_trait]
impl Provider for Anthropic {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        let mut pager = self.client.models().list(ModelListParams::new()).auto_pager();
        let mut out = vec![];
        while let Some(m) = pager.try_next().await.map_err(call_error)? {
            let v = serde_json::to_value(&m)?;
            if v["lifecycle"] == "retired" {
                continue;
            }
            out.push(ModelInfo { id: m.id.clone(), name: m.display_name.clone(), family: Some("claude".into()), caps: caps(&v), ..Default::default() });
        }
        Ok(out)
    }

    fn open(&self, r: Request) -> Result<Box<dyn Session>> {
        let mut msgs = vec![];
        for t in &r.turns {
            if t.assistant {
                msgs.push(MessageParam::assistant(t.text.as_str()));
                continue;
            }
            let mut parts: Vec<ContentBlockParam> = vec![];
            for i in &t.images {
                let mt = match i.mime.as_str() {
                    "image/png" => Base64ImageSourceMediaType::Png,
                    "image/gif" => Base64ImageSourceMediaType::Gif,
                    "image/webp" => Base64ImageSourceMediaType::WebP,
                    _ => Base64ImageSourceMediaType::Jpeg,
                };
                let bytes = STANDARD.decode(&i.data).map_err(|_| Error::invalid("An attached image is damaged."))?;
                parts.push(ImageBlockParam::from_bytes(bytes, mt).into());
            }
            parts.push(ContentBlockParam::text(t.text.as_str()));
            msgs.push(MessageParam::user(parts));
        }
        let max = r.max_tokens.max(if r.caps.reasoning { 16_000 } else { 0 });
        let max = r.caps.max_output.map_or(max, |m| max.min(m as u32));
        let mut p = MessageCreateParams::new(r.model.as_str(), msgs, max as _);
        if !r.system.is_empty() {
            p = p.system(r.system.as_str());
        }
        if r.caps.reasoning {
            p = p.thinking(ThinkingConfigAdaptive::new().display(ThinkingDisplayMode::Summarized));
            let e = match r.effort.as_str() {
                "low" => Some(EffortLevel::Low),
                "medium" => Some(EffortLevel::Medium),
                "high" => Some(EffortLevel::High),
                _ => None,
            };
            if let Some(e) = e {
                p = p.output_config(OutputConfig::new().effort(e));
            }
        }
        for t in &r.tools {
            let schema = ToolInputSchema::try_from(t.schema.clone()).map_err(|_| Error::Other(format!("Tool {} has an invalid schema.", t.name)))?;
            p = p.add_tool(Tool::new(t.name, schema).description(t.description).eager_input_streaming(true));
        }
        Ok(Box::new(Chat { client: self.client.clone(), params: p }))
    }
}

struct Chat {
    client: Client,
    params: MessageCreateParams,
}

#[async_trait]
impl Session for Chat {
    async fn run(&mut self, tx: &UnboundedSender<Delta>) -> Result<Reply> {
        let mut stream = self.client.messages().create_stream(&self.params).accumulate().await.map_err(call_error)?;
        while let Some(ev) = stream.try_next().await.map_err(stream_error)? {
            if let Some(t) = ev.text_delta() {
                let _ = tx.send(Delta::Text(t.to_string()));
            } else if let ::anthropic::types::messages::MessageStreamEvent::ContentBlockDelta(d) = &ev {
                if let ContentBlockDelta::Thinking(t) = &d.delta {
                    let _ = tx.send(Delta::Reasoning(t.thinking.clone()));
                }
            }
        }
        let mut m = stream.final_message().await.map_err(stream_error)?;
        let mut out = Reply {
            text: m.text().to_string(),
            tokens_in: Some(m.usage.input_tokens as u64),
            tokens_out: Some(m.usage.output_tokens as u64),
            ..Default::default()
        };
        match &m.stop_reason {
            Some(StopReason::ToolUse) => {
                out.calls = m
                    .tool_uses()
                    .map(|c| ToolCall {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        args: if c.input.is_object() { Ok(c.input.clone()) } else { Err(c.input.to_string()) },
                    })
                    .collect();
            }
            Some(StopReason::MaxTokens | StopReason::ModelContextWindowExceeded) => out.truncated = true,
            Some(StopReason::Refusal) => return Err(Error::provider("refused", "Claude declined this request.")),
            _ => {}
        }
        m.content.retain(|b| !matches!(b, ContentBlock::Text(t) if t.text.is_empty()));
        self.params = self.params.clone().add_message(m);
        Ok(out)
    }
    fn push_results(&mut self, results: Vec<ToolResult>) {
        let blocks: Vec<ToolResultBlockParam> =
            results.into_iter().map(|r| ToolResultBlockParam::new(r.id).content(r.content).is_error(r.is_error)).collect();
        self.params = self.params.clone().add_message(MessageParam::user(blocks));
    }
}
