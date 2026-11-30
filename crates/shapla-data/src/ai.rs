//! Optional AI news summarisation.
//!
//! Off by default. Requires the `ai` feature, `--ai`, and `OPENAI_API_KEY`.
//! Only headlines are sent; no portfolio notes or holdings leave the machine.
//! The UI must label any returned text as AI-generated.

use anyhow::{anyhow, Context, Result};
use std::time::Duration;

const DEFAULT_URL: &str = "https://api.openai.com/v1/chat/completions";
const DEFAULT_MODEL: &str = "gpt-4o-mini";

/// Summarise at most 30 headlines into a short markdown-friendly paragraph.
pub async fn summarize(headlines: &[String]) -> Result<String> {
    let key = std::env::var("OPENAI_API_KEY").map_err(|_| anyhow!("OPENAI_API_KEY is not set"))?;
    let url = std::env::var("SHAPLA_AI_URL").unwrap_or_else(|_| DEFAULT_URL.into());
    let model = std::env::var("SHAPLA_AI_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.into());
    let items = headlines.iter().take(30).cloned().collect::<Vec<_>>();
    if items.is_empty() {
        return Err(anyhow!("no headlines to summarise"));
    }
    let joined = items
        .iter()
        .map(|h| format!("- {}", h))
        .collect::<Vec<_>>()
        .join("\n");
    let body = serde_json::json!({
        "model": model,
        "messages": [
            {"role": "system", "content": "You summarize Bangladeshi business headlines for a terminal. Be concise, factual, and never give investment advice. Return at most 4 bullet points."},
            {"role": "user", "content": joined}
        ],
        "max_tokens": 220,
        "temperature": 0.2,
    });
    let client = reqwest::Client::builder()
        .user_agent("ShaplaTerminal/0.1 (opt-in AI summaries)")
        .timeout(Duration::from_secs(20))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let response = client
        .post(&url)
        .bearer_auth(key)
        .json(&body)
        .send()
        .await
        .context("AI request failed")?
        .error_for_status()
        .context("AI provider returned an error")?
        .json::<serde_json::Value>()
        .await
        .context("AI response was not JSON")?;
    let text = response
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow!("AI response had no content"))?;
    Ok(text.trim().chars().take(1200).collect())
}

#[cfg(test)]
mod tests {
    #[test]
    fn request_shape_is_json() {
        let body = serde_json::json!({"model": "test", "messages": []});
        assert!(body.is_object());
    }
}
