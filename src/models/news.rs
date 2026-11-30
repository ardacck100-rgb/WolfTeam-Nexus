//! News items fetched from RSS feeds.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewsItem {
    /// Stable identifier (RSS guid, or the link when no guid is present).
    pub guid: String,
    pub title: String,
    pub link: String,
    #[serde(default)]
    pub summary: String,
    pub source: String,
    pub published_at: Option<DateTime<Utc>>,
}
