use scraper::{Html, Selector};

pub struct PageMeta {
    pub title: String,
    pub description: String,
    pub url: String,
    pub entity_type: String,
    pub version: Option<String>,
}

pub fn extract_page_title(html: &str) -> String {
    let document = Html::parse_document(html);
    if let Ok(selector) = Selector::parse("title") {
        if let Some(el) = document.select(&selector).next() {
            let text = el.text().collect::<Vec<_>>().join(" ");
            let trimmed = text.trim().to_string();
            if !trimmed.is_empty() {
                return trimmed;
            }
        }
    }
    String::new()
}

pub fn extract_page_description(html: &str) -> String {
    let document = Html::parse_document(html);

    if let Ok(selector) = Selector::parse(r#"meta[name="description"]"#) {
        if let Some(el) = document.select(&selector).next() {
            if let Some(content) = el.value().attr("content") {
                let trimmed = content.trim().to_string();
                if !trimmed.is_empty() {
                    return trimmed;
                }
            }
        }
    }
    if let Ok(selector) = Selector::parse(r#"meta[property="og:description"]"#) {
        if let Some(el) = document.select(&selector).next() {
            if let Some(content) = el.value().attr("content") {
                let trimmed = content.trim().to_string();
                if !trimmed.is_empty() {
                    return trimmed;
                }
            }
        }
    }
    String::new()
}
