//! Protocol tests against a local mock server. They prove the adapters, not the live services.
use super::*;
use serde_json::json;
use wiremock::{matchers::*, Mock, MockServer, ResponseTemplate};

fn cfg(kind: &str, base: String) -> Config {
    Config { id: "t".into(), kind: kind.into(), name: kind.into(), base_url: base }
}
fn provider(kind: &str, base: String) -> Box<dyn Provider> {
    build(&cfg(kind, base), Some("test-key".into()), reqwest::Client::new()).unwrap()
}
fn request(tools: bool) -> Request {
    Request {
        model: "m".into(),
        caps: Caps { tools: true, vision: true, sampling: true, ..Default::default() },
        system: "sys".into(),
        turns: vec![Turn { assistant: false, text: "hi".into(), images: vec![Image { mime: "image/png".into(), data: "aGk=".into() }] }],
        tools: if tools { vec![ToolSpec { name: "get_system_status", description: "d", schema: json!({"type":"object","properties":{}}) }] } else { vec![] },
        temperature: Some(0.5),
        max_tokens: 1000,
        effort: "default".into(),
        context_tokens: 8192,
        keep_alive: "5m".into(),
        ..Default::default()
    }
}
fn sse(events: &[Value]) -> ResponseTemplate {
    let b: String = events.iter().map(|e| format!("event: {}\ndata: {e}\n\n", e["type"].as_str().unwrap_or("message"))).collect();
    ResponseTemplate::new(200).set_body_raw(b, "text/event-stream")
}
async fn text(s: &mut Box<dyn Session>) -> (Result<Reply>, String, String) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let r = s.run(&tx).await;
    drop(tx);
    let (mut t, mut k) = (String::new(), String::new());
    while let Some(d) = rx.recv().await {
        match d {
            Delta::Text(x) => t += &x,
            Delta::Reasoning(x) => k += &x,
        }
    }
    (r, t, k)
}
fn result() -> Vec<ToolResult> {
    vec![ToolResult { id: "c1".into(), name: "get_system_status".into(), content: "CPU 12%".into(), is_error: false }]
}
/// First request answers with a tool call, the second with text.
async fn two(s: &MockServer, first: ResponseTemplate, second: ResponseTemplate) {
    Mock::given(method("POST")).respond_with(first).up_to_n_times(1).with_priority(1).mount(s).await;
    Mock::given(method("POST")).respond_with(second).mount(s).await;
}
async fn body(s: &MockServer, i: usize) -> Value {
    s.received_requests().await.unwrap()[i].body_json().unwrap()
}
async fn round_trip(kind: &str, base: String) -> Reply {
    let mut s = provider(kind, base).open(request(true)).unwrap();
    let (r, ..) = text(&mut s).await;
    let r = r.unwrap();
    assert_eq!(r.calls.len(), 1, "{kind}");
    assert_eq!(r.calls[0].name, "get_system_status");
    assert!(r.calls[0].args.as_ref().unwrap().is_object());
    s.push_results(result());
    let (r, t, _) = text(&mut s).await;
    assert_eq!(t, "All good", "{kind}");
    r.unwrap()
}

#[tokio::test]
async fn openai_tools_and_privacy() {
    let s = MockServer::start().await;
    let call = json!({"type":"function_call","id":"f","call_id":"c1","name":"get_system_status","arguments":"{}"});
    let think = json!({"type":"reasoning","id":"r","encrypted_content":"zzz","summary":[]});
    two(
        &s,
        sse(&[json!({"type":"response.completed","response":{"status":"completed","output":[think, call],"usage":{"input_tokens":5,"output_tokens":2}}})]),
        sse(&[
            json!({"type":"response.output_text.delta","delta":"All "}),
            json!({"type":"response.output_text.delta","delta":"good"}),
            json!({"type":"response.completed","response":{"status":"completed","output":[],"usage":{"input_tokens":9,"output_tokens":3}}}),
        ]),
    )
    .await;
    let r = round_trip("openai", s.uri()).await;
    assert_eq!((r.tokens_in, r.tokens_out), (Some(9), Some(3)));
    let b = body(&s, 1).await;
    assert_eq!(b["store"], false);
    let i = b["input"].as_array().unwrap();
    // reasoning is replayed untouched, ahead of the call it belongs to
    assert_eq!((&i[1]["encrypted_content"], &i[2]["call_id"], &i[3]["type"]), (&json!("zzz"), &json!("c1"), &json!("function_call_output")));
    let h = &s.received_requests().await.unwrap()[0];
    assert_eq!(h.headers["authorization"], "Bearer test-key");
    assert!(h.url.query().is_none());
}

#[tokio::test]
async fn anthropic_tools_through_the_sdk() {
    let s = MockServer::start().await;
    let start = json!({"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"m","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":7,"output_tokens":1}}});
    let end = |r: &str| [json!({"type":"content_block_stop","index":0}), json!({"type":"message_delta","delta":{"stop_reason":r,"stop_sequence":null},"usage":{"output_tokens":4}}), json!({"type":"message_stop"})];
    let mut a = vec![start.clone(), json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"c1","name":"get_system_status","input":{}}}), json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{}"}})];
    a.extend(end("tool_use"));
    let mut b = vec![start, json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}), json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"All good"}})];
    b.extend(end("end_turn"));
    two(&s, sse(&a), sse(&b)).await;
    let r = round_trip("anthropic", s.uri()).await;
    assert_eq!((r.text.as_str(), r.tokens_out), ("All good", Some(4)));
    let q = body(&s, 1).await;
    assert!(q.get("temperature").is_none(), "current Claude models reject sampling parameters");
    let m = q["messages"].as_array().unwrap();
    assert_eq!((&m[1]["content"][0]["type"], &m[2]["content"][0]["tool_use_id"]), (&json!("tool_use"), &json!("c1")));
    assert_eq!(s.received_requests().await.unwrap()[0].headers["authorization"], "Bearer test-key");
}

#[tokio::test]
async fn gemini_tools_keep_signatures() {
    let s = MockServer::start().await;
    two(
        &s,
        sse(&[json!({"candidates":[{"content":{"role":"model","parts":[{"functionCall":{"id":"c1","name":"get_system_status","args":{}},"thoughtSignature":"sig"}]},"finishReason":"STOP"}]})]),
        sse(&[json!({"candidates":[{"content":{"parts":[{"text":"plan","thought":true},{"text":"All good"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":4,"candidatesTokenCount":2,"thoughtsTokenCount":3}})]),
    )
    .await;
    let r = round_trip("gemini", s.uri()).await;
    assert_eq!((r.tokens_in, r.tokens_out), (Some(4), Some(5)));
    let b = body(&s, 1).await;
    assert_eq!(b["contents"][1]["parts"][0]["thoughtSignature"], "sig");
    assert_eq!(b["contents"][2]["parts"][0]["functionResponse"]["response"]["output"], "CPU 12%");
    let q = &s.received_requests().await.unwrap()[0];
    assert!(!q.url.as_str().contains("test-key"), "the key must not be in the address");
}

#[tokio::test]
async fn ollama_and_compatible_tools() {
    let s = MockServer::start().await;
    let nd = |v: &[Value]| ResponseTemplate::new(200).set_body_string(v.iter().map(|v| format!("{v}\n")).collect::<String>());
    two(
        &s,
        nd(&[json!({"message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"get_system_status","arguments":{}}}]},"done":false}), json!({"message":{"content":""},"done":true})]),
        nd(&[json!({"message":{"content":"All "},"done":false}), json!({"message":{"content":"good"},"done":true,"done_reason":"stop","prompt_eval_count":3,"eval_count":2})]),
    )
    .await;
    round_trip("ollama", s.uri()).await;
    let b = body(&s, 1).await;
    assert_eq!((&b["messages"][3]["role"], &b["messages"][3]["tool_name"], &b["options"]["num_ctx"]), (&json!("tool"), &json!("get_system_status"), &json!(8192)));

    let s = MockServer::start().await;
    let part = |d: Value, f: Value| json!({"choices":[{"delta":d,"finish_reason":f}]});
    two(
        &s,
        sse(&[
            part(json!({"tool_calls":[{"index":0,"id":"c1","function":{"name":"get_system_status","arguments":"{"}}]}), Value::Null),
            part(json!({"tool_calls":[{"index":0,"function":{"arguments":"}"}}]}), json!("tool_calls")),
        ]),
        sse(&[part(json!({"content":"<think>hm</think>All good"}), json!("stop")), json!({"choices":[],"usage":{"prompt_tokens":1,"completion_tokens":2}})]),
    )
    .await;
    let r = round_trip("compatible", s.uri()).await;
    assert_eq!(r.tokens_out, Some(2));
    assert_eq!(body(&s, 1).await["messages"][3]["tool_call_id"], "c1");
}

#[tokio::test]
async fn failures_are_named_for_every_provider() {
    for kind in ["openai", "anthropic", "gemini", "ollama", "compatible"] {
        for (status, want) in [(401u16, "auth"), (404, "model_not_found")] {
            let s = MockServer::start().await;
            Mock::given(any()).respond_with(ResponseTemplate::new(status).set_body_json(json!({"type":"error","error":{"type":"x","message":"nope"}}))).mount(&s).await;
            let mut c = provider(kind, s.uri()).open(request(false)).unwrap();
            assert_eq!(text(&mut c).await.0.unwrap_err().code(), want, "{kind} {status}");
        }
        // nothing is listening on this port
        let mut c = provider(kind, "http://127.0.0.1:9".into()).open(request(false)).unwrap();
        assert_eq!(text(&mut c).await.0.unwrap_err().code(), "network", "{kind}");
    }
}

#[tokio::test]
async fn rate_limits_are_retried_only_when_short() {
    let s = MockServer::start().await;
    Mock::given(any()).respond_with(ResponseTemplate::new(429).insert_header("retry-after", "0")).up_to_n_times(1).with_priority(1).mount(&s).await;
    Mock::given(any()).respond_with(sse(&[json!({"choices":[{"delta":{"content":"ok"},"finish_reason":"stop"}]})])).mount(&s).await;
    let mut c = provider("compatible", s.uri()).open(request(false)).unwrap();
    assert_eq!(text(&mut c).await.0.unwrap().text, "ok");
    let s = MockServer::start().await;
    Mock::given(any()).respond_with(ResponseTemplate::new(429).insert_header("retry-after", "3600")).mount(&s).await;
    let mut c = provider("compatible", s.uri()).open(request(false)).unwrap();
    assert_eq!(text(&mut c).await.0.unwrap_err().code(), "rate_limited");
    assert_eq!(s.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn cut_off_replies_are_errors_and_long_ones_are_marked() {
    let s = MockServer::start().await;
    Mock::given(any()).respond_with(ResponseTemplate::new(200).set_body_string("{\"message\":{\"content\":\"half\"},\"done\":false}\n")).mount(&s).await;
    let mut c = provider("ollama", s.uri()).open(request(false)).unwrap();
    let (r, t, _) = text(&mut c).await;
    assert_eq!((r.unwrap_err().code(), t.as_str()), ("network", "half"));
    let s = MockServer::start().await;
    Mock::given(any()).respond_with(sse(&[json!({"choices":[{"delta":{"content":"long"},"finish_reason":"length"}]})])).mount(&s).await;
    let mut c = provider("compatible", s.uri()).open(request(false)).unwrap();
    assert!(text(&mut c).await.0.unwrap().truncated);
}

#[tokio::test]
async fn model_lists() {
    let s = MockServer::start().await;
    Mock::given(path("/api/tags")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"models":[{"name":"a:1b","size":5,"details":{"family":"a"}},{"name":"big:cloud","size":1,"details":{}},{"name":"nomic-embed-text","size":1,"details":{}}]}))).mount(&s).await;
    Mock::given(path("/api/show")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"capabilities":["completion","tools"],"model_info":{"a.context_length":4096}}))).mount(&s).await;
    let m = provider("ollama", s.uri()).models().await.unwrap();
    assert_eq!(m.len(), 2);
    assert!(m[0].local && m[0].caps.tools && !m[0].caps.vision && m[0].caps.context == Some(4096));
    assert!(!m[1].local, "cloud models listed by Ollama are not local");

    let s = MockServer::start().await;
    Mock::given(path("/v1/models")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"type":"model","id":"claude-x","display_name":"Claude X","created_at":"2026-01-01T00:00:00Z","max_input_tokens":1000000,"max_tokens":128000,
        "deprecated_at":null,"line":"opus","lifecycle":"active","capabilities":{"image_input":{"supported":true},"pdf_input":{"supported":true},"batch":{"supported":true},"citations":{"supported":true},"code_execution":{"supported":true},"structured_outputs":{"supported":true},"context_management":{"supported":true,"clear_thinking_20251015":null,"clear_tool_uses_20250919":null,"compact_20260112":null},"thinking":{"supported":true,"types":{"adaptive":{"supported":true},"enabled":{"supported":false}}},"effort":{"supported":true,"low":{"supported":true},"medium":{"supported":true},"high":{"supported":true},"xhigh":{"supported":true},"max":{"supported":true}}}}],"has_more":false,"first_id":null,"last_id":null}))).mount(&s).await;
    let m = provider("anthropic", s.uri()).models().await.unwrap();
    assert!(m[0].caps.vision && m[0].caps.reasoning && m[0].caps.context == Some(1_000_000) && !m[0].caps.inferred, "{:?}", m[0].caps);

    let s = MockServer::start().await;
    Mock::given(any()).respond_with(ResponseTemplate::new(200).set_body_string("<html>router login</html>")).mount(&s).await;
    assert_eq!(provider("compatible", s.uri()).models().await.unwrap_err().code(), "rejected");
}
