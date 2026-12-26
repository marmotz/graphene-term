//! The Messages API of Anthropic. Pure.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};

use super::{Failure, Request, Step, role};
use crate::assistant::Message;
use crate::assistant::image::Image;

/// Public API, when `base_url` is not set.
pub const BASE_URL: &str = "https://api.anthropic.com";
/// Version of the API the requests and the stream follow.
pub const VERSION: &str = "2026-10-21";
/// Longest answer asked for. The API requires a value.
const MAX_TOKENS: u32 = 16_000;

/// The address of the list of models, in one page of the longest size.
pub fn models_url(base_url: &str) -> String {
    format!("{base_url}/v1/models?limit=1000")
}

pub fn url(base_url: &str) -> String {
    format!("{base_url}/v1/messages")
}

pub fn headers() -> Vec<(&'static str, String)> {
    vec![("anthropic-version", VERSION.to_owned())]
}

/// No `temperature`, `top_p` nor `top_k`: this version of the API refuses them.
pub fn body(model: &str, request: &Request) -> Value {
    let messages: Vec<_> = request
        .sent()
        .map(|message| json!({"role": role(message.role), "content": content(message)}))
        .collect();
    json!({
        "model": model,
        "max_tokens": MAX_TOKENS,
        "system": request.system,
        "messages": messages,
        "stream": true,
    })
}

/// The block of an image.
pub(super) fn image_block(image: &Image) -> Value {
    json!({"type": "image", "source": {
        "type": "base64",
        "media_type": "image/png",
        "data": BASE64.encode(image.png()),
    }})
}

/// The text alone, or the images then the text.
fn content(message: &Message) -> Value {
    if message.images.is_empty() {
        return json!(message.content);
    }
    let text = json!({"type": "text", "text": message.content});
    message
        .images
        .iter()
        .map(image_block)
        .chain([text])
        .collect()
}

/// What one event of the stream says.
pub fn steps(data: &str) -> Vec<Step> {
    let Ok(value) = serde_json::from_str::<Value>(data) else {
        return Vec::new();
    };
    match value["type"].as_str() {
        Some("content_block_delta") if value["delta"]["type"] == "text_delta" => {
            value["delta"]["text"]
                .as_str()
                .map(|text| Step::Text(text.to_owned()))
                .into_iter()
                .collect()
        }
        Some("message_delta") => match value["delta"]["stop_reason"].as_str() {
            Some("refusal") => vec![Step::Fail(Failure::Refused)],
            Some("max_tokens" | "model_context_window_exceeded") => {
                vec![Step::Fail(Failure::Truncated)]
            }
            _ => Vec::new(),
        },
        Some("message_stop") => vec![Step::End],
        Some("error") => {
            let detail = value["error"]["message"].as_str().unwrap_or_default();
            vec![Step::Fail(Failure::Server(detail.to_owned()))]
        }
        _ => Vec::new(),
    }
}
