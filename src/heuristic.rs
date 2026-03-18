pub fn get_segments(url: &str) -> Vec<String> {
    if let Ok(parsed) = url::Url::parse(url) {
        parsed
            .path()
            .trim_matches('/')
            .split('/')
            .map(|s| s.to_string())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        vec![]
    }
}

pub fn extract_version_from_url(url: &str) -> Option<String> {
    let segments = get_segments(url);
    for seg in &segments {
        if seg.chars().any(|c| c.is_ascii_digit())
            && (seg.contains('.') || seg.starts_with('v') || seg.starts_with('V'))
        {
            return Some(seg.clone());
        }
        // Handle versions like "latest", "next", "beta"
        let lower = seg.to_lowercase();
        if [
            "latest", "next", "stable", "preview", "beta", "alpha", "canary", "dev",
        ]
        .contains(&lower.as_str())
        {
            return Some(seg.clone());
        }
    }
    None
}

pub fn extract_entity_name(url: &str) -> String {
    let segments = get_segments(url);
    if let Some(last) = segments.last() {
        let name = last.replace(".html", "").replace(".htm", "");
        if name == "index" || name.is_empty() {
            if segments.len() >= 2 {
                segments[segments.len() - 2].clone()
            } else {
                "index".to_string()
            }
        } else {
            name
        }
    } else {
        "index".to_string()
    }
}

pub fn infer_section_group(url: &str) -> String {
    let segments = get_segments(url);
    let clean_segs: Vec<String> = segments
        .iter()
        .map(|seg| seg.replace(".html", "").replace(".htm", ""))
        .filter(|clean| clean != "index" && !clean.is_empty())
        .collect();

    if clean_segs.len() >= 2 {
        clean_segs[clean_segs.len() - 2].clone()
    } else {
        "general".to_string()
    }
}

fn singularize(word: &str) -> String {
    if word.ends_with("ies") {
        format!("{}y", &word[..word.len() - 3])
    } else if word.ends_with("ses")
        || word.ends_with("xes")
        || word.ends_with("zes")
        || word.ends_with("ches")
        || word.ends_with("shes")
    {
        word[..word.len() - 2].to_string()
    } else if word.ends_with('s') && !word.ends_with("ss") && !word.ends_with("us") {
        word[..word.len() - 1].to_string()
    } else {
        word.to_string()
    }
}

pub fn infer_entity_type(url: &str) -> String {
    let group = infer_section_group(url);
    if group == "general" || group == "docs" || group == "api" {
        "guide".to_string()
    } else {
        singularize(&group)
    }
}
