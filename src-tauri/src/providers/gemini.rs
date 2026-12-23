use super::*;
use serde_json::json;

pub struct Gemini {
    pub base: String,
    pub http: reqwest::Client,
    pub key: String,
}

/// Major version from ids such as "gemini-3.6-flash". Thinking is configured differently from version 3 on.
fn generation(id: &str) -> Option<f32> {
    id.strip_prefix("gemini-")?.split('-').next()?.parse().ok()
}

#[async_trait]
impl Provider for Gemini {
    async fn models(&self) -> Result<Vec<ModelInfo>> {
        let mut out = vec![];
        let mut page = String::new();
        for _ in 0..10 {
            let mut q = vec![("pageSize", "200".to_string())];
            if !page.is_empty() {
                q.push(("pageToken", page.clone()));
            }
            let url = reqwest::Url::parse_with_params(&format!("{}/models", self.base), &q).map_err(|_| Error::invalid("Invalid endpoint."))?;
            let v = get_json(self.http.get(url).header("x-goog-api-key", &self.key)).await?;
            for m in v["models"].as_array().into_iter().flatten() {
                let id = m["name"].as_str().unwrap_or("").trim_start_matches("models/");
                let chat = m["supportedGenerationMethods"].as_array().is_some_and(|a| a.iter().any(|x| x == "generateContent"));
                let other = ["image", "tts", "embedding", "audio", "robotics", "computer-use", "live"].iter().any(|x| id.contains(x));
                if !chat || other || id.is_empty() {
                    continue;
                }
                let gemini = id.starts_with("gemini");
                out.push(ModelInfo {
                    id: id.into(),
                    name: m["displayName"].as_str().unwrap_or(id).into(),
                    caps: Caps {
                        streaming: true,
                        vision: gemini,
                        tools: gemini,
                        reasoning: m["thinking"] == true,
                        structured: gemini,
                        sampling: generation(id).is_none_or(|g| g < 3.6),
                        context: m["inputTokenLimit"].as_u64(),
                        max_output: m["outputTokenLimit"].as_u64(),
                        inferred: false,
                    },
                    ..Default::default()
                });
            }
            page = v["nextPageToken"].as_str().unwrap_or("").to_string();
            if page.is_empty() {
                break;
            }
        }
        Ok(out)
    }

    fn open(&self, r: Request) -> Result<Box<dyn Session>> {
        let contents = r
            .turns
            .iter()
            .map(|t| {
                let mut parts: Vec<Value> = t.images.iter().map(|i| json!({"inlineData":{"mimeType":i.mime,"data":i.data}})).collect();
                parts.push(json!({"text": t.text}));
                json!({"role": if t.assistant {"model"} else {"user"}, "parts": parts})
            })
            .collect();
        Ok(Box::new(Chat { base: self.base.clone(), http: self.http.clone(), key: self.key.clone(), r, contents }))
    }
}

struct Chat {
    base: String,
    http: reqwest::Client,
    key: String,
    r: Request,
    contents: Vec<Value>,
}

#[async_trait]
impl Session for Chat {
    async fn run(&mut self, tx: &UnboundedSender<Delta>) -> Result<Reply> {
        let r = &self.r;
        let max = if r.caps.reasoning { r.max_tokens.max(8192) } else { r.max_tokens };
        let max = r.caps.max_output.map_or(max, |m| max.min(m as u32));
        let mut g = json!({"maxOutputTokens": max});
        if r.caps.sampling {
            if let Some(t) = r.temperature {
                g["temperature"] = json!(t);
            }
            if let Some(t) = r.top_p {
                g["topP"] = json!(t);
            }
        }
        if r.caps.reasoning {
            let mut t = json!({"includeThoughts": true});
            if r.effort != "default" && generation(&r.model).is_some_and(|v| v >= 3.0) {
                t["thinkingLevel"] = json!(r.effort.to_uppercase());
            }
            g["thinkingConfig"] = t;
        }
        let mut body = json!({"contents": self.contents, "generationConfig": g});
        if !r.system.is_empty() {
            body["systemInstruction"] = json!({"parts":[{"text": r.system}]});
        }
        if r.caps.tools && !r.tools.is_empty() {
            let f: Vec<_> = r.tools.iter().map(|t| json!({"name":t.name,"description":t.description,"parametersJsonSchema":t.schema})).collect();
            body["tools"] = json!([{"functionDeclarations": f}]);
        }
        let url = format!("{}/models/{}:streamGenerateContent?alt=sse", self.base, r.model);
        let res = send(|| self.http.post(&url).header("x-goog-api-key", &self.key).json(&body)).await?;
        let mut s = sse::Lines::new(res);
        let mut out = Reply::default();
        let mut parts: Vec<Value> = vec![];
        let mut reason = None;
        while let Some(d) = s.data().await? {
            let v: Value = serde_json::from_str(&d)?;
            if !v["error"].is_null() {
                return Err(http_error(v["error"]["code"].as_u64().unwrap_or(500) as u16, &v.to_string()));
            }
            if let Some(b) = v["promptFeedback"]["blockReason"].as_str() {
                return Err(Error::provider("refused", format!("Gemini declined this request ({}).", b.to_lowercase())));
            }
            let c = &v["candidates"][0];
            for p in c["content"]["parts"].as_array().into_iter().flatten() {
                parts.push(p.clone());
                if let Some(t) = p["text"].as_str().filter(|t| !t.is_empty()) {
                    if p["thought"] == true {
                        let _ = tx.send(Delta::Reasoning(t.into()));
                    } else {
                        out.text += t;
                        let _ = tx.send(Delta::Text(t.into()));
                    }
                }
                if let Some(f) = p["functionCall"].as_object() {
                    out.calls.push(ToolCall {
                        id: f.get("id").and_then(Value::as_str).unwrap_or("").into(),
                        name: f.get("name").and_then(Value::as_str).unwrap_or("").into(),
                        args: Ok(f.get("args").cloned().filter(Value::is_object).unwrap_or(json!({}))),
                    });
                }
            }
            if let Some(u) = v["usageMetadata"].as_object() {
                let n = |k: &str| u.get(k).and_then(Value::as_u64);
                out.tokens_in = n("promptTokenCount");
                out.tokens_out = Some(n("candidatesTokenCount").unwrap_or(0) + n("thoughtsTokenCount").unwrap_or(0));
            }
            if let Some(f) = c["finishReason"].as_str() {
                reason = Some(f.to_string());
            }
        }
        match reason.as_deref() {
            Some("MAX_TOKENS") => {
                out.truncated = true;
                out.calls.clear();
            }
            Some("SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" | "SPII" | "RECITATION") if out.text.is_empty() => {
                return Err(Error::provider("refused", "Gemini stopped this reply because of its content rules."));
            }
            None if out.text.is_empty() && out.calls.is_empty() => {
                return Err(Error::provider("network", "The connection closed before the reply was complete."));
            }
            _ => {}
        }
        // Thought signatures travel with their parts and must be returned untouched.
        self.contents.push(json!({"role":"model","parts":parts}));
        Ok(out)
    }
    fn push_results(&mut self, results: Vec<ToolResult>) {
        let parts: Vec<_> = results
            .into_iter()
            .map(|r| {
                let key = if r.is_error { "error" } else { "output" };
                let mut f = json!({"name": r.name, "response": {key: r.content}});
                if !r.id.is_empty() {
                    f["id"] = json!(r.id);
                }
                json!({"functionResponse": f})
            })
            .collect();
        self.contents.push(json!({"role":"user","parts":parts}));
    }
}
