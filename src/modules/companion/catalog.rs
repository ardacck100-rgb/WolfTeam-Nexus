//! Loading and validating the data-driven catalog.

use std::collections::HashSet;
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::models::{Catalog, CatalogMeta};

/// On-disk format of every catalog file.
#[derive(Debug, Deserialize)]
#[serde(bound = "T: DeserializeOwned")]
struct DataFile<T> {
    #[serde(default)]
    meta: CatalogMeta,
    #[serde(default)]
    items: Vec<T>,
}

/// Embedded default files: `(file name, contents)`.
const EMBEDDED: [(&str, &str); 8] = [
    (
        "weapons.json",
        include_str!("../../../assets/data/weapons.json"),
    ),
    ("maps.json", include_str!("../../../assets/data/maps.json")),
    (
        "wolves.json",
        include_str!("../../../assets/data/wolves.json"),
    ),
    (
        "characters.json",
        include_str!("../../../assets/data/characters.json"),
    ),
    (
        "modes.json",
        include_str!("../../../assets/data/modes.json"),
    ),
    (
        "events.json",
        include_str!("../../../assets/data/events.json"),
    ),
    (
        "patch_notes.json",
        include_str!("../../../assets/data/patch_notes.json"),
    ),
    (
        "guides.json",
        include_str!("../../../assets/data/guides.json"),
    ),
];

fn embedded(name: &str) -> &'static str {
    EMBEDDED
        .iter()
        .find(|(n, _)| *n == name)
        .map_or("{}", |(_, c)| c)
}

/// Loads one section, preferring a valid override file.
fn section<T: DeserializeOwned>(
    name: &str,
    override_dir: Option<&Path>,
    warnings: &mut Vec<String>,
    metas: &mut Vec<CatalogMeta>,
) -> Vec<T> {
    if let Some(dir) = override_dir {
        let path = dir.join(name);
        if path.is_file() {
            match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|s| serde_json::from_str::<DataFile<T>>(&s).map_err(|e| e.to_string()))
            {
                Ok(file) => {
                    tracing::info!("using catalog override {}", path.display());
                    metas.push(file.meta);
                    return file.items;
                }
                Err(e) => warnings.push(format!("{}: {e}", path.display())),
            }
        }
    }
    match serde_json::from_str::<DataFile<T>>(embedded(name)) {
        Ok(file) => {
            metas.push(file.meta);
            file.items
        }
        Err(e) => {
            warnings.push(format!("embedded {name}: {e}"));
            Vec::new()
        }
    }
}

/// Loads the full catalog. Never fails: problems are returned as warnings.
pub fn load(override_dir: Option<&Path>) -> (Catalog, Vec<String>) {
    let mut warnings = Vec::new();
    let mut metas = Vec::new();
    let mut catalog = Catalog {
        meta: CatalogMeta::default(),
        weapons: section("weapons.json", override_dir, &mut warnings, &mut metas),
        maps: section("maps.json", override_dir, &mut warnings, &mut metas),
        wolves: section("wolves.json", override_dir, &mut warnings, &mut metas),
        characters: section("characters.json", override_dir, &mut warnings, &mut metas),
        modes: section("modes.json", override_dir, &mut warnings, &mut metas),
        events: section("events.json", override_dir, &mut warnings, &mut metas),
        patch_notes: section("patch_notes.json", override_dir, &mut warnings, &mut metas),
        // Guides carry their own sources, so their meta does not decide
        // whether the catalog is flagged as unverified.
        guides: section("guides.json", override_dir, &mut warnings, &mut Vec::new()),
    };
    catalog.meta = CatalogMeta {
        verified: !metas.is_empty() && metas.iter().all(|m| m.verified),
        note: metas
            .iter()
            .find(|m| !m.note.is_empty())
            .map(|m| m.note.clone())
            .unwrap_or_default(),
        revision: metas.iter().map(|m| m.revision).max().unwrap_or(0),
    };
    warnings.extend(validate(&catalog));
    (catalog, warnings)
}

/// Consistency checks: duplicate ids and dangling weapon references.
pub fn validate(catalog: &Catalog) -> Vec<String> {
    let mut problems = Vec::new();
    let mut check_unique = |kind: &str, ids: Vec<&str>| {
        let mut seen = HashSet::new();
        for id in ids {
            if !seen.insert(id) {
                problems.push(format!("duplicate {kind} id: {id}"));
            }
        }
    };
    check_unique(
        "weapon",
        catalog.weapons.iter().map(|w| w.id.as_str()).collect(),
    );
    check_unique("map", catalog.maps.iter().map(|m| m.id.as_str()).collect());
    check_unique(
        "wolf",
        catalog.wolves.iter().map(|w| w.id.as_str()).collect(),
    );
    check_unique(
        "character",
        catalog.characters.iter().map(|c| c.id.as_str()).collect(),
    );
    check_unique(
        "mode",
        catalog.modes.iter().map(|m| m.id.as_str()).collect(),
    );

    let weapon_ids: HashSet<&str> = catalog.weapons.iter().map(|w| w.id.as_str()).collect();
    let refs = catalog
        .maps
        .iter()
        .flat_map(|m| {
            m.recommended_weapons
                .iter()
                .map(move |w| (m.id.as_str(), w))
        })
        .chain(catalog.modes.iter().flat_map(|m| {
            m.recommended_equipment
                .iter()
                .map(move |w| (m.id.as_str(), w))
        }));
    for (owner, weapon) in refs {
        if !weapon_ids.contains(weapon.as_str()) {
            problems.push(format!("{owner} references unknown weapon {weapon}"));
        }
    }
    for e in &catalog.events {
        if e.ends_on < e.starts_on {
            problems.push(format!("event {} ends before it starts", e.id));
        }
    }
    let mut guide_ids = HashSet::new();
    for g in &catalog.guides {
        if !guide_ids.insert(g.id.as_str()) {
            problems.push(format!("duplicate guide id: {}", g.id));
        }
        if g.sources.is_empty() {
            problems.push(format!("guide {} has no sources", g.id));
        }
        for s in &g.sources {
            if !crate::utils::validation::is_http_url(&s.url) {
                problems.push(format!(
                    "guide {} has an invalid source URL: {}",
                    g.id, s.url
                ));
            }
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_is_valid() {
        let (catalog, warnings) = load(None);
        assert!(warnings.is_empty(), "{warnings:#?}");
        assert_ne!(catalog.weapons.len(), 0);
        assert_ne!(catalog.maps.len(), 0);
        assert_ne!(catalog.wolves.len(), 0);
        assert_ne!(catalog.modes.len(), 0);
        assert_ne!(catalog.guides.len(), 0);
        assert!(
            catalog.wolves.iter().all(|w| w.hp.is_some()),
            "every wolf should list its HP"
        );
    }

    #[test]
    fn override_replaces_section_and_bad_override_falls_back() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("wolves.json"),
            r#"{"meta":{"verified":true},"items":[{"id":"w","name":"Test Wolf"}]}"#,
        )
        .unwrap();
        std::fs::write(dir.path().join("maps.json"), "{ broken").unwrap();
        let (catalog, warnings) = load(Some(dir.path()));
        assert_eq!(catalog.wolves.len(), 1);
        assert_eq!(catalog.wolves[0].name, "Test Wolf");
        assert!(!catalog.maps.is_empty(), "broken override must fall back");
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn validation_reports_dangling_references() {
        let (mut catalog, _) = load(None);
        catalog.maps[0].recommended_weapons.push("nope".into());
        let dup = catalog.weapons[0].clone();
        catalog.weapons.push(dup);
        catalog.guides[0].sources[0].url = "javascript:alert(1)".into();
        let problems = validate(&catalog);
        assert!(problems.iter().any(|p| p.contains("invalid source URL")));
        assert!(problems.iter().any(|p| p.contains("unknown weapon nope")));
        assert!(problems.iter().any(|p| p.contains("duplicate weapon")));
    }
}
