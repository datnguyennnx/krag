use scraper::{Html, Selector};

pub fn clean_html_content(html: &str) -> String {
    let document = Html::parse_document(html);
    let selectors = [
        "main",
        "article",
        "[role=\"main\"]",
        "[role=\"content\"]",
        ".content",
        ".main-content",
        ".post-content",
        ".documentation-content",
        "#content",
        "#main",
    ];

    for selector_str in selectors.iter() {
        if let Ok(selector) = Selector::parse(selector_str) {
            if let Some(element) = document.select(&selector).next() {
                let html_content = element.html();
                if html_content.len() > 200 {
                    return html_content;
                }
            }
        }
    }
    if let Ok(selector) = Selector::parse("body") {
        if let Some(body) = document.select(&selector).next() {
            return body.html();
        }
    }
    html.to_string()
}

/// Fast noise removal using simple string operations
pub fn remove_noise_elements(html: &str) -> String {
    let mut result = html.to_string();

    // Simple pattern-based removal - works well for most docs sites
    let noise_patterns = [
        "<nav",
        "</nav>",
        "<aside",
        "</aside>",
        "<footer",
        "</footer>",
        "<header",
        "</header>",
        "<script",
        "</script>",
        "<style",
        "</style>",
    ];

    // Multiple passes to handle nested tags
    for _ in 0..3 {
        let before = result.len();
        for pattern in &noise_patterns {
            if let Some(start) = result.find(pattern) {
                // Find the closing tag
                let end = result[start..]
                    .find('>')
                    .map(|i| start + i + 1)
                    .unwrap_or(start);
                result = format!("{}{}", &result[..start], &result[end..]);
            }
        }
        if result.len() == before {
            break;
        }
    }

    result
}

/// Simple markdown normalization
pub fn normalize_markdown(markdown: &str) -> String {
    let mut result = markdown.to_string();

    // Remove anchor links [text](#anchor)
    while let Some(start) = result.find("[...") {
        if let Some(paren_start) = result[start..].find("(#") {
            if let Some(paren_end) = result[start + paren_start..].find(')') {
                result = format!(
                    "{}{}{}",
                    &result[..start],
                    &result[start..start + paren_start],
                    &result[start + paren_start + paren_end + 1..]
                );
                continue;
            }
        }
        break;
    }

    // Remove duplicate newlines
    while result.contains("\n\n\n") {
        result = result.replace("\n\n\n", "\n\n");
    }

    result.trim().to_string()
}
