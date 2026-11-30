//! RSS feed parsing into [`NewsItem`]s.

use chrono::{DateTime, Utc};

use super::NetworkError;
use crate::models::NewsItem;

/// Maximum number of items taken from a single feed.
pub const MAX_ITEMS_PER_FEED: usize = 50;

/// Parses an RSS 2.0 document.
pub fn parse_rss(bytes: &[u8], fallback_source: &str) -> Result<Vec<NewsItem>, NetworkError> {
    let channel = rss::Channel::read_from(bytes).map_err(|e| NetworkError::Feed(e.to_string()))?;
    let source = if channel.title().trim().is_empty() {
        fallback_source.to_owned()
    } else {
        channel.title().trim().to_owned()
    };
    let items = channel
        .items()
        .iter()
        .filter_map(|item| {
            let link = item.link()?.trim().to_owned();
            if !crate::utils::validation::is_http_url(&link) {
                return None;
            }
            let title = strip_html(item.title().unwrap_or_default());
            if title.is_empty() {
                return None;
            }
            let guid = item
                .guid()
                .map(|g| g.value().to_owned())
                .filter(|g| !g.is_empty())
                .unwrap_or_else(|| link.clone());
            let published_at = item
                .pub_date()
                .and_then(|d| DateTime::parse_from_rfc2822(d).ok())
                .map(|d| d.with_timezone(&Utc));
            Some(NewsItem {
                guid,
                title,
                link,
                summary: crate::utils::format::truncate(
                    &strip_html(item.description().unwrap_or_default()),
                    400,
                ),
                source: source.clone(),
                published_at,
            })
        })
        .take(MAX_ITEMS_PER_FEED)
        .collect();
    Ok(items)
}

/// Removes tags and decodes the most common entities. Feed descriptions often
/// contain HTML; we only ever display plain text.
pub fn strip_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_tag = false;
    for c in input.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    decoded.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0"?>
<rss version="2.0"><channel><title>Test Feed</title><link>https://e.com</link><description>d</description>
<item><title>Yeni &amp; harika güncelleme</title><link>https://e.com/1</link><guid>g1</guid>
<pubDate>Mon, 02 Nov 2026 10:00:00 GMT</pubDate><description>&lt;b&gt;Kalın&lt;/b&gt; metin</description></item>
<item><title>Bad link</title><link>javascript:alert(1)</link></item>
<item><title>No guid</title><link>https://e.com/2</link></item>
</channel></rss>"#;

    #[test]
    fn parses_items_and_filters_unsafe_links() {
        let items = parse_rss(SAMPLE.as_bytes(), "fallback").unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Yeni & harika güncelleme");
        assert_eq!(items[0].summary, "Kalın metin");
        assert_eq!(items[0].source, "Test Feed");
        assert!(items[0].published_at.is_some());
        assert_eq!(items[1].guid, "https://e.com/2");
    }

    #[test]
    fn invalid_xml_is_an_error() {
        assert!(parse_rss(b"not xml", "x").is_err());
    }

    #[test]
    fn strips_tags() {
        assert_eq!(strip_html("<p>a <i>b</i></p>&nbsp;c"), "a b c");
    }
}
