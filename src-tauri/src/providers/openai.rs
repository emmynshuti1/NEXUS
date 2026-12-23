//! OpenAI Responses API. `store` is always false: NEXUS keeps the history, OpenAI is not asked to.
use super::*;
use serde_json::json;

pub struct OpenAi {
    pub base: String,
    pub http: reqwest::Client,
    pub key: String,
}

/// The model list has ids only, so capabilities are inferred from the family and marked as such.
fn infer(id: &str) -> Option<Caps> {
    let chat = id.starts_with("gpt-") || id.starts_with("chatgpt") || (id.starts_with('o') && id[1..].starts_with(|c: char| c.is_ascii_digit()));
    const OTHER: &[&str] =
        &["audio", "realtime", "image", "tts", "transcribe", "embedding", "moderation", "search", "instruct", "live", "whisper", "translate"];
    if !chat || OTHER.iter().any(|x| id.contains(x)) {
        return None;
    }
    let reasoning = id.starts_with('o') || (id.starts_with("gpt-") && id[4..].chars().next().is_some_and(|c| ('5'..='9').contains(&c)));
    Some(Caps { streaming: true, vision: !id.starts_with("gpt-3"), tools: true, reasoning, structured: true, sampling: !reasoning, context: None, max_output: None, inferred: true })
}

#[async_trait]
impl Provider for OpenAi {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        let v = get_json(self.http.get(format!("{}/models", self.base)).bearer_auth(&self.key)).await?;
        let mut a: Vec<(i64, ModelInfo)> = v["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| {
                let id = m["id"].as_str()?;
                Some((m["created"].as_i64().unwrap_or(0), ModelInfo { id: id.into(), name: id.into(), caps: infer(id)?, ..Default::default() }))
            })
            .collect();
        a.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.id.cmp(&y.1.id)));
        Ok(a.into_iter().map(|x| x.1).collect())
    }

    fn open(&self, r: Request) -> Result<Box<dyn Session>> {
        let input = r
            .turns
            .iter()
            .map(|t| {
                if t.assistant {
                    return json!({"role":"assistant","content":t.text});
                }
                let mut c: Vec<Value> =
                    t.images.iter().map(|i| json!({"type":"input_image","image_url":format!("data:{};base64,{}", i.mime, i.data)})).collect();
                c.push(json!({"type":"input_text","text":t.text}));
                json!({"role":"user","content":c})
            })
            .collect();
        Ok(Box::new(Chat { base: self.base.clone(), http: self.http.clone(), key: self.key.clone(), r, input }))
    }
}

struct Chat {
    base: String,
    http: reqwest::Client,
    key: String,
    r: Request,
    input: Vec<Value>,
}

impl Chat {
    fn body(&self) -> Value {
        let r = &self.r;
        let mut b = json!({"model": r.model, "input": self.input, "stream": true, "store": false, "max_output_tokens": r.max_tokens});
        if !r.system.is_empty() {
            b["instructions"] = json!(r.system);
        }
        if !r.tools.is_empty() {
            b["tools"] = r
                .tools
                .iter()
                .map(|t| json!({"type":"function","name":t.name,"description":t.description,"parameters":t.schema,"strict":false}))
                .collect::<Vec<_>>()
                .into();
        }
        if r.caps.reasoning {
            // Reasoning tokens count towards the cap, so a small cap can end the reply before any text.
            b["max_output_tokens"] = json!(r.max_tokens.max(25_000));
            b["include"] = json!(["reasoning.encrypted_content"]);
            if r.effort != "default" {
                b["reasoning"] = json!({"effort": r.effort});
            }
        } else {
            if let Some(t) = r.temperature {
                b["temperature"] = json!(t);
            }
            if let Some(t) = r.top_p {
                b["top_p"] = json!(t);
            }
        }
        b
    }
}

#[async_trait]
impl Session for Chat {
    async fn run(&mut self, tx: &UnboundedSender<Delta>) -> Result<Reply> {
        let body = self.body();
        let res = send(|| self.http.post(format!("{}/responses", self.base)).bearer_auth(&self.key).json(&body)).await?;
        let mut s = sse::Lines::new(res);
        let mut out = Reply::default();
        let mut fin: Option<Value> = None;
        while let Some(d) = s.data().await? {
            let v: Value = serde_json::from_str(&d)?;
            match v["type"].as_str().unwrap_or("") {
                "response.output_text.delta" | "response.refusal.delta" => {
                    let t = v["delta"].as_str().unwrap_or("").to_string();
                    out.text += &t;
                    let _ = tx.send(Delta::Text(t));
                }
                "response.reasoning_summary_text.delta" => {
                    let _ = tx.send(Delta::Reasoning(v["delta"].as_str().unwrap_or("").into()));
                }
                "response.completed" | "response.incomplete" => fin = Some(v["response"].clone()),
                "response.failed" => return Err(http_error(500, &json!({"error": v["response"]["error"]}).to_string())),
                "error" => {
                    let limited = v["code"].as_str().is_some_and(|c| c.contains("rate_limit"));
                    return Err(http_error(if limited { 429 } else { 500 }, &v.to_string()));
                }
                _ => {}
            }
        }
        let f = fin.ok_or_else(|| Error::provider("network", "The connection closed before the reply was complete."))?;
        out.truncated = f["status"] == "incomplete";
        out.tokens_in = f["usage"]["input_tokens"].as_u64();
        out.tokens_out = f["usage"]["output_tokens"].as_u64();
        for item in f["output"].as_array().into_iter().flatten() {
            if item["type"] == "function_call" && !out.truncated {
                out.calls.push(ToolCall {
                    id: item["call_id"].as_str().unwrap_or("").into(),
                    name: item["name"].as_str().unwrap_or("").into(),
                    args: parse_args(item["arguments"].as_str().unwrap_or("")),
                });
            }
            self.input.push(item.clone());
        }
        Ok(out)
    }
    fn push_results(&mut self, results: Vec<ToolResult>) {
        self.input.extend(results.into_iter().map(|r| json!({"type":"function_call_output","call_id":r.id,"output":r.content})));
    }
}

#[cfg(test)]
mod tests {
    use super::infer;
    #[test]
    fn only_chat_models_are_offered() {
        assert!(infer("gpt-6.2-sol").unwrap().reasoning && !infer("gpt-6.2-sol").unwrap().sampling);
        assert!(infer("gpt-4o").unwrap().sampling && infer("o3").unwrap().reasoning);
        for id in ["gpt-4o-audio-preview", "text-embedding-3-large", "whisper-1", "gpt-image-1", "omni-moderation-latest"] {
            assert!(infer(id).is_none(), "{id}");
        }
    }
}
