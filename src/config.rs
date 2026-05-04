use crate::llm;
use std::path::PathBuf;

#[derive(clap::Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Args {
    #[arg(long)]
    pub sitemap_url: String,

    #[arg(long, default_value = "./output")]
    pub output_dir: String,

    #[arg(long, default_value = "100")]
    pub max_concurrent: usize,

    #[arg(long, default_value = "Mozilla/5.0 (compatible; KragBot/1.0)")]
    pub user_agent: String,

    #[arg(long)]
    pub reference_title: Option<String>,

    #[arg(long)]
    pub reference_desc: Option<String>,
}

#[derive(Clone)]
pub struct AppState {
    pub client: reqwest::Client,
    pub output_dir: PathBuf,
    pub user_agent: String,
    pub llm_config: llm::LlmConfig,
}
