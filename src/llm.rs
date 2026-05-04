use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct Provider {
    pub name: &'static str,
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub min_interval_secs: u64,
}

#[derive(Debug, Clone)]
pub struct LlmConfig {
    pub providers: Vec<Provider>,
}

#[derive(Debug, Clone)]
pub struct SummaryItem {
    pub title: String,
    pub url: String,
    pub description: String,
    pub entity_type: String,
}

#[derive(Debug)]
pub enum LlmError {
    RateLimited,
    TooLong,
    Connection(String),
    Http(u16, String),
    Empty,
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<Message>,
    max_tokens: u32,
    temperature: f32,
}

#[derive(Serialize)]
struct Message {
    role: String,
    content: String,
}

#[derive(Deserialize, Debug)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize, Debug)]
struct Choice {
    message: ChoiceMessage,
}

#[derive(Deserialize, Debug)]
struct ChoiceMessage {
    content: String,
}

fn clean_summary(s: &str) -> String {
    let prefixes = ["summary:", "summaries:", "guide:", "api:", "enumeration:", "section:"];
    let mut result = s.to_string();

    // Strip leading/trailing bold
    result = result.trim_start_matches("**").trim_end_matches("**").to_string();
    // Strip leading [N] or **[N] artifacts
    while let Some(rest) = result.strip_prefix('[').and_then(|s| s.split_once(']')) {
        result = rest.1.trim_start_matches(':').trim().to_string();
    }

    let lower = result.to_lowercase();
    for p in &prefixes {
        if lower.starts_with(p) {
            result = result[p.len()..].trim().to_string();
        }
    }
    result
}

fn compact_prompt(batch: &[SummaryItem]) -> String {
    let mut s = String::from(
        "Write one short description for each documentation page below.\n\
         Rules: start each with a verb. Max 20 words each. Plain text, no markdown.\n\n"
    );
    for (i, item) in batch.iter().enumerate() {
        s.push_str(&format!("{}. {} ({}): {}\n", i + 1, item.title, item.entity_type, item.description));
    }
    s.push_str(&format!(
        "\nAnswer with exactly {} lines, numbered {}.–{}. No extra text.",
        batch.len(), 1, batch.len()
    ));
    s
}

fn parse_batch_response(text: &str, expected: usize) -> Vec<String> {
    let mut r = vec![String::new(); expected];
    let mut filled = 0usize;

    // Strategy 1: numbered lines like "1. Learn how to..."
    for line in text.lines() {
        let t = line.trim();
        for n in 1..=expected {
            let prefix = format!("{}.", n);
            if let Some(rest) = t.strip_prefix(&prefix).or_else(|| t.strip_prefix(&format!("{}:", n))) {
                let summary = rest.trim().trim_matches('"').trim_matches('*').trim().to_string();
                if !summary.is_empty() {
                    r[n - 1] = summary;
                    filled += 1;
                }
                break;
            }
        }
    }
    if filled > 0 { return r; }

    // Strategy 2: take first N non-empty lines positionally
    let lines: Vec<&str> = text.lines()
        .map(|l| l.trim().trim_matches('"').trim_matches('*'))
        .filter(|l| !l.is_empty() && !l.starts_with("```"))
        .collect();

    for i in 0..expected.min(lines.len()) {
        let clean = lines[i]
            .trim_start_matches('-')
            .trim_start_matches("* ")
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .trim_start_matches(". ")
            .trim();
        r[i] = clean.to_string();
        if !r[i].is_empty() { filled += 1; }
    }
    if filled > 0 { return r; }

    // Strategy 3: raw lines verbatim
    let raw: Vec<&str> = text.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    for i in 0..expected.min(raw.len()) {
        r[i] = raw[i].to_string();
    }
    r
}

async fn try_provider(
    client: &reqwest::Client,
    prov: &Provider,
    batch: &[SummaryItem],
) -> Result<Vec<String>, LlmError> {
    let prompt = compact_prompt(batch);
    let body = ChatRequest {
        model: prov.model.clone(),
        messages: vec![Message { role: "user".to_string(), content: prompt }],
        max_tokens: (batch.len() as u32 * 25).max(256).min(4000),
        temperature: 0.0,
    };

    let url = format!("{}/chat/completions", prov.base_url.trim_end_matches('/'));
    let mut req = client.post(&url).header("Content-Type", "application/json").json(&body).timeout(Duration::from_secs(90));
    if let Some(ref k) = prov.api_key {
        req = req.header("Authorization", format!("Bearer {}", k));
    }

    let resp = req.send().await.map_err(|e| LlmError::Connection(e.to_string()))?;
    let s = resp.status();

    if s.as_u16() == 429 {
        return Err(LlmError::RateLimited);
    }
    if s.as_u16() == 400 {
        let b = resp.text().await.unwrap_or_default();
        if b.contains("content length") || b.contains("token") {
            return Err(LlmError::TooLong);
        }
        return Err(LlmError::Http(400, b));
    }
    if !s.is_success() {
        let b = resp.text().await.unwrap_or_default();
        return Err(LlmError::Http(s.as_u16(), b[..b.len().min(100)].to_string()));
    }

    let data: ChatResponse = resp.json().await.map_err(|e| LlmError::Connection(e.to_string()))?;
    let text = data.choices.first().map(|c| c.message.content.clone()).unwrap_or_default();
    let results = parse_batch_response(&text, batch.len());

    if !results.iter().any(|r| !r.is_empty()) {
        return Err(LlmError::Empty);
    }
    Ok(results)
}

/// Route each batch through providers in order, with provider-aware delays.
pub async fn summarize_all(
    client: &reqwest::Client,
    config: &LlmConfig,
    entries: &[SummaryItem],
) -> Vec<String> {
    let n = entries.len();
    if n == 0 { return vec![]; }

    let batch_size = 15usize;
    let total = (n + batch_size - 1) / batch_size;
    let mut results = vec![String::new(); n];
    let mut last_provider_min_interval: u64 = 0;

    for b in 0..total {
        let start = b * batch_size;
        let end = (start + batch_size).min(n);
        let chunk = &entries[start..end];

        if b > 0 {
            tokio::time::sleep(Duration::from_secs(last_provider_min_interval)).await;
        }

        eprintln!("  batch {}/{} ({}-{})", b + 1, total, start, end);

        let mut got = false;
        for prov in &config.providers {
            for attempt in 0..2 {
                if attempt > 0 {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }

                match try_provider(client, prov, chunk).await {
                    Ok(summaries) => {
                        let has_any = summaries.iter().any(|s| !s.is_empty());
                        if has_any {
                            for (i, s) in summaries.iter().enumerate() {
                                let cleaned = clean_summary(s);
                                if !cleaned.is_empty() { results[start + i] = cleaned; }
                            }
                            got = true;
                            last_provider_min_interval = prov.min_interval_secs;
                            eprintln!("    ✓ {} ({})", prov.name, prov.model);
                            break;
                        }
                        if attempt == 0 {
                            eprintln!("    {} empty, retry...", prov.name);
                            continue;
                        }
                        eprintln!("    {} empty (after retry), next provider", prov.name);
                        break;
                    }
                    Err(err) => {
                        let msg = match &err {
                            LlmError::RateLimited => "rate-limited".into(),
                            LlmError::TooLong => "content too long".into(),
                            LlmError::Connection(e) => format!("conn:{}", e),
                            LlmError::Http(c, b) => format!("{}:{}", c, &b[..b.len().min(50)]),
                            LlmError::Empty => "empty".into(),
                        };
                        if matches!(err, LlmError::RateLimited) && attempt == 0 {
                            eprintln!("    {} {}, retry...", prov.name, msg);
                            continue;
                        }
                        eprintln!("    {} {} (attempt {}), next provider", prov.name, msg, attempt + 1);
                        break;
                    }
                }
            }
            if got { break; }
        }

        if !got {
            eprintln!("    ✗ all providers failed, keeping original desc");
            last_provider_min_interval = 5;
        }
    }

    results
}

pub fn config_from_env() -> LlmConfig {
    LlmConfig {
        providers: vec![
            Provider {
                name: "LLM7",
                base_url: "https://api.llm7.io/v1".into(),
                model: "mistral-small-3.1-24b".into(),
                api_key: None,
                min_interval_secs: 2,
            },
            Provider {
                name: "OVHcloud",
                base_url: "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1".into(),
                model: "gpt-oss-20b".into(),
                api_key: None,
                min_interval_secs: 30,
            },
        ],
    }
}
