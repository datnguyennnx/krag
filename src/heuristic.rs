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

fn infer_entity_type_inner(section_group: &str) -> String {
    if section_group == "general" || section_group == "docs" || section_group == "api" {
        "guide".to_string()
    } else {
        singularize(section_group)
    }
}

pub fn infer_entity_type_normalized(url: &str) -> String {
    infer_entity_type_inner(&normalize_section(url))
}

pub fn is_version_segment(seg: &str) -> bool {
    let lower = seg.to_lowercase();
    if ["latest", "next", "stable", "preview", "beta", "alpha", "canary", "dev"]
        .contains(&lower.as_str())
    {
        return true;
    }
    let has_digit = seg.chars().any(|c| c.is_ascii_digit());
    let has_dot = seg.contains('.');
    let starts_v = seg.starts_with('v') || seg.starts_with('V');
    has_digit && (has_dot || starts_v)
}

pub fn normalize_section(url: &str) -> String {
    let segments = get_segments(url);
    let clean_segs: Vec<String> = segments
        .iter()
        .map(|seg| seg.replace(".html", "").replace(".htm", ""))
        .filter(|clean| clean != "index" && !clean.is_empty())
        .collect();

    let non_version: Vec<&String> = clean_segs
        .iter()
        .filter(|s| !is_version_segment(s))
        .collect();

    if non_version.len() >= 3 {
        non_version[non_version.len() - 2].clone()
    } else if non_version.len() == 2 {
        non_version[1].clone()
    } else if non_version.len() == 1 {
        non_version[0].clone()
    } else {
        "general".to_string()
    }
}
