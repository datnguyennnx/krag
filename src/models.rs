use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frontmatter {
    pub title: String,
    pub entity: String,
    pub entity_type: String,
    pub source_url: String,
    pub doc_version: Option<String>,
    pub path_from_url: String,
    pub section_group: String,
    pub aliases: Vec<String>,
    pub tags: Vec<String>,
    pub grep_hints: Vec<String>,
    pub last_normalized_by: String,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct EntityInfo {
    pub name: String,
    pub entity_type: String,
    pub section_group: String,
    pub relative_path: String,
    pub aliases: Vec<String>,
    pub grep_hints: Vec<String>,
}
