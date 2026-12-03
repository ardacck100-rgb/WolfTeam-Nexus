//! Pure search over everything the app knows locally.

use crate::app::Route;
use crate::app::context::Focus;
use crate::i18n::t;
use crate::models::{Catalog, Guide};
use crate::modules::companion::filter::{fold, matches_query};

/// Kind of a search hit, used for the icon and grouping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitKind {
    Page,
    Weapon,
    Map,
    Wolf,
    Character,
    Mode,
    Event,
    Patch,
    Guide,
    GameGuide,
}

impl HitKind {
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Page => "➡",
            Self::Weapon => "🔫",
            Self::Map => "🗺",
            Self::Wolf => "🐺",
            Self::Character => "👤",
            Self::Mode => "🎮",
            Self::Event => "📅",
            Self::Patch => "📝",
            Self::Guide => "📚",
            Self::GameGuide => "🎓",
        }
    }

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Page => "search.kind.page",
            Self::Weapon => "search.kind.weapon",
            Self::Map => "search.kind.map",
            Self::Wolf => "search.kind.wolf",
            Self::Character => "search.kind.character",
            Self::Mode => "search.kind.mode",
            Self::Event => "search.kind.event",
            Self::Patch => "search.kind.patch",
            Self::Guide => "search.kind.guide",
            Self::GameGuide => "search.kind.game_guide",
        }
    }
}

/// One result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub kind: HitKind,
    pub title: String,
    pub route: Route,
    pub focus: Option<Focus>,
    /// Lower is better.
    rank: u8,
}

/// Ranks a title: exact (0) < prefix (1) < contains (2) < other field (3).
fn rank(title: &str, query: &str) -> u8 {
    let (t, q) = (fold(title), fold(query.trim()));
    if t == q {
        0
    } else if t.starts_with(&q) {
        1
    } else if t.contains(&q) {
        2
    } else {
        3
    }
}

/// Searches everything, best matches first, at most `limit` hits.
pub fn search(catalog: &Catalog, guides: &[Guide], query: &str, limit: usize) -> Vec<SearchHit> {
    let query = query.trim();
    if query.chars().count() < 2 {
        return Vec::new();
    }
    let mut hits = Vec::new();
    let mut push = |kind, title: &str, fields: &[&str], route, focus| {
        if matches_query(fields, query) {
            hits.push(SearchHit {
                kind,
                title: title.to_owned(),
                route,
                focus,
                rank: rank(title, query),
            });
        }
    };

    for r in Route::ALL {
        let name = t(r.i18n_key());
        push(HitKind::Page, name, &[name], r, None);
    }
    for w in &catalog.weapons {
        push(
            HitKind::Weapon,
            &w.name,
            &[&w.name, &w.id, t(w.category.i18n_key())],
            Route::Companion,
            Some(Focus::Weapon(w.id.clone())),
        );
    }
    for m in &catalog.maps {
        push(
            HitKind::Map,
            &m.name,
            &[&m.name, &m.description],
            Route::Companion,
            Some(Focus::Map(m.id.clone())),
        );
    }
    for w in &catalog.wolves {
        push(
            HitKind::Wolf,
            &w.name,
            &[&w.name, &w.playstyle],
            Route::Companion,
            Some(Focus::Wolf(w.id.clone())),
        );
    }
    for c in &catalog.characters {
        push(
            HitKind::Character,
            &c.name,
            &[&c.name],
            Route::Companion,
            Some(Focus::Character(c.id.clone())),
        );
    }
    for m in &catalog.modes {
        push(
            HitKind::Mode,
            &m.name,
            &[&m.name, &m.win_condition],
            Route::Companion,
            Some(Focus::Mode(m.id.clone())),
        );
    }
    for e in &catalog.events {
        push(
            HitKind::Event,
            &e.title,
            &[&e.title, &e.description],
            Route::Companion,
            Some(Focus::Events),
        );
    }
    for n in &catalog.patch_notes {
        let joined = n.highlights.join(" ");
        push(
            HitKind::Patch,
            &n.version,
            &[&n.version, &joined],
            Route::Companion,
            Some(Focus::PatchNotes),
        );
    }
    for g in &catalog.guides {
        let headings: Vec<&str> = g.sections.iter().map(|s| s.heading.as_str()).collect();
        let joined = headings.join(" ");
        push(
            HitKind::GameGuide,
            &g.title,
            &[&g.title, &g.summary, &joined, t(g.category.i18n_key())],
            Route::Companion,
            Some(Focus::GameGuide(g.id.clone())),
        );
    }
    for g in guides {
        push(
            HitKind::Guide,
            &g.title,
            &[&g.title, &g.body],
            Route::Social,
            Some(Focus::Guide(g.id)),
        );
    }

    hits.sort_by(|a, b| {
        a.rank
            .cmp(&b.rank)
            .then_with(|| a.title.len().cmp(&b.title.len()))
    });
    hits.truncate(limit);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::companion::catalog;

    #[test]
    fn short_queries_return_nothing() {
        let (c, _) = catalog::load(None);
        assert_eq!(search(&c, &[], "a", 10).len(), 0);
    }

    #[test]
    fn finds_weapons_and_ranks_prefix_first() {
        let (c, _) = catalog::load(None);
        let first = &c.weapons[0];
        let hits = search(&c, &[], &first.name, 10);
        assert_eq!(hits[0].title, first.name);
        assert_eq!(hits[0].focus, Some(Focus::Weapon(first.id.clone())));
    }

    #[test]
    fn finds_guides() {
        let (c, _) = catalog::load(None);
        let g = Guide {
            id: 7,
            kind: crate::models::GuideKind::Build,
            title: "Gizli taktik notlarım".into(),
            body: String::new(),
            link: None,
            saved: false,
            created_at: chrono::Utc::now(),
        };
        let hits = search(&c, &[g], "gizli taktik", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].route, Route::Social);
    }

    #[test]
    fn finds_game_guides() {
        let (c, _) = catalog::load(None);
        let g = &c.guides[0];
        let hits = search(&c, &[], &g.title, 10);
        assert!(
            hits.iter()
                .any(|h| h.focus == Some(Focus::GameGuide(g.id.clone())))
        );
    }

    #[test]
    fn respects_limit() {
        let (c, _) = catalog::load(None);
        assert!(search(&c, &[], "an", 3).len() <= 3);
    }
}
