use serde_json::{json, Value};

#[derive(Debug, Clone)]
pub struct LlmRequest {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub prompt: String,
    pub system: Option<String>,
}

pub fn request_body(request: &LlmRequest) -> Value {
    let mut messages = Vec::new();
    if let Some(system) = &request.system {
        messages.push(json!({ "role": "system", "content": system }));
    }
    messages.push(json!({ "role": "user", "content": request.prompt }));
    json!({
        "model": request.model,
        "messages": messages,
        "max_tokens": 2048
    })
}

pub fn endpoint(base_url: &str) -> String {
    let trimmed = base_url.trim_end_matches('/');
    format!("{trimmed}/chat/completions")
}

pub fn call(request: &LlmRequest) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .post(endpoint(&request.base_url))
        .header("Authorization", format!("Bearer {}", request.api_key))
        .header("HTTP-Referer", "https://github.com/CrowKing63/ToastBar")
        .header("X-Title", "ToastBar")
        .json(&request_body(request))
        .send()
        .map_err(|e| {
            if e.is_timeout() {
                "Request timed out after 60s".into()
            } else {
                format!("Network error: {e}")
            }
        })?;
    let status = response.status();
    let body = response.text().unwrap_or_default();
    if !status.is_success() {
        let parsed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        let message = parsed
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
            .unwrap_or(&body);
        return Err(format!("HTTP {}: {}", status.as_u16(), truncate(message, 300)));
    }
    let parsed: Value = serde_json::from_str(&body).map_err(|e| format!("Invalid response: {e}"))?;
    parsed
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .map(str::to_string)
        .ok_or_else(|| "Response has no content".into())
}

fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars).collect();
    out.push_str("...");
    out
}
