//! Aim Trainer: WolfTeam-focused mini training drills.
//!
//! [`engine`] contains the complete game logic with an explicit clock and a
//! seeded RNG, so every mode is unit-tested deterministically. [`view`] only
//! translates input into engine calls and paints the arena.

pub mod engine;
pub mod progress;
pub mod view;

pub use view::AimTrainerPage;
