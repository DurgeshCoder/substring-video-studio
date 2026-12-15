//! Optional AI providers (Anthropic, OpenAI, Gemini, local Ollama) behind one
//! structured-JSON call. Only transcript *text* is ever sent, never media, and
//! only after the creator's consent (enforced by ai_service). Replies are
//! untrusted data: parsed as JSON, validated and sanitised, never executed.

pub mod keys;
pub mod tasks;

use crate::error::{AppError, AppResult};
use serde_json::{Value, json};
use std::time::Duration;

pub const ANTHROPIC_VERSION: &str = "2026-10-21";
pub const DEFAULT_ANTHROPIC_MODEL: &str = "claude-opus-5-5";
const MAX_ATTEMPTS: u32 = 3;
const MAX_RETRY_WAIT_S: u64 = 60;

#[derive(Clone, Debug)]
pub struct AiConfig {
    pub provider: String,
    pub model: String,
    /// Ollama only (validated to be localhost by settings).
    pub base_url: String,
    pub timeout_secs: u32,
    pub key: Option<String>,
}

pub struct AiRequest {
    pub system: String,
    pub user: String,
    pub schema: Value,
    pub schema_name: &'static str,
    pub max_tokens: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AiReply {
    pub value: Value,
    /// The model that actually answered (may differ after a server-side fallback).
    pub model: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
}

pub fn is_cloud(provider: &str) -> bool {
    matches!(provider, "anthropic" | "openai" | "gemini")
}

/// USD per million (input, output) tokens. Unknown cloud models get a deliberately
/// high estimate so the cost cap errs on the side of stopping early.
pub fn price_per_mtok(provider: &str, model: &str) -> (f64, f64, bool) {
    if provider == "ollama" {
        return (0.0, 0.0, true);
    }
    let known = match model {
        "claude-fable-5-2" => Some((8.0, 40.0)),
        "claude-opus-5-5" => Some((4.0, 20.0)),
        "claude-opus-5" | "claude-opus-4-8" => Some((5.0, 25.0)),
        "claude-sonnet-5-5" | "claude-sonnet-5" => Some((2.0, 10.0)),
        "claude-haiku-5-5" => Some((0.10, 0.50)),
        _ => None,
    };
    match known {
        Some((i, o)) => (i, o, true),
        None => (15.0, 75.0, false),
    }
}

pub fn cost_usd(provider: &str, model: &str, input_tokens: i64, output_tokens: i64) -> f64 {
    let (pi, po, _) = price_per_mtok(provider, model);
    (input_tokens as f64 * pi + output_tokens as f64 * po) / 1e6
}

/// Worst-case cost of a request before sending it (Devanagari tokenizes densely:
/// assume one token per two characters; all `max_tokens` used).
pub fn estimate_cost_usd(provider: &str, model: &str, req: &AiRequest) -> f64 {
    let chars = (req.system.chars().count() + req.user.chars().count() + req.schema.to_string().len()) as i64;
    cost_usd(provider, model, chars / 2 + 1, req.max_tokens as i64)
}

/// Models that accept Anthropic's server-side refusal fallback.
fn anthropic_fallback_ok(model: &str) -> bool {
    matches!(
        model,
        "claude-fable-5-2" | "claude-fable-5-1" | "claude-opus-5-5" | "claude-opus-5" | "claude-sonnet-5-5"
    )
}

/// Deliberately not `Debug`: headers carry the API key.
pub struct HttpCall {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

/// Builds the provider request (pure: no I/O, unit-tested).
pub fn build(cfg: &AiConfig, req: &AiRequest) -> AppResult<HttpCall> {
    let key = || {
        cfg.key
            .clone()
            .filter(|k| !k.is_empty())
            .ok_or_else(|| AppError::Invalid(format!("No API key saved for {}. Add one in Settings → AI.", cfg.provider)))
    };
    if cfg.model.trim().is_empty() {
        return Err(AppError::Invalid("Choose a model in Settings → AI".into()));
    }
    Ok(match cfg.provider.as_str() {
        "anthropic" => {
            let mut body = json!({
                "model": cfg.model,
                "max_tokens": req.max_tokens,
                "system": req.system,
                "messages": [{ "role": "user", "content": req.user }],
                "output_config": {
                    "effort": "medium",
                    "format": { "type": "json_schema", "schema": req.schema }
                }
            });
            let mut headers = vec![("x-api-key".into(), key()?), ("anthropic-version".into(), ANTHROPIC_VERSION.into())];
            if anthropic_fallback_ok(&cfg.model) {
                body["fallbacks"] = json!("default");
                headers.push(("anthropic-beta".into(), "server-side-fallback-2026-07-01".into()));
            }
            HttpCall {
                url: "https://api.anthropic.com/v1/messages".into(),
                headers,
                body,
            }
        }
        "openai" => HttpCall {
            url: "https://api.openai.com/v1/chat/completions".into(),
            headers: vec![("authorization".into(), format!("Bearer {}", key()?))],
            body: json!({
                "model": cfg.model,
                "max_completion_tokens": req.max_tokens,
                "messages": [
                    { "role": "system", "content": req.system },
                    { "role": "user", "content": req.user }
                ],
                "response_format": {
                    "type": "json_schema",
                    "json_schema": { "name": req.schema_name, "schema": req.schema, "strict": true }
                }
            }),
        },
        "gemini" => {
            if !cfg.model.chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c)) {
                return Err(AppError::Invalid("Invalid Gemini model name".into()));
            }
            HttpCall {
                url: format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
                    cfg.model
                ),
                headers: vec![("x-goog-api-key".into(), key()?)],
                body: json!({
                    "systemInstruction": { "parts": [{ "text": req.system }] },
                    "contents": [{ "role": "user", "parts": [{ "text": req.user }] }],
                    "generationConfig": {
                        "responseMimeType": "application/json",
                        "maxOutputTokens": req.max_tokens,
                        "temperature": 0.2
                    }
                }),
            }
        }
        "ollama" => HttpCall {
            url: format!("{}/api/chat", cfg.base_url.trim_end_matches('/')),
            headers: vec![],
            body: json!({
                "model": cfg.model,
                "stream": false,
                "think": false,
                "format": req.schema,
                "messages": [
                    { "role": "system", "content": req.system },
                    { "role": "user", "content": req.user }
                ],
                "options": { "temperature": 0, "num_ctx": 32768, "num_predict": req.max_tokens }
            }),
        },
        p => return Err(AppError::Invalid(format!("Unknown AI provider {p}"))),
    })
}

/// Extracts (text, model, input tokens, output tokens) from a provider reply (pure).
pub fn parse(provider: &str, requested_model: &str, v: &Value) -> AppResult<(String, String, i64, i64)> {
    let num = |p: &str| v.pointer(p).and_then(Value::as_i64).unwrap_or(0);
    let model = v.get("model").and_then(Value::as_str).unwrap_or(requested_model).to_string();
    match provider {
        "anthropic" => {
            match v.get("stop_reason").and_then(Value::as_str) {
                Some("refusal") => return Err(AppError::ToolFailed("The AI provider declined this request".into())),
                Some("max_tokens") => return Err(AppError::ToolFailed("The AI reply was cut off (output limit reached)".into())),
                _ => {}
            }
            let text: String = v
                .get("content")
                .and_then(Value::as_array)
                .map(|blocks| {
                    blocks
                        .iter()
                        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                        .filter_map(|b| b.get("text").and_then(Value::as_str))
                        .collect()
                })
                .unwrap_or_default();
            Ok((text, model, num("/usage/input_tokens"), num("/usage/output_tokens")))
        }
        "openai" => {
            let choice = v
                .pointer("/choices/0")
                .ok_or_else(|| AppError::ToolFailed("Empty AI reply".into()))?;
            if let Some(r) = choice.pointer("/message/refusal").and_then(Value::as_str) {
                return Err(AppError::ToolFailed(format!("The AI provider declined: {}", clip(r, 200))));
            }
            if choice.get("finish_reason").and_then(Value::as_str) == Some("length") {
                return Err(AppError::ToolFailed("The AI reply was cut off (output limit reached)".into()));
            }
            let text = choice.pointer("/message/content").and_then(Value::as_str).unwrap_or("").to_string();
            Ok((text, model, num("/usage/prompt_tokens"), num("/usage/completion_tokens")))
        }
        "gemini" => {
            let cand = v
                .pointer("/candidates/0")
                .ok_or_else(|| AppError::ToolFailed("Empty AI reply (possibly blocked)".into()))?;
            if cand.get("finishReason").and_then(Value::as_str) == Some("MAX_TOKENS") {
                return Err(AppError::ToolFailed("The AI reply was cut off (output limit reached)".into()));
            }
            let text: String = cand
                .pointer("/content/parts")
                .and_then(Value::as_array)
                .map(|ps| ps.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect())
                .unwrap_or_default();
            let model = v.get("modelVersion").and_then(Value::as_str).unwrap_or(requested_model).to_string();
            Ok((
                text,
                model,
                num("/usageMetadata/promptTokenCount"),
                num("/usageMetadata/candidatesTokenCount"),
            ))
        }
        "ollama" => {
            let text = v.pointer("/message/content").and_then(Value::as_str).unwrap_or("").to_string();
            Ok((text, model, num("/prompt_eval_count"), num("/eval_count")))
        }
        p => Err(AppError::Invalid(format!("Unknown AI provider {p}"))),
    }
}

/// Parses model text as a JSON object, tolerating a Markdown code fence around it.
pub fn json_from_text(text: &str) -> AppResult<Value> {
    let t = text.trim();
    let slice = match (t.find('{'), t.rfind('}')) {
        (Some(a), Some(b)) if b > a => &t[a..=b],
        _ => t,
    };
    serde_json::from_str::<Value>(slice)
        .ok()
        .filter(Value::is_object)
        .ok_or_else(|| AppError::ToolFailed("The AI reply was not valid JSON".into()))
}

pub fn clip(s: &str, n: usize) -> String {
    let mut out: String = s.chars().filter(|c| !c.is_control() || *c == '\n').take(n).collect();
    if s.chars().count() > n {
        out.push('…');
    }
    out
}

fn retryable(status: u16) -> bool {
    matches!(status, 408 | 409 | 429 | 500 | 502 | 503 | 504 | 529)
}

/// Provider error text for the user, without echoing any header (keys never appear).
fn error_text(status: u16, body: &str) -> String {
    let v: Option<Value> = serde_json::from_str(body).ok();
    let msg = v
        .as_ref()
        .and_then(|v| v.pointer("/error/message").or_else(|| v.get("error")).or_else(|| v.get("message")))
        .map(|m| m.as_str().map(String::from).unwrap_or_else(|| m.to_string()))
        .unwrap_or_else(|| body.to_string());
    let hint = match status {
        401 | 403 => " — check the API key in Settings → AI",
        402 => " — billing problem with the provider account",
        404 => " — check the model name",
        429 => " — rate limited or spend cap reached",
        _ => "",
    };
    format!("AI provider error {status}: {}{hint}", clip(&msg, 300))
}

/// Sends with bounded retries (429/5xx/529 honour `retry-after`, capped) and cancellation.
pub async fn send(client: &reqwest::Client, call: &HttpCall, cancel: &(dyn Fn() -> bool + Sync)) -> AppResult<Value> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        if cancel() {
            return Err(AppError::Cancelled);
        }
        // `.json()` sets Content-Type; a second one makes some providers
        // (OpenAI) unable to read the body ("you must provide a model parameter").
        let mut rb = client.post(&call.url).json(&call.body);
        for (k, v) in call.headers.iter().filter(|(k, _)| !k.eq_ignore_ascii_case("content-type")) {
            rb = rb.header(k.as_str(), v.as_str());
        }
        let (wait, err) = match rb.send().await {
            Ok(resp) => {
                let status = resp.status().as_u16();
                let retry_after = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|h| h.to_str().ok())
                    .and_then(|s| s.trim().parse::<u64>().ok());
                let body = resp.text().await.unwrap_or_default();
                if (200..300).contains(&status) {
                    return serde_json::from_str(&body)
                        .map_err(|_| AppError::ToolFailed("The AI provider sent an unreadable reply".into()));
                }
                // A spend cap is not a transient rate limit: do not retry.
                if !retryable(status) || body.contains("enforced_spend_limit_reached") {
                    return Err(AppError::ToolFailed(error_text(status, &body)));
                }
                (retry_after.unwrap_or(1 << attempt).min(MAX_RETRY_WAIT_S), error_text(status, &body))
            }
            Err(e) if e.is_timeout() => (1 << attempt, "The AI provider timed out".to_string()),
            Err(e) if e.is_connect() => {
                return Err(AppError::ToolFailed(format!(
                    "Could not reach {} (is it running / are you online?)",
                    host(&call.url)
                )));
            }
            Err(_) => (1 << attempt, format!("Network error talking to {}", host(&call.url))),
        };
        if attempt >= MAX_ATTEMPTS {
            return Err(AppError::ToolFailed(err));
        }
        for _ in 0..wait * 5 {
            if cancel() {
                return Err(AppError::Cancelled);
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
}

fn host(url: &str) -> String {
    url.split("//").nth(1).and_then(|r| r.split('/').next()).unwrap_or(url).to_string()
}

pub fn client(timeout_secs: u32) -> AppResult<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs.clamp(10, 600) as u64))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| AppError::ToolFailed(format!("HTTP client: {e}")))
}

/// One structured call: build → send (with retries) → parse → JSON object.
pub async fn call(cfg: &AiConfig, req: &AiRequest, cancel: &(dyn Fn() -> bool + Sync)) -> AppResult<AiReply> {
    let http = build(cfg, req)?;
    let v = send(&client(cfg.timeout_secs)?, &http, cancel).await?;
    let (text, model, input_tokens, output_tokens) = parse(&cfg.provider, &cfg.model, &v)?;
    Ok(AiReply {
        value: json_from_text(&text)?,
        model,
        input_tokens,
        output_tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(p: &str, model: &str) -> AiConfig {
        AiConfig {
            provider: p.into(),
            model: model.into(),
            base_url: "http://localhost:11434".into(),
            timeout_secs: 30,
            key: Some("sk-test".into()),
        }
    }

    fn req() -> AiRequest {
        AiRequest {
            system: "sys".into(),
            user: "hello".into(),
            schema: json!({"type":"object","additionalProperties":false,"required":["ok"],"properties":{"ok":{"type":"boolean"}}}),
            schema_name: "probe",
            max_tokens: 1000,
        }
    }

    #[test]
    fn anthropic_request_uses_structured_output_and_fallback() {
        let h = build(&cfg("anthropic", DEFAULT_ANTHROPIC_MODEL), &req()).unwrap();
        assert_eq!(h.url, "https://api.anthropic.com/v1/messages");
        assert!(h.headers.contains(&("anthropic-version".into(), ANTHROPIC_VERSION.into())));
        assert!(
            h.headers
                .contains(&("anthropic-beta".into(), "server-side-fallback-2026-07-01".into()))
        );
        assert_eq!(h.body["output_config"]["format"]["type"], "json_schema");
        assert_eq!(h.body["fallbacks"], "default");
        assert!(h.body.get("thinking").is_none() && h.body.get("temperature").is_none());
        // Haiku has no server-side fallback.
        let h = build(&cfg("anthropic", "claude-haiku-5-5"), &req()).unwrap();
        assert!(h.body.get("fallbacks").is_none());
    }

    #[test]
    fn cloud_requests_need_a_key_and_model() {
        let mut c = cfg("openai", "");
        assert!(build(&c, &req()).is_err());
        c.model = "my-model".into();
        c.key = None;
        assert!(build(&c, &req()).err().unwrap().to_string().contains("API key"));
        // Ollama needs no key.
        let mut o = cfg("ollama", "qwen3.5:2b");
        o.key = None;
        assert_eq!(build(&o, &req()).unwrap().url, "http://localhost:11434/api/chat");
        assert!(build(&cfg("gemini", "../x"), &req()).is_err());
    }

    #[test]
    fn parses_each_provider_and_refusals() {
        let a = json!({"model":"claude-opus-5-5","stop_reason":"end_turn","content":[{"type":"thinking","thinking":""},{"type":"text","text":"{\"ok\":true}"}],"usage":{"input_tokens":12,"output_tokens":5}});
        assert_eq!(
            parse("anthropic", "x", &a).unwrap(),
            ("{\"ok\":true}".into(), "claude-opus-5-5".into(), 12, 5)
        );
        let r = json!({"stop_reason":"refusal","content":[]});
        assert!(parse("anthropic", "x", &r).is_err());
        let o = json!({"model":"m","choices":[{"finish_reason":"stop","message":{"content":"{}"}}],"usage":{"prompt_tokens":3,"completion_tokens":2}});
        assert_eq!(parse("openai", "m", &o).unwrap().2, 3);
        let g = json!({"candidates":[{"content":{"parts":[{"text":"{\"a\":1}"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":7,"candidatesTokenCount":1}});
        assert_eq!(parse("gemini", "g", &g).unwrap(), ("{\"a\":1}".into(), "g".into(), 7, 1));
        let l = json!({"model":"qwen","message":{"content":"{}"},"prompt_eval_count":9,"eval_count":4});
        assert_eq!(parse("ollama", "qwen", &l).unwrap().3, 4);
    }

    #[test]
    fn json_is_extracted_from_fenced_text_only_as_an_object() {
        assert_eq!(json_from_text("```json\n{\"a\": 1}\n```").unwrap()["a"], 1);
        assert!(json_from_text("[1,2]").is_err());
        assert!(json_from_text("no json").is_err());
    }

    #[test]
    fn costs_and_estimates() {
        assert!((cost_usd("anthropic", "claude-opus-5-5", 1_000_000, 100_000) - 6.0).abs() < 1e-9);
        assert_eq!(cost_usd("ollama", "anything", 5_000_000, 5_000_000), 0.0);
        let (_, _, known) = price_per_mtok("openai", "unknown-model");
        assert!(!known);
        assert!(estimate_cost_usd("anthropic", "claude-opus-5-5", &req()) > 0.0);
    }

    #[test]
    fn errors_never_echo_keys_and_explain_status() {
        let e = error_text(
            401,
            r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#,
        );
        assert!(e.contains("401") && e.contains("Settings"));
        assert!(!e.contains("sk-test"));
    }

    /// Minimal HTTP server: answers each connection with the next canned (status, headers, body).
    fn serve(replies: Vec<(u16, &'static str, &'static str)>) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let h2 = hits.clone();
        std::thread::spawn(move || {
            for (status, extra, body) in replies {
                let Ok((mut s, _)) = l.accept() else { return };
                let mut buf = [0u8; 65536];
                let _ = s.read(&mut buf);
                h2.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let _ = write!(
                    s,
                    "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\n{extra}content-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (url, hits)
    }

    /// Regression: a duplicated Content-Type made OpenAI reject every request.
    #[tokio::test]
    async fn every_provider_request_has_one_json_content_type() {
        use std::io::{Read, Write};
        for provider in ["anthropic", "openai", "gemini", "ollama"] {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}", l.local_addr().unwrap());
            let (tx, rx) = std::sync::mpsc::channel::<String>();
            std::thread::spawn(move || {
                let Ok((mut s, _)) = l.accept() else { return };
                let mut buf = vec![0u8; 1 << 20];
                let n = s.read(&mut buf).unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&buf[..n]).into_owned());
                let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}");
            });
            let cfg = AiConfig {
                provider: provider.into(),
                model: "m-1".into(),
                base_url: url.clone(),
                timeout_secs: 10,
                key: Some("sk-test".into()),
            };
            let req = AiRequest {
                system: "s".into(),
                user: "u".into(),
                schema: json!({ "type": "object" }),
                schema_name: "x",
                max_tokens: 10,
            };
            let mut call = build(&cfg, &req).unwrap();
            let path = call
                .url
                .split_once("://")
                .map(|(_, r)| r.split_once('/').map_or("", |x| x.1))
                .unwrap_or("")
                .to_string();
            call.url = format!("{url}/{path}");
            let _ = send(&client(10).unwrap(), &call, &|| false).await;
            let raw = rx.recv().unwrap();
            let ct: Vec<&str> = raw
                .lines()
                .filter(|l| l.to_ascii_lowercase().starts_with("content-type:"))
                .collect();
            assert_eq!(ct.len(), 1, "{provider}: {ct:?}");
            assert!(ct[0].to_ascii_lowercase().contains("application/json"), "{provider}");
            assert!(
                raw.contains("\"m-1\"") || provider == "gemini",
                "{provider}: model missing from body"
            );
        }
    }

    #[tokio::test]
    async fn retries_overload_then_succeeds_and_does_not_retry_auth() {
        let (url, hits) = serve(vec![
            (529, "retry-after: 0\r\n", r#"{"error":{"message":"overloaded"}}"#),
            (200, "", r#"{"ok":1}"#),
        ]);
        let call = HttpCall {
            url: format!("{url}/v1/messages"),
            headers: vec![],
            body: json!({}),
        };
        let v = send(&client(10).unwrap(), &call, &|| false).await.unwrap();
        assert_eq!(v["ok"], 1);
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 2);

        let (url, hits) = serve(vec![(401, "", r#"{"error":{"message":"bad key"}}"#)]);
        let call = HttpCall {
            url: format!("{url}/x"),
            headers: vec![],
            body: json!({}),
        };
        let e = send(&client(10).unwrap(), &call, &|| false).await.unwrap_err();
        assert!(e.to_string().contains("401"));
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn spend_cap_429_is_not_retried() {
        let (url, hits) = serve(vec![(
            429,
            "retry-after: 0\r\n",
            r#"{"error":{"type":"rate_limit_error","message":"cap","details":{"error_code":"enforced_spend_limit_reached"}}}"#,
        )]);
        let call = HttpCall {
            url: format!("{url}/x"),
            headers: vec![],
            body: json!({}),
        };
        assert!(send(&client(10).unwrap(), &call, &|| false).await.is_err());
        assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}
