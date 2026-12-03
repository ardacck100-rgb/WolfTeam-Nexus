//! Shared domain models.
//!
//! Models are plain data: they carry no I/O and no UI code, so every module
//! (and every test) can use them freely. Persistence lives in
//! [`crate::database`], presentation in each feature module's `view`.

pub mod aim;
pub mod catalog;
pub mod goal;
pub mod guide;
pub mod match_record;
pub mod news;
pub mod profile;

pub use aim::{AimModeKind, AimSessionRecord};
pub use catalog::{
    Catalog, CatalogMeta, GameEvent, GameGuide, GameMap, GameMode, GuideCategory, GuideSection,
    HumanCharacter, PatchNote, SourceLink, Weapon, WeaponCategory, Wolf,
};
pub use goal::{Goal, GoalKind};
pub use guide::{Guide, GuideKind};
pub use match_record::{MatchOutcome, MatchRecord, NewMatch};
pub use news::NewsItem;
pub use profile::Profile;
