use crate::config::AppState;
use crate::heuristic::{extract_entity_name, extract_version_from_url, infer_entity_type, infer_section_group};
use crate::html::{clean_html_content, normalize_markdown, remove_noise_elements};
use crate::models::{EntityInfo, Frontmatter};

use anyhow::Result;
use std::path::Path;

pub fn url_to_file_path(base_dir: &Path, url: &str) -> Result<std::path::PathBuf> {
    let segments: Vec<String> = if let Ok(parsed) = url::Url::parse(url) {
        parsed.path().trim_matches('/').split('/').map(|s| s.to_string()).filter(|s| !s.is_empty()).collect()
    } else {
        vec![]
    };

    if segments.is_empty() {
        return Ok(base_dir.join("index.md"));
    }

    let mut path = base_dir.to_path_buf();
    for (i, seg) in segments.iter().enumerate() {
        let clean = seg.replace("index.html", "").replace("index.htm", "").replace("index", "");
        if i == segments.len() - 1 {
            let file_name = if clean.contains('.') {
                if let Some(dot_pos) = clean.rfind('.') {
                    format!("{}.md", &clean[..dot_pos])
                } else {
                    format!("{}.md", clean)
                }
            } else {
                format!("{}.md", clean)
            };
            if !file_name.is_empty() && file_name != ".md" {
                path = path.join(file_name);
            } else {
                path = path.join("index.md");
            }
        } else if !clean.is_empty() {
            path = path.join(clean);
        }
    }
    Ok(path)
}

/// CPU-bound HTML processing - runs in blocking thread pool
fn process_html_content(html: String, url: String, sitemap_url: String) -> (String, String, String) {
    let main_content = clean_html_content(&html);
    let cleaned_content = remove_noise_elements(&main_content);
    let markdown = html2md::parse_html(&cleaned_content);
    let normalized = normalize_markdown(&markdown);

    let entity_name = extract_entity_name(&url);
    let entity_type = infer_entity_type(&url);
    let section_group = infer_section_group(&url);

    let base_domain = url::Url::parse(&sitemap_url)
        .map(|u| format!("{}://{}", u.scheme(), u.host_str().unwrap_or("")))
        .unwrap_or_default();

    let frontmatter = Frontmatter {
        title: entity_name.clone(),
        entity: entity_name.clone(),
        entity_type: entity_type.clone(),
        source_url: url.clone(),
        doc_version: extract_version_from_url(&url),
        path_from_url: url.replace(&base_domain, ""),
        section_group: section_group.clone(),
        aliases: vec![entity_name.clone()],
        tags: vec!["api".to_string(), entity_type.clone()],
        grep_hints: vec![format!("{} {}", entity_name, entity_type)],
        last_normalized_by: "agent-heuristic".to_string(),
    };

    let yaml = serde_yaml::to_string(&frontmatter).unwrap_or_default();
    let final_content = format!("---\n{}\n---\n\n{}", yaml.trim(), normalized);

    let relative_path = url.replace(&base_domain, "");

    (final_content, entity_name, relative_path)
}

pub async fn fetch_and_process(state: &AppState, sitemap_url: &str, url: &str) -> Result<Option<(String, String, String, EntityInfo)>> {
    let response = match state
        .client
        .get(url)
        .header("User-Agent", &state.user_agent)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
    {
        Ok(resp) => resp,
        Err(_) => return Ok(None),
    };

    if !response.status().is_success() {
        return Ok(None);
    }

    let html = response.text().await.unwrap_or_default();
    
    // Clone for spawn_blocking to avoid lifetime issues
    let url_owned = url.to_string();
    let sitemap_url_owned = sitemap_url.to_string();

    // Run CPU-bound HTML processing in blocking thread pool
    let (final_content, entity_name, relative_path) = tokio::task::spawn_blocking(move || {
        process_html_content(html, url_owned, sitemap_url_owned)
    })
    .await
    .map_err(|e| anyhow::anyhow!("Task join error: {}", e))?;

    let entity_type = infer_entity_type(url);
    let section_group = infer_section_group(url);

    let entity_info = EntityInfo {
        name: entity_name.clone(),
        entity_type: entity_type.clone(),
        section_group: section_group.clone(),
        relative_path: relative_path.clone(),
        aliases: vec![entity_name.clone()],
        grep_hints: vec![format!("{} {}", entity_name, entity_type)],
    };

    Ok(Some((final_content, entity_name, relative_path, entity_info)))
}
