//! Pure search, filter, sort and comparison logic for the catalog.

use std::cmp::Ordering;
use std::collections::HashSet;

use crate::models::{GameGuide, GuideCategory, Weapon, WeaponCategory};

/// Folds text for lenient, Turkish-aware matching: lower-case and strip the
/// Turkish diacritics so that "sniper", "Snıper" and "SNİPER" all match.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'ı' | 'i' | 'î' => 'i',
            'ş' => 's',
            'ğ' => 'g',
            'ü' | 'û' => 'u',
            'ö' => 'o',
            'ç' => 'c',
            'â' => 'a',
            other => other,
        })
        // Lower-casing 'İ' yields "i̇" (i + combining dot); drop the dot.
        .filter(|c| *c != '\u{307}')
        .collect()
}

/// `true` when every whitespace separated term of `query` occurs in one of
/// the `fields`.
pub fn matches_query(fields: &[&str], query: &str) -> bool {
    let query = fold(query);
    let haystack: Vec<String> = fields.iter().map(|f| fold(f)).collect();
    query
        .split_whitespace()
        .all(|term| haystack.iter().any(|h| h.contains(term)))
}

/// Guides in `category` (all when `None`) whose title, summary or tips
/// match `query`.
pub fn filter_guides<'a>(
    guides: &'a [GameGuide],
    category: Option<GuideCategory>,
    query: &str,
) -> Vec<&'a GameGuide> {
    guides
        .iter()
        .filter(|g| category.is_none_or(|c| g.category == c))
        .filter(|g| {
            if query.trim().is_empty() {
                return true;
            }
            let mut fields: Vec<&str> = vec![&g.title, &g.summary];
            fields.extend(g.sections.iter().map(|s| s.heading.as_str()));
            fields.extend(g.tips());
            matches_query(&fields, query)
        })
        .collect()
}

/// Sort keys for the weapon list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WeaponSort {
    #[default]
    Name,
    Damage,
    FireRate,
    Dps,
    Accuracy,
    Range,
    Recoil,
    Magazine,
}

impl WeaponSort {
    pub const ALL: [Self; 8] = [
        Self::Name,
        Self::Damage,
        Self::FireRate,
        Self::Dps,
        Self::Accuracy,
        Self::Range,
        Self::Recoil,
        Self::Magazine,
    ];

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Name => "weapon.sort.name",
            Self::Damage => "weapon.stat.damage",
            Self::FireRate => "weapon.stat.fire_rate",
            Self::Dps => "weapon.stat.dps",
            Self::Accuracy => "weapon.stat.accuracy",
            Self::Range => "weapon.stat.range",
            Self::Recoil => "weapon.stat.recoil",
            Self::Magazine => "weapon.stat.magazine",
        }
    }

    fn compare(self, a: &Weapon, b: &Weapon) -> Ordering {
        match self {
            Self::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            Self::Damage => a.damage.cmp(&b.damage),
            Self::FireRate => a.fire_rate.cmp(&b.fire_rate),
            Self::Dps => a.dps().total_cmp(&b.dps()),
            Self::Accuracy => a.accuracy.cmp(&b.accuracy),
            Self::Range => a.range.cmp(&b.range),
            Self::Recoil => a.recoil.cmp(&b.recoil),
            Self::Magazine => a.magazine.cmp(&b.magazine),
        }
    }
}

/// Weapon list filter state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WeaponFilter {
    pub query: String,
    pub category: Option<WeaponCategory>,
    pub favorites_only: bool,
    pub sort: WeaponSort,
    pub descending: bool,
}

/// Applies `filter` to `weapons`.
pub fn filter_weapons<'a, S: std::hash::BuildHasher>(
    weapons: &'a [Weapon],
    filter: &WeaponFilter,
    favorites: &HashSet<String, S>,
) -> Vec<&'a Weapon> {
    let mut out: Vec<&Weapon> = weapons
        .iter()
        .filter(|w| filter.category.is_none_or(|c| w.category == c))
        .filter(|w| !filter.favorites_only || favorites.contains(&w.id))
        .filter(|w| {
            filter.query.trim().is_empty()
                || matches_query(&[&w.name, &w.id, &w.description], &filter.query)
        })
        .collect();
    out.sort_by(|a, b| {
        let ord = filter.sort.compare(a, b);
        let ord = if filter.descending {
            ord.reverse()
        } else {
            ord
        };
        ord.then_with(|| a.name.cmp(&b.name))
    });
    out
}

/// One row of a side-by-side weapon comparison.
#[derive(Debug, Clone, PartialEq)]
pub struct ComparisonRow {
    pub label_key: &'static str,
    pub a: f32,
    pub b: f32,
    /// Display scale maximum for bars.
    pub max: f32,
    pub higher_is_better: bool,
}

impl ComparisonRow {
    /// `Some(true)` if `a` wins, `Some(false)` if `b` wins, `None` on a tie.
    pub fn a_wins(&self) -> Option<bool> {
        if (self.a - self.b).abs() < f32::EPSILON {
            None
        } else {
            Some((self.a > self.b) == self.higher_is_better)
        }
    }
}

/// Builds comparison rows for two weapons.
pub fn compare(a: &Weapon, b: &Weapon) -> Vec<ComparisonRow> {
    let row = |label_key, a: f32, b: f32, higher_is_better| ComparisonRow {
        label_key,
        a,
        b,
        max: a.max(b).max(1.0),
        higher_is_better,
    };
    vec![
        row("weapon.stat.damage", a.damage.into(), b.damage.into(), true),
        row(
            "weapon.stat.fire_rate",
            a.fire_rate.into(),
            b.fire_rate.into(),
            true,
        ),
        row("weapon.stat.dps", a.dps(), b.dps(), true),
        row(
            "weapon.stat.magazine",
            a.magazine.into(),
            b.magazine.into(),
            true,
        ),
        ComparisonRow {
            max: 100.0,
            ..row("weapon.stat.range", a.range.into(), b.range.into(), true)
        },
        ComparisonRow {
            max: 100.0,
            ..row(
                "weapon.stat.accuracy",
                a.accuracy.into(),
                b.accuracy.into(),
                true,
            )
        },
        ComparisonRow {
            max: 100.0,
            ..row(
                "weapon.stat.recoil",
                a.recoil.into(),
                b.recoil.into(),
                false,
            )
        },
    ]
}

/// Number of rows each weapon wins: `(a_wins, b_wins)`.
pub fn score(rows: &[ComparisonRow]) -> (usize, usize) {
    rows.iter().fold((0, 0), |(a, b), r| match r.a_wins() {
        Some(true) => (a + 1, b),
        Some(false) => (a, b + 1),
        None => (a, b),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weapon(id: &str, cat: WeaponCategory, damage: u16, recoil: u8) -> Weapon {
        Weapon {
            id: id.into(),
            name: id.to_uppercase(),
            category: cat,
            damage,
            fire_rate: 600,
            magazine: 30,
            range: 50,
            recoil,
            accuracy: 60,
            pros: vec![],
            cons: vec![],
            description: "keskin nişancı".into(),
            image: None,
        }
    }

    #[test]
    fn folding_handles_turkish_letters() {
        assert_eq!(fold("ŞİĞÜÖÇI"), "siguoci");
        assert!(matches_query(&["Keskin Nişancı Tüfeği"], "NİŞANCI tufe"));
        assert!(matches_query(&["AWM"], "awm"));
        assert!(!matches_query(&["AWM"], "ak"));
    }

    #[test]
    fn filters_sort_and_favorites() {
        let ws = vec![
            weapon("ak", WeaponCategory::AssaultRifle, 40, 70),
            weapon("mp5", WeaponCategory::Smg, 25, 30),
            weapon("awm", WeaponCategory::Sniper, 110, 90),
        ];
        let favs: HashSet<String> = ["mp5".to_owned()].into();

        let f = WeaponFilter {
            sort: WeaponSort::Damage,
            descending: true,
            ..WeaponFilter::default()
        };
        let ids: Vec<_> = filter_weapons(&ws, &f, &favs)
            .iter()
            .map(|w| w.id.as_str())
            .collect();
        assert_eq!(ids, ["awm", "ak", "mp5"]);

        let f = WeaponFilter {
            category: Some(WeaponCategory::Smg),
            ..WeaponFilter::default()
        };
        assert_eq!(filter_weapons(&ws, &f, &favs).len(), 1);

        let f = WeaponFilter {
            favorites_only: true,
            ..WeaponFilter::default()
        };
        assert_eq!(filter_weapons(&ws, &f, &favs)[0].id, "mp5");

        let f = WeaponFilter {
            query: "AW".into(),
            ..WeaponFilter::default()
        };
        assert_eq!(filter_weapons(&ws, &f, &favs)[0].id, "awm");
    }

    #[test]
    fn guide_filter_matches_tips_and_category() {
        let (catalog, _) = crate::modules::companion::catalog::load(None);
        let all = filter_guides(&catalog.guides, None, "");
        assert_eq!(all.len(), catalog.guides.len());
        let perf = filter_guides(&catalog.guides, Some(GuideCategory::Performance), "");
        assert!(
            perf.iter()
                .all(|g| g.category == GuideCategory::Performance)
        );
        // "aktarici" only appears inside a tip, and without Turkish letters.
        let hits = filter_guides(&catalog.guides, None, "aktarici sunucu");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].category, GuideCategory::Performance);
    }

    #[test]
    fn comparison_respects_lower_is_better() {
        let a = weapon("a", WeaponCategory::Smg, 30, 20);
        let b = weapon("b", WeaponCategory::Smg, 40, 80);
        let rows = compare(&a, &b);
        let recoil = rows
            .iter()
            .find(|r| r.label_key == "weapon.stat.recoil")
            .unwrap();
        assert_eq!(recoil.a_wins(), Some(true));
        let damage = rows
            .iter()
            .find(|r| r.label_key == "weapon.stat.damage")
            .unwrap();
        assert_eq!(damage.a_wins(), Some(false));
        let (sa, sb) = score(&rows);
        assert_eq!((sa, sb), (1, 2)); // recoil vs damage + dps; rest tie
    }
}
