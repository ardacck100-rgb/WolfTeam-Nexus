//! User-authored guides, builds and notes (the local part of `WolfTeam` Social).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum GuideKind {
    Text,
    Guide,
    Build,
    VideoLink,
}

impl GuideKind {
    pub const ALL: [Self; 4] = [Self::Text, Self::Guide, Self::Build, Self::VideoLink];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Guide => "guide",
            Self::Build => "build",
            Self::VideoLink => "video",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == value)
    }

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Text => "guide.kind.text",
            Self::Guide => "guide.kind.guide",
            Self::Build => "guide.kind.build",
            Self::VideoLink => "guide.kind.video",
        }
    }
}

/// A locally stored post.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Guide {
    #[serde(default)]
    pub id: i64,
    pub kind: GuideKind,
    pub title: String,
    pub body: String,
    /// Optional external link (e.g. a video).
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub saved: bool,
    pub created_at: DateTime<Utc>,
}
