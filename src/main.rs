mod config;
mod crawler;
mod heuristic;
mod html;
mod models;

use config::Args;
use crawler::{fetch_and_process, url_to_file_path};
use models::EntityInfo;

use anyhow::{Context, Result};
use clap::Parser;
use futures::stream::{self, StreamExt};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashMap;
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

    // HTTP/1.1 with Connection Pooling Optimization
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .pool_max_idle_per_host(args.max_concurrent)
        .pool_idle_timeout(std::time::Duration::from_secs(30))
        .build()?;

    let state = config::AppState {
        client,
        output_dir: output_dir.clone(),
        user_agent: args.user_agent.clone(),
    };

    info!("Fetching sitemap: {}", args.sitemap_url);
    
    let response = state
        .client
        .get(&args.sitemap_url)
        .send()
        .await?
        .text()
        .await?;
    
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

    info!("Found {} URLs. Crawling with max_concurrent={}...", urls.len(), args.max_concurrent);

    let mut entity_store: HashMap<String, EntityInfo> = HashMap::new();

    // Use stream::buffer_unordered for efficient concurrency control
    let mut stream = stream::iter(urls)
        .map(|url| {
            let state = state.clone();
            let sitemap_url = args.sitemap_url.clone();
            async move {
                if let Ok(Some((content, _entity_name, _relative_path, info))) =
                    fetch_and_process(&state, &sitemap_url, &url).await
                {
                    if let Ok(path) = url_to_file_path(&state.output_dir, &url) {
                        if let Some(parent) = path.parent() {
                            let _ = fs::create_dir_all(parent).await;
                        }
                        if fs::write(&path, content).await.is_ok() {
                            info!("Saved: {}", path.display());
                            return Some(info);
                        }
                    }
                }
                None
            }
        })
        .buffer_unordered(args.max_concurrent);

    // Collect results without mutex
    while let Some(result) = stream.next().await {
        if let Some(info) = result {
            entity_store.insert(info.name.clone(), info);
        }
    }

    let index_dir = output_dir.join("_index");
    fs::create_dir_all(&index_dir).await?;

    // Use std::fs for final write (one-time operation)
    let tsv_content: String = entity_store
        .values()
        .map(|info| {
            format!(
                "{}\t{}\t{}\t{}",
                info.name, info.entity_type, info.section_group, info.relative_path
            )
        })
        .collect::<Vec<_>>()
        .join("\n");

    std::fs::write(index_dir.join("entities.tsv"), tsv_content)?;

    info!(
        "Done! Crawled and processed {} files.",
        entity_store.len()
    );
    Ok(())
}
