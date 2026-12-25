//! The chat completions format of OpenAI, also served by Ollama and compatible
//! services. Pure.

use serde_json::{Value, json};

use super::{Failure, Request, Step, role};

/// Public API, when `base_url` is not set.
pub const BASE_URL: &str = "https://api.openai.com/v1";

/// The address of the list of models.
pub fn models_url(base_url: &str) -> String {
    format!("{base_url}/models")
}

pub fn url(base_url: &str) -> String {
    format!("{base_url}/chat/completions")
}

pub fn body(model: &str, request: &Request) -> Value {
    let system = json!({"role": "system", "content": request.system});
    let messages = request
        .sent()
        .map(|message| json!({"role": role(message.role), "content": message.content}));
    json!({
        "model": model,
        "messages": std::iter::once(system).chain(messages).collect::<Vec<_>>(),
        "stream": true,
    })
}

/// What one event of the stream says.
pub fn steps(data: &str) -> Vec<Step> {
    if data == "[DONE]" {
        return vec![Step::End];
    }
    let Ok(value) = serde_json::from_str::<Value>(data) else {
        return Vec::new();
    };
    if let Some(error) = value.get("error").filter(|error| !error.is_null()) {
        let detail = error["message"].as_str().or_else(|| error.as_str());
        let detail = detail.unwrap_or_default().to_owned();
        return vec![Step::Fail(Failure::Server(detail))];
    }
    let choice = &value["choices"][0];
    let mut steps = Vec::new();
    let delta = &choice["delta"];
    for field in ["content", "refusal"] {
        if let Some(text) = delta[field].as_str().filter(|text| !text.is_empty()) {
            steps.push(Step::Text(text.to_owned()));
        }
    }
    let refused = delta["refusal"].as_str().is_some_and(|t| !t.is_empty());
    match choice["finish_reason"].as_str() {
        _ if refused => steps.push(Step::Fail(Failure::Refused)),
        Some("content_filter") => steps.push(Step::Fail(Failure::Refused)),
        Some("length") => steps.push(Step::Fail(Failure::Truncated)),
        Some(_) => steps.push(Step::Complete),
        None => {}
    }
    steps
}
