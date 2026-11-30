//! Static game knowledge: weapons, maps, wolves, characters, modes, events and
//! patch notes.
//!
//! The catalog is data-driven: it is deserialised from JSON files shipped in
//! `assets/data/` (embedded into the binary) and can be overridden by files in
//! the user's data directory. This lets the community correct and extend the
//! data without touching Rust code.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Provenance information attached to every catalog file.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogMeta {
    /// `true` once the values have been checked against the live game.
    #[serde(default)]
    pub verified: bool,
    /// Free-form note shown to the user (source, caveats, ...).
    #[serde(default)]
    pub note: String,
    /// Data revision, bumped by contributors.
    #[serde(default)]
    pub revision: u32,
}

/// Weapon classes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum WeaponCategory {
    AssaultRifle,
    Smg,
    Sniper,
    Shotgun,
    MachineGun,
    Pistol,
    Melee,
    Throwable,
}

impl WeaponCategory {
    /// Every category in display order.
    pub const ALL: [Self; 8] = [
        Self::AssaultRifle,
        Self::Smg,
        Self::Sniper,
        Self::Shotgun,
        Self::MachineGun,
        Self::Pistol,
        Self::Melee,
        Self::Throwable,
    ];

    /// Translation key for the category label.
    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::AssaultRifle => "weapon.cat.assault_rifle",
            Self::Smg => "weapon.cat.smg",
            Self::Sniper => "weapon.cat.sniper",
            Self::Shotgun => "weapon.cat.shotgun",
            Self::MachineGun => "weapon.cat.machine_gun",
            Self::Pistol => "weapon.cat.pistol",
            Self::Melee => "weapon.cat.melee",
            Self::Throwable => "weapon.cat.throwable",
        }
    }

    /// Glyph used when no weapon image is available.
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::AssaultRifle | Self::MachineGun | Self::Smg | Self::Pistol => "🔫",
            Self::Sniper => "🎯",
            Self::Shotgun => "💥",
            Self::Melee => "🗡",
            Self::Throwable => "💣",
        }
    }
}

/// A weapon entry. Numeric ratings use a 0–100 scale unless noted.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Weapon {
    pub id: String,
    pub name: String,
    pub category: WeaponCategory,
    /// Damage per bullet (body shot).
    pub damage: u16,
    /// Rounds per minute.
    pub fire_rate: u16,
    /// Magazine capacity.
    pub magazine: u16,
    /// Effective range rating (0–100).
    pub range: u8,
    /// Recoil rating (0–100, lower is easier to control).
    pub recoil: u8,
    /// Accuracy rating (0–100).
    pub accuracy: u8,
    #[serde(default)]
    pub pros: Vec<String>,
    #[serde(default)]
    pub cons: Vec<String>,
    #[serde(default)]
    pub description: String,
    /// Relative path to an image inside the assets / data directory.
    #[serde(default)]
    pub image: Option<String>,
}

impl Weapon {
    /// Theoretical damage per second, assuming every bullet lands.
    pub fn dps(&self) -> f32 {
        f32::from(self.damage) * f32::from(self.fire_rate) / 60.0
    }
}

/// A map entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameMap {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub spawn_points: Vec<String>,
    #[serde(default)]
    pub sniper_zones: Vec<String>,
    #[serde(default)]
    pub close_combat_zones: Vec<String>,
    /// Weapon ids recommended on this map.
    #[serde(default)]
    pub recommended_weapons: Vec<String>,
    #[serde(default)]
    pub tips: Vec<String>,
}

/// A wolf (transformation) character.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Wolf {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub traits: Vec<String>,
    #[serde(default)]
    pub advantages: Vec<String>,
    #[serde(default)]
    pub disadvantages: Vec<String>,
    #[serde(default)]
    pub playstyle: String,
}

/// A human character.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HumanCharacter {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub abilities: Vec<String>,
    #[serde(default)]
    pub advantages: Vec<String>,
}

/// A game mode.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameMode {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub rules: Vec<String>,
    #[serde(default)]
    pub win_condition: String,
    #[serde(default)]
    pub tactics: Vec<String>,
    /// Weapon ids recommended for this mode.
    #[serde(default)]
    pub recommended_equipment: Vec<String>,
}

/// An in-game event.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameEvent {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
}

impl GameEvent {
    /// Whether the event is running on `today`.
    pub fn is_active(&self, today: NaiveDate) -> bool {
        self.starts_on <= today && today <= self.ends_on
    }

    /// Whether the event has not started yet on `today`.
    pub fn is_upcoming(&self, today: NaiveDate) -> bool {
        today < self.starts_on
    }
}

/// Game patch notes for one version.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PatchNote {
    pub version: String,
    pub date: NaiveDate,
    #[serde(default)]
    pub highlights: Vec<String>,
}

/// Every piece of static game knowledge, loaded once at start-up.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    pub meta: CatalogMeta,
    pub weapons: Vec<Weapon>,
    pub maps: Vec<GameMap>,
    pub wolves: Vec<Wolf>,
    pub characters: Vec<HumanCharacter>,
    pub modes: Vec<GameMode>,
    pub events: Vec<GameEvent>,
    pub patch_notes: Vec<PatchNote>,
}

impl Catalog {
    /// Looks a weapon up by id.
    pub fn weapon(&self, id: &str) -> Option<&Weapon> {
        self.weapons.iter().find(|w| w.id == id)
    }

    /// Looks a map up by id.
    pub fn map(&self, id: &str) -> Option<&GameMap> {
        self.maps.iter().find(|m| m.id == id)
    }

    /// The most recent patch note, if any.
    pub fn latest_patch(&self) -> Option<&PatchNote> {
        self.patch_notes.iter().max_by_key(|p| p.date)
    }

    /// Events that are active or upcoming on `today`, sorted by start date.
    pub fn current_and_upcoming_events(&self, today: NaiveDate) -> Vec<&GameEvent> {
        let mut events: Vec<_> = self.events.iter().filter(|e| e.ends_on >= today).collect();
        events.sort_by_key(|e| e.starts_on);
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn event_activity_window_is_inclusive() {
        let e = GameEvent {
            id: "e".into(),
            title: "t".into(),
            description: String::new(),
            starts_on: date(2026, 1, 10),
            ends_on: date(2026, 1, 12),
        };
        assert!(e.is_upcoming(date(2026, 1, 9)));
        assert!(e.is_active(date(2026, 1, 10)));
        assert!(e.is_active(date(2026, 1, 12)));
        assert!(!e.is_active(date(2026, 1, 13)));
    }

    #[test]
    fn dps_uses_rpm() {
        let w = Weapon {
            id: "x".into(),
            name: "x".into(),
            category: WeaponCategory::Smg,
            damage: 30,
            fire_rate: 600,
            magazine: 30,
            range: 50,
            recoil: 50,
            accuracy: 50,
            pros: vec![],
            cons: vec![],
            description: String::new(),
            image: None,
        };
        assert!((w.dps() - 300.0).abs() < f32::EPSILON);
    }
}
