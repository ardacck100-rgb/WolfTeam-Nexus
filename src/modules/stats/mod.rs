//! `WolfTeam` Stats: manual match entry, derived statistics, charts and goals.
//!
//! Version 1 relies on manual entry. The calculation layer ([`calc`]) is
//! input-agnostic, so OCR, API or replay importers can be added later by
//! producing [`crate::models::NewMatch`] values.

pub mod calc;
pub mod form;
pub mod view;

pub use view::StatsPage;
