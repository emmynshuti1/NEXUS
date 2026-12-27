use super::*;
use serde_json::json;

pub struct Ollama {
    pub base: String,
    pub http: reqwest::Client,
    pub local: bool,
}

pub fn caps_from_show(v: &Value) -> Caps {
    let has = |c: &str| v["capabilities"].as_array().is_some_and(|a| a.iter().any(|x| x == c));
    let context = v["model_info"].as_object().and_then(|m| m.iter().find(|(k, _)| k.ends_with(".context_length")).and_then(|(_, v)| v.as_u64()));
    Caps {
        streaming: true,
        vision: has("vision"),
        tools: has("tools"),
        reasoning: has("thinking"),
        structured: true,
        sampling: true,
        context,
        max_output: None,
        inferred: false,
    }
}

impl Ollama {
    pub async fn caps(&self, model: &str) -> Result<Caps> {
        let v = get_json(self.http.post(format!("{}/api/show", self.base)).json(&json!({"model": model}))).await?;
        Ok(caps_from_show(&v))
    }
}

#[async_trait]
impl Provider for Ollama {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        let v = get_json(self.http.get(format!("{}/api/tags", self.base))).await?;
        let running = get_json(self.http.get(format!("{}/api/ps", self.base))).await.unwrap_or_default();
        let loaded: Vec<String> =
            running["models"].as_array().map(|a| a.iter().filter_map(|m| m["name"].as_str().map(str::to_string)).collect()).unwrap_or_default();
        let mut out = vec![];
        for m in v["models"].as_array().into_iter().flatten() {
            let Some(id) = m["name"].as_str() else { continue };
            let remote = !self.local || m["remote_host"].is_string() || id.ends_with(":cloud") || id.ends_with("-cloud");
            out.push(ModelInfo {
                id: id.into(),
                name: id.into(),
                size: m["size"].as_u64(),
                params: m["details"]["parameter_size"].as_str().filter(|s| !s.is_empty()).map(Into::into),
                quant: m["details"]["quantization_level"].as_str().filter(|s| !s.is_empty()).map(Into::into),
                family: m["details"]["family"].as_str().map(Into::into),
                loaded: loaded.iter().any(|l| l == id),
                local: !remote,
                caps: self.caps(id).await.unwrap_or(Caps { streaming: true, sampling: true, inferred: true, ..Default::default() }),
            });
        }
        // Embedding models cannot hold a conversation.
        out.retain(|m| !m.id.contains("embed"));
        Ok(out)
    }

    fn open(&self, r: Request) -> Result<Box<dyn Session>> {
        let mut messages = vec![];
        if !r.system.is_empty() {
            messages.push(json!({"role":"system","content":r.system}));
        }
        for t in &r.turns {
            let mut m = json!({"role": if t.assistant {"assistant"} else {"user"}, "content": t.text});
            if !t.images.is_empty() {
                m["images"] = t.images.iter().map(|i| i.data.clone()).collect::<Vec<_>>().into();
            }
            messages.push(m);
        }
        Ok(Box::new(Chat { base: self.base.clone(), http: self.http.clone(), r, messages }))
    }
}

struct Chat {
    base: String,
    http: reqwest::Client,
    r: Request,
    messages: Vec<Value>,
}

impl Chat {
    fn body(&self) -> Value {
        let r = &self.r;
        let ctx = r.caps.context.map_or(r.context_tokens, |c| r.context_tokens.min(c.min(u32::MAX as u64) as u32));
        let mut options = json!({"num_ctx": ctx, "num_predict": r.max_tokens});
        if let Some(t) = r.temperature {
            options["temperature"] = json!(t);
        }
        if let Some(t) = r.top_p {
            options["top_p"] = json!(t);
        }
        if let Some(n) = r.gpu_layers {
            options["num_gpu"] = json!(n);
        }
        let keep = r.keep_alive.parse::<i64>().map(|n| json!(n)).unwrap_or(json!(r.keep_alive));
        let mut b = json!({"model": r.model, "messages": self.messages, "stream": true, "options": options, "keep_alive": keep});
        if r.caps.tools && !r.tools.is_empty() {
            b["tools"] = r
                .tools
                .iter()
                .map(|t| json!({"type":"function","function":{"name":t.name,"description":t.description,"parameters":t.schema}}))
                .collect::<Vec<_>>()
                .into();
        }
        if r.caps.reasoning {
            match r.effort.as_str() {
                "low" => b["think"] = json!(false),
                "medium" | "high" => b["think"] = json!(true),
                _ => {}
            }
        }
        b
    }
}

#[async_trait]
impl Session for Chat {
    async fn run(&mut self, tx: &UnboundedSender<Delta>) -> Result<Reply> {
        let body = self.body();
        let res = send(|| self.http.post(format!("{}/api/chat", self.base)).json(&body)).await?;
        let mut lines = sse::Lines::new(res);
        let mut out = Reply::default();
        let mut raw_calls = vec![];
        let (mut split, mut opening) = (sse::ThinkSplitter::default(), sse::Opening::default());
        let mut finished = false;
        while let Some(l) = lines.next().await? {
            if l.trim().is_empty() {
                continue;
            }
            let v: Value = serde_json::from_str(&l)?;
            if let Some(e) = v["error"].as_str() {
                return Err(http_error(if e.contains("not found") { 404 } else { 500 }, &json!({"error": e}).to_string()));
            }
            let m = &v["message"];
            if let Some(t) = m["thinking"].as_str().filter(|t| !t.is_empty()) {
                let _ = tx.send(Delta::Reasoning(t.into()));
            }
            for (think, t) in split.push(m["content"].as_str().unwrap_or("")) {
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
            for c in m["tool_calls"].as_array().into_iter().flatten() {
                let f = &c["function"];
                let args = match &f["arguments"] {
                    Value::Object(_) => Ok(f["arguments"].clone()),
                    Value::String(s) => parse_args(s),
                    _ => Ok(json!({})),
                };
                let id = c["id"].as_str().map(str::to_string).unwrap_or_else(|| format!("call_{}", out.calls.len()));
                out.calls.push(ToolCall { id, name: f["name"].as_str().unwrap_or("").into(), args });
                raw_calls.push(c.clone());
            }
            if v["done"] == true {
                finished = true;
                out.tokens_in = v["prompt_eval_count"].as_u64();
                out.tokens_out = v["eval_count"].as_u64();
                out.truncated = v["done_reason"] == "length";
            }
        }
        let last = match split.finish() { Some((false, t)) => opening.push(&t), _ => String::new() } + &opening.finish();
        if !last.is_empty() {
            out.text += &last;
            let _ = tx.send(Delta::Text(last));
        }
        if !finished {
            return Err(Error::provider("network", "The local model stopped before finishing. It may have run out of memory."));
        }
        let mut m = json!({"role":"assistant","content":out.text});
        if !raw_calls.is_empty() {
            m["tool_calls"] = raw_calls.into();
        }
        self.messages.push(m);
        Ok(out)
    }
    fn push_results(&mut self, results: Vec<ToolResult>) {
        self.messages.extend(results.into_iter().map(|r| json!({"role":"tool","tool_name":r.name,"content":r.content})));
    }
}
