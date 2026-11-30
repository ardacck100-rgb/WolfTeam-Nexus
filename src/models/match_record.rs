//! Manually entered match results.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Result of a match.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum MatchOutcome {
    Win,
    Lose,
    Draw,
}

impl MatchOutcome {
    pub const ALL: [Self; 3] = [Self::Win, Self::Lose, Self::Draw];

    /// Stable database representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Win => "win",
            Self::Lose => "lose",
            Self::Draw => "draw",
        }
    }

    /// Parses the database representation.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "win" => Some(Self::Win),
            "lose" => Some(Self::Lose),
            "draw" => Some(Self::Draw),
            _ => None,
        }
    }

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Win => "outcome.win",
            Self::Lose => "outcome.lose",
            Self::Draw => "outcome.draw",
        }
    }
}

/// Input for a new match, before it has been persisted.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NewMatch {
    pub played_at: DateTime<Utc>,
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    pub headshots: u32,
    pub duration_secs: u32,
    pub outcome: MatchOutcome,
    pub weapon: String,
    pub map: String,
    pub mode: String,
    #[serde(default)]
    pub notes: String,
}

/// A persisted match.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MatchRecord {
    pub id: i64,
    #[serde(flatten)]
    pub data: NewMatch,
}

impl MatchRecord {
    /// Kill/death ratio of this single match. Zero deaths count as one so a
    /// flawless match does not produce infinity.
    pub fn kd(&self) -> f64 {
        f64::from(self.data.kills) / f64::from(self.data.deaths.max(1))
    }
}
