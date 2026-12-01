//! Lightweight localisation.
//!
//! Translations are flat `key = "value"` TOML tables embedded into the binary
//! (`assets/locales/*.toml`). Lookups are allocation free: [`t`] returns a
//! `&'static str`. A missing key falls back to Turkish and finally to the key
//! itself, so a forgotten translation is visible but never crashes.
//!
//! Adding a language: add a variant to [`Language`], a TOML file and a branch
//! in [`table`]. The `locale_files_have_identical_keys` test keeps files in
//! sync.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

/// Supported UI languages.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Turkish,
    English,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::Turkish, Self::English];

    /// Native name of the language (not translated on purpose).
    pub const fn native_name(self) -> &'static str {
        match self {
            Self::Turkish => "Türkçe",
            Self::English => "English",
        }
    }

    const fn index(self) -> u8 {
        match self {
            Self::Turkish => 0,
            Self::English => 1,
        }
    }

    const fn from_index(i: u8) -> Self {
        match i {
            1 => Self::English,
            _ => Self::Turkish,
        }
    }
}

type Table = HashMap<String, &'static str>;

fn parse(source: &'static str) -> Table {
    // Values are leaked once per process; the tables live for the whole
    // program anyway, and this keeps `t` allocation free.
    let parsed: HashMap<String, String> = toml::from_str(source).unwrap_or_else(|e| {
        tracing::error!("locale file is invalid: {e}");
        HashMap::new()
    });
    parsed
        .into_iter()
        .map(|(k, v)| (k, &*Box::leak(v.into_boxed_str())))
        .collect()
}

static TR: LazyLock<Table> = LazyLock::new(|| parse(include_str!("../../assets/locales/tr.toml")));
static EN: LazyLock<Table> = LazyLock::new(|| parse(include_str!("../../assets/locales/en.toml")));

static CURRENT: AtomicU8 = AtomicU8::new(0);

fn table(lang: Language) -> &'static Table {
    match lang {
        Language::Turkish => &TR,
        Language::English => &EN,
    }
}

/// Changes the active language for subsequent [`t`] calls.
pub fn set_language(lang: Language) {
    CURRENT.store(lang.index(), Ordering::Relaxed);
}

/// The active language.
pub fn language() -> Language {
    Language::from_index(CURRENT.load(Ordering::Relaxed))
}

/// Translates `key` into the active language.
pub fn t(key: &'static str) -> &'static str {
    translate(language(), key)
}

/// Translates `key` into `lang`.
pub fn translate(lang: Language, key: &'static str) -> &'static str {
    table(lang)
        .get(key)
        .or_else(|| TR.get(key))
        .copied()
        .unwrap_or(key)
}

/// Translates a template and replaces `{}` with `arg`.
pub fn tf(key: &'static str, arg: impl std::fmt::Display) -> String {
    t(key).replacen("{}", &arg.to_string(), 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn locale_files_have_identical_keys() {
        let tr: BTreeSet<_> = TR.keys().collect();
        let en: BTreeSet<_> = EN.keys().collect();
        assert_ne!(tr.len(), 0);
        let only_tr: Vec<_> = tr.difference(&en).collect();
        let only_en: Vec<_> = en.difference(&tr).collect();
        assert!(only_tr.is_empty(), "missing in en.toml: {only_tr:?}");
        assert!(only_en.is_empty(), "missing in tr.toml: {only_en:?}");
    }

    /// `section.name` style identifiers (lower-case ASCII, digits, `_`).
    fn is_key_like(key: &str) -> bool {
        key.contains('.')
            && key.starts_with(|c: char| c.is_ascii_lowercase())
            && !key.ends_with('.')
            && key
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '.' || c == '_' || c.is_ascii_digit())
    }

    /// Scans the sources for `t("...")`-style lookups and checks that every
    /// literal key exists, so typos are caught by `cargo test`.
    #[test]
    fn every_key_used_in_source_exists() {
        fn visit(dir: &std::path::Path, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    visit(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push(std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let mut sources = Vec::new();
        visit(
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
            &mut sources,
        );

        let mut missing = BTreeSet::new();
        for src in &sources {
            for marker in ["t(\"", "tf(\"", "translate(lang, \""] {
                for (idx, _) in src.match_indices(marker) {
                    // Ignore matches that are part of a longer identifier.
                    let prev = src[..idx].chars().next_back();
                    if prev.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let rest = &src[idx + marker.len()..];
                    let Some(end) = rest.find('"') else { continue };
                    let key = &rest[..end];
                    if is_key_like(key) && !TR.contains_key(key) {
                        missing.insert(key.to_owned());
                    }
                }
            }
            // Keys returned from `i18n_key()` style functions.
            for line in src.lines() {
                let line = line.trim();
                if let Some(pos) = line.find("=> \"") {
                    let rest = &line[pos + 4..];
                    if let Some(end) = rest.find('"') {
                        let key = &rest[..end];
                        if is_key_like(key) && !TR.contains_key(key) {
                            missing.insert(key.to_owned());
                        }
                    }
                }
            }
        }
        assert!(
            missing.is_empty(),
            "keys missing from tr.toml: {missing:#?}"
        );
    }

    #[test]
    fn unknown_key_falls_back_to_key() {
        assert_eq!(
            translate(Language::English, "does.not.exist"),
            "does.not.exist"
        );
    }
}
