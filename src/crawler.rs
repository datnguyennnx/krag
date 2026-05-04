use crate::config::AppState;
use crate::heuristic::{extract_version_from_url, get_segments, infer_section_group};
use crate::html::PageMeta;

use anyhow::Result;

async fn fetch_html(state: &AppState, url: &str) -> Option<String> {
    let resp = state
        .client
        .get(url)
        .header("User-Agent", &state.user_agent)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    Some(resp.text().await.unwrap_or_default())
}

pub async fn fetch_page_meta(state: &AppState, url: &str) -> Result<Option<(PageMeta, String)>> {
    let html = match fetch_html(state, url).await {
        Some(h) => h,
        None => return Ok(None),
    };

    let mut title = crate::html::extract_page_title(&html);
    let description = crate::html::extract_page_description(&html);

    if title.is_empty() {
        let segments = get_segments(url);
        if let Some(last) = segments.last() {
            let name = last
                .replace(".html", "")
                .replace(".htm", "")
                .replace('-', " ")
                .replace('_', " ");
            if !name.is_empty() && name != "index" {
                title = titlecase_name(&name);
            }
        }
    }

    let section_group = infer_section_group(url);
    let entity_type = crate::heuristic::infer_entity_type_normalized(url);
    let version = extract_version_from_url(url);
    Ok(Some((PageMeta { title, description, url: url.to_string(), entity_type, version }, section_group)))
}

fn titlecase_name(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                None => String::new(),
                Some(first) => first.to_uppercase().chain(c).collect(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
