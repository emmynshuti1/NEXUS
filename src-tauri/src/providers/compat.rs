//! Chat Completions, the common language of LM Studio, llama.cpp, vLLM and hosted compatible services.
use super::*;
use serde_json::json;

pub struct Compat {
    pub base: String,
    pub http: reqwest::Client,
    pub key: Option<String>,
    pub lmstudio: bool,
    pub local: bool,
}

fn auth(rb: reqwest::RequestBuilder, key: &Option<String>) -> reqwest::RequestBuilder {
    match key {
        Some(k) => rb.bearer_auth(k),
        None => rb,
    }
}

pub fn lmstudio_models(v: &Value) -> Vec<ModelInfo> {
    v["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["type"] == "llm")
        .filter_map(|m| {
            let id = m["key"].as_str()?;
            let c = &m["capabilities"];
            let loaded = m["loaded_instances"].as_array().and_then(|a| a.first());
            Some(ModelInfo {
                id: id.into(),
                name: m["display_name"].as_str().unwrap_or(id).into(),
                size: m["size_bytes"].as_u64(),
                params: m["params_string"].as_str().map(Into::into),
                quant: m["quantization"]["name"].as_str().map(Into::into),
                family: m["architecture"].as_str().map(Into::into),
                loaded: loaded.is_some(),
                local: true,
                caps: Caps {
                    streaming: true,
                    vision: c["vision"] == true,
                    tools: c["trained_for_tool_use"] == true,
                    reasoning: c["reasoning"].is_object(),
                    structured: true,
                    sampling: true,
                    context: loaded.and_then(|l| l["config"]["context_length"].as_u64()).or(m["max_context_length"].as_u64()),
                    max_output: None,
                    inferred: false,
                },
            })
        })
        .collect()
}

#[async_trait]
impl Provider for Compat {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        if self.lmstudio {
            let root = self.base.trim_end_matches("/v1");
            if let Ok(v) = get_json(auth(self.http.get(format!("{root}/api/v1/models")), &self.key)).await {
                if v["models"].is_array() {
                    return Ok(lmstudio_models(&v));
                }
            }
        }
        let v = get_json(auth(self.http.get(format!("{}/models", self.base)), &self.key)).await?;
        let list = v["data"].as_array().ok_or_else(|| Error::provider("rejected", "This address is not an OpenAI-compatible API."))?;
        Ok(list
            .iter()
            .filter_map(|m| {
                let id = m["id"].as_str().filter(|i| !i.contains("embed"))?;
                let low = id.to_lowercase();
                let vision = ["vision", "-vl", "llava", "gemma-3", "gemma-4", "pixtral"].iter().any(|x| low.contains(x));
                Some(ModelInfo {
                    id: id.into(),
                    name: id.into(),
                    local: self.local,
                    caps: Caps {
                        streaming: true,
                        vision,
                        sampling: true,
                        context: m["max_model_len"].as_u64().or(m["meta"]["n_ctx"].as_u64()).or(m["meta"]["n_ctx_train"].as_u64()),
                        inferred: true,
                        ..Default::default()
                    },
                    ..Default::default()
                })
            })
            .collect())
    }

    fn open(&self, r: Request) -> Result<Box<dyn Session>> {
        let mut messages = vec![];
        if !r.system.is_empty() {
            messages.push(json!({"role":"system","content":r.system}));
        }
        for t in &r.turns {
            let content = if t.images.is_empty() {
                json!(t.text)
            } else {
                let mut c = vec![json!({"type":"text","text":t.text})];
                c.extend(t.images.iter().map(|i| json!({"type":"image_url","image_url":{"url":format!("data:{};base64,{}", i.mime, i.data)}})));
                json!(c)
            };
            messages.push(json!({"role": if t.assistant {"assistant"} else {"user"}, "content": content}));
        }
        Ok(Box::new(Chat { base: self.base.clone(), http: self.http.clone(), key: self.key.clone(), r, messages }))
    }
}

struct Chat {
    base: String,
    http: reqwest::Client,
    key: Option<String>,
    r: Request,
    messages: Vec<Value>,
}

#[async_trait]
impl Session for Chat {
    async fn run(&mut self, tx: &UnboundedSender<Delta>) -> Result<Reply> {
        let r = &self.r;
        let mut body =
            json!({"model": r.model, "messages": self.messages, "stream": true, "max_tokens": r.max_tokens, "stream_options": {"include_usage": true}});
        if let Some(t) = r.temperature {
            body["temperature"] = json!(t);
        }
        if let Some(t) = r.top_p {
            body["top_p"] = json!(t);
        }
        if r.caps.tools && !r.tools.is_empty() {
            body["tools"] = r
                .tools
                .iter()
                .map(|t| json!({"type":"function","function":{"name":t.name,"description":t.description,"parameters":t.schema}}))
                .collect::<Vec<_>>()
                .into();
        }
        let res = send(|| auth(self.http.post(format!("{}/chat/completions", self.base)), &self.key).json(&body)).await?;
        let mut s = sse::Lines::new(res);
        let mut out = Reply::default();
        let mut split = sse::ThinkSplitter::default();
        let mut parts: Vec<(String, String, String)> = vec![];
        let mut reason = None;
        // Small models often begin with empty lines, and some send an empty thought.
        let (mut thought, mut opening) = (false, sse::Opening::default());
        while let Some(d) = s.data().await? {
            let v: Value = serde_json::from_str(&d)?;
            if !v["error"].is_null() {
                return Err(http_error(500, &v.to_string()));
            }
            if let Some(u) = v["usage"].as_object() {
                out.tokens_in = u.get("prompt_tokens").and_then(Value::as_u64);
                out.tokens_out = u.get("completion_tokens").and_then(Value::as_u64);
            }
            let c = &v["choices"][0];
            let dl = &c["delta"];
            if let Some(t) = dl["reasoning_content"].as_str().or(dl["reasoning"].as_str()).filter(|t| !t.is_empty()) {
                thought |= !t.trim().is_empty();
                if thought {
                    let _ = tx.send(Delta::Reasoning(t.into()));
                }
            }
            for (think, t) in split.push(dl["content"].as_str().unwrap_or("")) {
                if think {
                    let _ = tx.send(Delta::Reasoning(t));
                } else {
                    let t = opening.push(&t);
                    if !t.is_empty() {
                        out.text += &t;
                        let _ = tx.send(Delta::Text(t));
                    }
                }
            }
            for tc in dl["tool_calls"].as_array().into_iter().flatten() {
                let i = tc["index"].as_u64().unwrap_or(0).min(63) as usize;
                while parts.len() <= i {
                    parts.push(Default::default());
                }
                let p = &mut parts[i];
                p.0 += tc["id"].as_str().unwrap_or("");
                p.1 += tc["function"]["name"].as_str().unwrap_or("");
                p.2 += tc["function"]["arguments"].as_str().unwrap_or("");
            }
            if let Some(f) = c["finish_reason"].as_str() {
                reason = Some(f.to_string());
            }
        }
        let last = match split.finish() { Some((false, t)) => opening.push(&t), _ => String::new() } + &opening.finish();
        if !last.is_empty() {
            out.text += &last;
            let _ = tx.send(Delta::Text(last));
        }
        if reason.is_none() && out.text.is_empty() && parts.is_empty() {
            return Err(Error::provider("network", "The connection closed before the reply was complete."));
        }
        out.truncated = reason.as_deref() == Some("length");
        let mut m = json!({"role":"assistant","content":out.text});
        if !parts.is_empty() && !out.truncated {
            for (i, p) in parts.iter_mut().enumerate() {
                if p.0.is_empty() {
                    p.0 = format!("call_{i}");
                }
            }
            m["tool_calls"] =
                parts.iter().map(|p| json!({"id":p.0,"type":"function","function":{"name":p.1,"arguments":p.2}})).collect::<Vec<_>>().into();
            out.calls = parts.into_iter().map(|p| ToolCall { id: p.0, name: p.1, args: parse_args(&p.2) }).collect();
        }
        self.messages.push(m);
        Ok(out)
    }
    fn push_results(&mut self, results: Vec<ToolResult>) {
        self.messages.extend(results.into_iter().map(|r| json!({"role":"tool","tool_call_id":r.id,"content":r.content})));
    }
}
