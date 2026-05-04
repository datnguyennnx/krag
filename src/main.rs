mod config;
mod crawler;
mod heuristic;
mod html;
mod llm;

use config::Args;
use crawler::fetch_page_meta;

use anyhow::{Context, Result};
use clap::Parser;
use futures::stream::{self, StreamExt};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use tokio::fs;
use tracing::info;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive(tracing::Level::INFO.into()),
        )
        .init();

    let args = Args::parse();
    let output_dir = PathBuf::from(&args.output_dir);
    fs::create_dir_all(&output_dir)
        .await
        .context("Cannot create output directory")?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .pool_max_idle_per_host(args.max_concurrent)
        .pool_idle_timeout(std::time::Duration::from_secs(30))
        .build()?;

    let llm_config = llm::config_from_env();

    let state = config::AppState {
        client,
        output_dir: output_dir.clone(),
        user_agent: args.user_agent.clone(),
        llm_config,
    };

    let urls = parse_sitemap(&state, &args.sitemap_url).await?;
    info!("Found {} URLs. Crawling with max_concurrent={}...", urls.len(), args.max_concurrent);

    run_reference_mode(&urls, &state, &args, &output_dir).await?;

    Ok(())
}

async fn parse_sitemap(state: &config::AppState, sitemap_url: &str) -> Result<Vec<String>> {
    info!("Fetching sitemap: {}", sitemap_url);
    let response = state.client.get(sitemap_url).send().await?.text().await?;

    let mut reader = Reader::from_str(&response);
    reader.config_mut().trim_text(true);

    let mut urls = Vec::new();
    let mut buf = Vec::new();
    let mut in_loc = false;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) if e.name().as_ref() == b"loc" => in_loc = true,
            Ok(Event::End(e)) if e.name().as_ref() == b"loc" => in_loc = false,
            Ok(Event::Text(e)) if in_loc => {
                if let Ok(text) = e.unescape() {
                    urls.push(text.to_string());
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    Ok(urls)
}

async fn run_reference_mode(
    urls: &[String],
    state: &config::AppState,
    args: &Args,
    output_dir: &PathBuf,
) -> Result<()> {
    let mut raw_metas: Vec<(html::PageMeta, String)> = Vec::new();

    let mut stream = stream::iter(urls.iter().cloned())
        .map(|url| {
            let state = state.clone();
            async move { fetch_page_meta(&state, &url).await }
        })
        .buffer_unordered(args.max_concurrent);

    while let Some(result) = stream.next().await {
        if let Ok(Some((meta, section_group))) = result {
            if !meta.title.is_empty() {
                raw_metas.push((meta, section_group));
            }
        }
    }

    // === Canonicalization pass ===
    let mut entries: Vec<CanonicalEntry> = Vec::new();
    let mut dedupe_map: HashMap<String, Vec<usize>> = HashMap::new();

    for (meta, _) in &raw_metas {
        let normalized_section = heuristic::normalize_section(&meta.url);
        let clean_title = meta.title.split(" | ").next().unwrap_or(&meta.title).to_string();
        let key = dedupe_key(&normalized_section, &meta.entity_type, &clean_title);
        let idx = entries.len();
        entries.push(CanonicalEntry {
            title: clean_title,
            url: meta.url.clone(),
            description: meta.description.clone(),
            section: normalized_section,
            entity_type: meta.entity_type.clone(),
            version: meta.version.clone(),
        });
        dedupe_map.entry(key).or_default().push(idx);
    }

    let mut canonical: Vec<CanonicalEntry> = Vec::new();
    for (_key, indices) in &dedupe_map {
        if indices.is_empty() {
            continue;
        }
        let best_idx = indices
            .iter()
            .min_by_key(|&&i| version_priority(&entries[i].version))
            .copied()
            .unwrap_or(indices[0]);
        let mut best_entry = entries[best_idx].clone();
        if best_entry.description.len() < 20 {
            let longest_desc = indices
                .iter()
                .map(|&i| &entries[i].description)
                .filter(|d| d.len() >= 20)
                .max_by_key(|d| d.len());
            if let Some(d) = longest_desc {
                best_entry.description = d.clone();
            }
        }
        canonical.push(best_entry);
    }

    // LLM enrichment (always on)
    enrich_with_llm(&state.llm_config, &mut canonical).await;

    // Group by section
    let mut groups: BTreeMap<String, Vec<CanonicalEntry>> = BTreeMap::new();
    for entry in canonical {
        groups.entry(entry.section.clone()).or_default().push(entry);
    }
    for entries in groups.values_mut() {
        entries.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    }

    // Render
    let h1 = args.reference_title.clone().unwrap_or_else(|| {
        url::Url::parse(&args.sitemap_url)
            .map(|u| format!("{} Documentation", host_to_title(u.host_str().unwrap_or(""))))
            .unwrap_or_else(|_| "Documentation".to_string())
    });
    let desc = args.reference_desc.clone().unwrap_or_else(|| {
        format!("> Auto-generated reference index from {}", args.sitemap_url)
    });

    let mut output = format!("# {} for LLMs\n\n", h1);
    output.push_str(&format!("{}\n\n", desc));

    for (section, entries) in &groups {
        output.push_str(&format!("## {}\n\n", humanize_section(section)));
        for entry in entries {
            if entry.description.is_empty() {
                output.push_str(&format!("- [{}]({})\n", entry.title, entry.url));
            } else {
                output.push_str(&format!("- [{}]({}): {}\n", entry.title, entry.url, entry.description));
            }
        }
        output.push('\n');
    }

    let ref_path = output_dir.join("REFERENCE.md");
    std::fs::write(&ref_path, output)?;
    info!(
        "Written REFERENCE.md with {} sections and {} unique pages (deduplicated from {}) to {}",
        groups.len(),
        groups.values().map(|v| v.len()).sum::<usize>(),
        raw_metas.len(),
        ref_path.display()
    );
    Ok(())
}

async fn enrich_with_llm(llm_cfg: &llm::LlmConfig, canonical: &mut Vec<CanonicalEntry>) {
    info!(
        "Enriching {} summaries with LLM ({}→{} ), batch mode...",
        canonical.len(),
        llm_cfg.providers[0].model,
        llm_cfg.providers.get(1).map(|p| p.model.as_str()).unwrap_or("none")
    );

    let llm_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let llm_entries: Vec<llm::SummaryItem> = canonical
        .iter()
        .map(|e| llm::SummaryItem {
            title: e.title.clone(),
            url: e.url.clone(),
            description: e.description.clone(),
            entity_type: e.entity_type.clone(),
        })
        .collect();

    let summaries = llm::summarize_all(&llm_client, llm_cfg, &llm_entries).await;
    let mut updated = 0;
    for (i, summary) in summaries.iter().enumerate() {
        if !summary.is_empty() {
            canonical[i].description = summary.clone();
            updated += 1;
        }
    }
    info!("LLM enrichment: {} summaries updated ({} originals kept).", updated, canonical.len() - updated);
}

#[derive(Clone)]
struct CanonicalEntry {
    title: String,
    url: String,
    description: String,
    section: String,
    entity_type: String,
    version: Option<String>,
}

fn dedupe_key(section: &str, entity_type: &str, title: &str) -> String {
    format!("{}::{}::{}", section, entity_type, title.to_lowercase().trim())
}

fn version_priority(version: &Option<String>) -> u32 {
    match version {
        None => 0,
        Some(v) => {
            let lower = v.to_lowercase();
            if lower == "next" {
                return 1;
            }
            if lower == "latest" || lower == "stable" {
                return 2;
            }
            if let Some(dot_pos) = lower.find('.') {
                let major: u32 = lower[..dot_pos].parse().unwrap_or(0);
                let minor: u32 = lower[dot_pos + 1..].parse().unwrap_or(0);
                10000u32.saturating_sub(major * 100 + minor)
            } else {
                let num: u32 = lower.trim_start_matches('v').trim_start_matches('V').parse().unwrap_or(0);
                10000u32.saturating_sub(num * 100)
            }
        }
    }
}

fn host_to_title(host: &str) -> String {
    host.split('.')
        .filter(|p| !["www", "com", "org", "net", "io", "dev", "docs", "api"].contains(p))
        .next()
        .unwrap_or(host)
        .chars()
        .enumerate()
        .map(|(i, c)| if i == 0 { c.to_uppercase().next().unwrap_or(c) } else { c })
        .collect()
}

fn humanize_section(s: &str) -> String {
    let replaced = s.replace('-', " ").replace('_', " ");
    replaced
        .split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                None => String::new(),
                Some(first) => {
                    let rest = c.collect::<String>().to_lowercase();
                    format!("{}{}", first.to_uppercase(), rest)
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
