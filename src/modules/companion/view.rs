//! Companion page UI.

use std::collections::HashSet;

use egui::{Align, Layout, RichText, ScrollArea, Ui, Vec2};

use super::filter::{self, WeaponFilter, WeaponSort};
use crate::app::AppContext;
use crate::app::context::Focus;
use crate::app::task::{Pending, take_result};
use crate::i18n::{t, tf};
use crate::models::{Catalog, GuideCategory, NewsItem, SourceLink, Weapon, WeaponCategory};
use crate::theme::Palette;
use crate::ui::widgets;
use crate::utils::format;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Weapons,
    Guides,
    Maps,
    Wolves,
    Characters,
    Modes,
    News,
    Events,
    PatchNotes,
}

impl Tab {
    const ALL: [Self; 9] = [
        Self::Weapons,
        Self::Guides,
        Self::Maps,
        Self::Wolves,
        Self::Characters,
        Self::Modes,
        Self::News,
        Self::Events,
        Self::PatchNotes,
    ];

    const fn i18n_key(self) -> &'static str {
        match self {
            Self::Weapons => "companion.tab.weapons",
            Self::Guides => "companion.tab.guides",
            Self::Maps => "companion.tab.maps",
            Self::Wolves => "companion.tab.wolves",
            Self::Characters => "companion.tab.characters",
            Self::Modes => "companion.tab.modes",
            Self::News => "companion.tab.news",
            Self::Events => "companion.tab.events",
            Self::PatchNotes => "companion.tab.patch_notes",
        }
    }
}

const FAVORITE_KIND: &str = "weapon";
const LIST_WIDTH: f32 = 300.0;

/// State of the companion page.
#[derive(Default)]
pub struct CompanionPage {
    tab: Tab,
    filter: WeaponFilter,
    favorites: HashSet<String>,
    favorites_rev: Option<u64>,
    favorites_task: Option<Pending<anyhow::Result<Vec<String>>>>,
    selected_weapon: Option<String>,
    compare_with: Option<String>,
    selected_map: Option<String>,
    selected_wolf: Option<String>,
    selected_character: Option<String>,
    selected_mode: Option<String>,
    selected_guide: Option<String>,
    guide_query: String,
    guide_category: Option<GuideCategory>,
    warnings_dismissed: bool,
}

impl CompanionPage {
    /// Jumps to a specific catalog entry (from search or the dashboard).
    pub fn focus(&mut self, focus: &Focus) {
        match focus {
            Focus::Weapon(id) => {
                self.tab = Tab::Weapons;
                self.selected_weapon = Some(id.clone());
                self.filter = WeaponFilter::default();
            }
            Focus::Map(id) => {
                self.tab = Tab::Maps;
                self.selected_map = Some(id.clone());
            }
            Focus::Wolf(id) => {
                self.tab = Tab::Wolves;
                self.selected_wolf = Some(id.clone());
            }
            Focus::Character(id) => {
                self.tab = Tab::Characters;
                self.selected_character = Some(id.clone());
            }
            Focus::Mode(id) => {
                self.tab = Tab::Modes;
                self.selected_mode = Some(id.clone());
            }
            Focus::Events => self.tab = Tab::Events,
            Focus::PatchNotes => self.tab = Tab::PatchNotes,
            Focus::News => self.tab = Tab::News,
            Focus::GameGuide(id) => {
                self.tab = Tab::Guides;
                self.selected_guide = Some(id.clone());
                self.guide_query.clear();
                self.guide_category = None;
            }
            Focus::Guide(_) => {}
        }
    }

    fn sync_favorites(&mut self, ctx: &mut AppContext) {
        if self.favorites_rev != Some(ctx.revisions.favorites) && self.favorites_task.is_none() {
            self.favorites_rev = Some(ctx.revisions.favorites);
            let repo = ctx.db.favorites();
            self.favorites_task = Some(
                ctx.spawner
                    .spawn(async move { Ok(repo.list(FAVORITE_KIND).await?) }),
            );
        }
        match take_result(&mut self.favorites_task) {
            Some(Ok(list)) => self.favorites = list.into_iter().collect(),
            Some(Err(e)) => {
                tracing::error!("loading favorites failed: {e:#}");
                ctx.toasts.error(t("error.load_failed"));
            }
            None => {}
        }
    }

    fn toggle_favorite(&mut self, ctx: &mut AppContext, id: &str) {
        let now_favorite = !self.favorites.contains(id);
        if now_favorite {
            self.favorites.insert(id.to_owned());
        } else {
            self.favorites.remove(id);
        }
        let repo = ctx.db.favorites();
        let id = id.to_owned();
        ctx.spawner.detach(async move {
            if let Err(e) = repo.set(FAVORITE_KIND, &id, now_favorite).await {
                tracing::error!("saving favorite failed: {e}");
            }
        });
    }

    pub fn ui(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        self.sync_favorites(ctx);
        let p = ctx.palette;
        widgets::page_header(ui, &p, t("nav.companion"), t("companion.subtitle"));

        if !ctx.catalog.meta.verified {
            widgets::card(ui, &p, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("⚠").color(p.accent));
                    ui.label(RichText::new(t("companion.unverified")).color(p.text_weak));
                });
            });
            ui.add_space(4.0);
        }
        if !ctx.catalog_warnings.is_empty() && !self.warnings_dismissed {
            widgets::card(ui, &p, |ui| {
                ui.label(RichText::new(t("companion.catalog_warnings")).color(p.danger));
                for w in ctx.catalog_warnings.iter().take(5) {
                    ui.label(RichText::new(w).small().color(p.text_weak));
                }
                if ui.button(t("common.dismiss")).clicked() {
                    self.warnings_dismissed = true;
                }
            });
        }

        ui.horizontal_wrapped(|ui| {
            for tab in Tab::ALL {
                if widgets::chip(ui, &p, t(tab.i18n_key()), self.tab == tab).clicked() {
                    self.tab = tab;
                }
            }
        });
        ui.add_space(6.0);

        let catalog = ctx.catalog.clone();
        match self.tab {
            Tab::Weapons => self.weapons_tab(ui, ctx, &catalog),
            Tab::Maps => self.maps_tab(ui, &p, &catalog),
            Tab::Wolves => self.wolves_tab(ui, &p, &catalog),
            Tab::Characters => self.characters_tab(ui, &p, &catalog),
            Tab::Modes => self.modes_tab(ui, &p, &catalog),
            Tab::Guides => self.guides_tab(ui, &p, &catalog),
            Tab::News => news_tab(ui, ctx),
            Tab::Events => events_tab(ui, &p, &catalog),
            Tab::PatchNotes => patch_notes_tab(ui, &p, &catalog),
        }
    }

    // -- Weapons -----------------------------------------------------------

    fn weapons_tab(&mut self, ui: &mut Ui, ctx: &mut AppContext, catalog: &Catalog) {
        let p = ctx.palette;
        // Filter bar
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.filter.query)
                    .hint_text(t("companion.weapon_search"))
                    .desired_width(220.0),
            );
            egui::ComboBox::from_id_salt("weapon_sort")
                .selected_text(tf("companion.sort_by", t(self.filter.sort.i18n_key())))
                .show_ui(ui, |ui| {
                    for s in WeaponSort::ALL {
                        ui.selectable_value(&mut self.filter.sort, s, t(s.i18n_key()));
                    }
                });
            let arrow = if self.filter.descending { "⬇" } else { "⬆" };
            if ui
                .button(arrow)
                .on_hover_text(t("companion.sort_direction"))
                .clicked()
            {
                self.filter.descending = !self.filter.descending;
            }
            ui.toggle_value(
                &mut self.filter.favorites_only,
                format!("★ {}", t("companion.favorites_only")),
            );
        });
        ui.horizontal_wrapped(|ui| {
            if widgets::chip(ui, &p, t("common.all"), self.filter.category.is_none()).clicked() {
                self.filter.category = None;
            }
            for cat in WeaponCategory::ALL {
                let selected = self.filter.category == Some(cat);
                if widgets::chip(ui, &p, t(cat.i18n_key()), selected).clicked() {
                    self.filter.category = if selected { None } else { Some(cat) };
                }
            }
        });
        ui.add_space(6.0);

        let list = filter::filter_weapons(&catalog.weapons, &self.filter, &self.favorites);
        let mut toggle: Option<String> = None;
        let height = ui.available_height();

        ui.horizontal_top(|ui| {
            // Master list
            ui.allocate_ui_with_layout(
                Vec2::new(LIST_WIDTH, height),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.label(
                        RichText::new(tf("companion.results", list.len()))
                            .small()
                            .color(p.text_weak),
                    );
                    ScrollArea::vertical()
                        .id_salt("weapon_list")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if list.is_empty() {
                                widgets::empty_state(ui, &p, "🔍", t("common.no_results"));
                            }
                            for w in &list {
                                let selected = self.selected_weapon.as_deref() == Some(&w.id);
                                let fav = self.favorites.contains(&w.id);
                                let resp = weapon_row(ui, &p, w, selected, fav);
                                if resp.clicked() {
                                    self.selected_weapon = Some(w.id.clone());
                                }
                            }
                        });
                },
            );
            ui.separator();
            // Detail
            ui.vertical(|ui| {
                ScrollArea::vertical()
                    .id_salt("weapon_detail")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let selected = self
                            .selected_weapon
                            .as_deref()
                            .and_then(|id| catalog.weapon(id))
                            .or_else(|| list.first().copied());
                        match selected {
                            Some(w) => {
                                if let Some(id) = self.weapon_detail(ui, &p, catalog, w) {
                                    toggle = Some(id);
                                }
                            }
                            None => {
                                widgets::empty_state(ui, &p, "🔫", t("companion.select_weapon"));
                            }
                        }
                    });
            });
        });
        if let Some(id) = toggle {
            self.toggle_favorite(ctx, &id);
        }
    }

    /// Renders the weapon detail. Returns an id when its favourite state
    /// should be toggled.
    fn weapon_detail(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        catalog: &Catalog,
        w: &Weapon,
    ) -> Option<String> {
        let mut toggle = None;
        widgets::card(ui, p, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(w.category.glyph()).size(36.0));
                ui.vertical(|ui| {
                    ui.label(RichText::new(&w.name).size(22.0).strong().color(p.text));
                    widgets::badge(ui, t(w.category.i18n_key()), p.accent, p.accent_soft);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let fav = self.favorites.contains(&w.id);
                    let label = if fav {
                        format!("★ {}", t("companion.unfavorite"))
                    } else {
                        format!("☆ {}", t("companion.favorite"))
                    };
                    if ui.button(label).clicked() {
                        toggle = Some(w.id.clone());
                    }
                });
            });
            if !w.description.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(&w.description).color(p.text_weak));
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 28.0;
                widgets::stat_tile(
                    ui,
                    p,
                    t("weapon.stat.damage"),
                    &w.damage.to_string(),
                    Some(p.accent),
                );
                widgets::stat_tile(
                    ui,
                    p,
                    t("weapon.stat.fire_rate"),
                    &format!("{} rpm", w.fire_rate),
                    None,
                );
                widgets::stat_tile(
                    ui,
                    p,
                    t("weapon.stat.magazine"),
                    &w.magazine.to_string(),
                    None,
                );
                widgets::stat_tile(
                    ui,
                    p,
                    t("weapon.stat.dps"),
                    &format!("{:.0}", w.dps()),
                    None,
                );
            });
            ui.add_space(8.0);
            widgets::rating_bar(ui, p, t("weapon.stat.range"), w.range.into(), 100.0, false);
            widgets::rating_bar(
                ui,
                p,
                t("weapon.stat.accuracy"),
                w.accuracy.into(),
                100.0,
                false,
            );
            widgets::rating_bar(ui, p, t("weapon.stat.recoil"), w.recoil.into(), 100.0, true);
        });

        ui.add_space(6.0);
        ui.columns(2, |cols| {
            widgets::titled_card(&mut cols[0], p, "✔", t("common.advantages"), |ui| {
                widgets::bullet_list(ui, p, &w.pros, p.accent);
            });
            widgets::titled_card(&mut cols[1], p, "✖", t("common.disadvantages"), |ui| {
                widgets::bullet_list(ui, p, &w.cons, p.danger);
            });
        });

        // Comparison
        ui.add_space(6.0);
        widgets::titled_card(ui, p, "⚖", t("companion.compare"), |ui| {
            let current = self
                .compare_with
                .as_deref()
                .and_then(|id| catalog.weapon(id))
                .filter(|o| o.id != w.id);
            egui::ComboBox::from_id_salt("compare_with")
                .selected_text(current.map_or(t("companion.compare_pick"), |o| o.name.as_str()))
                .show_ui(ui, |ui| {
                    for o in catalog.weapons.iter().filter(|o| o.id != w.id) {
                        ui.selectable_value(&mut self.compare_with, Some(o.id.clone()), &o.name);
                    }
                });
            if let Some(other) = current {
                comparison_table(ui, p, w, other);
            }
        });
        toggle
    }

    // -- Maps / wolves / characters / modes --------------------------------

    fn maps_tab(&mut self, ui: &mut Ui, p: &Palette, catalog: &Catalog) {
        let items: Vec<(&str, &str)> = catalog
            .maps
            .iter()
            .map(|m| (m.id.as_str(), m.name.as_str()))
            .collect();
        master_detail(
            ui,
            p,
            "maps",
            220.0,
            &items,
            &mut self.selected_map,
            |ui, id| {
                let Some(m) = catalog.map(id) else { return };
                widgets::card(ui, p, |ui| {
                    ui.label(RichText::new(&m.name).size(22.0).strong().color(p.text));
                    ui.label(RichText::new(&m.description).color(p.text_weak));
                });
                ui.add_space(6.0);
                ui.columns(2, |cols| {
                    list_card(
                        &mut cols[0],
                        p,
                        "🚩",
                        t("map.spawn_points"),
                        &m.spawn_points,
                    );
                    list_card(
                        &mut cols[1],
                        p,
                        "🎯",
                        t("map.sniper_zones"),
                        &m.sniper_zones,
                    );
                });
                ui.columns(2, |cols| {
                    list_card(
                        &mut cols[0],
                        p,
                        "⚔",
                        t("map.close_combat"),
                        &m.close_combat_zones,
                    );
                    let names: Vec<String> = m
                        .recommended_weapons
                        .iter()
                        .filter_map(|id| catalog.weapon(id).map(|w| w.name.clone()))
                        .collect();
                    list_card(&mut cols[1], p, "🔫", t("map.recommended_weapons"), &names);
                });
                list_card(ui, p, "💡", t("map.tips"), &m.tips);
            },
        );
    }

    fn wolves_tab(&mut self, ui: &mut Ui, p: &Palette, catalog: &Catalog) {
        let items: Vec<(&str, &str)> = catalog
            .wolves
            .iter()
            .map(|w| (w.id.as_str(), w.name.as_str()))
            .collect();
        master_detail(
            ui,
            p,
            "wolves",
            220.0,
            &items,
            &mut self.selected_wolf,
            |ui, id| {
                let Some(w) = catalog.wolves.iter().find(|w| w.id == id) else {
                    return;
                };
                widgets::card(ui, p, |ui| {
                    ui.label(
                        RichText::new(format!("🐺 {}", w.name))
                            .size(22.0)
                            .strong()
                            .color(p.text),
                    );
                    if !w.playstyle.is_empty() {
                        ui.label(
                            RichText::new(format!("{}: {}", t("wolf.playstyle"), w.playstyle))
                                .color(p.text_weak),
                        );
                    }
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 28.0;
                        let num =
                            |v: Option<u16>| v.map_or_else(|| "—".to_owned(), |v| v.to_string());
                        widgets::stat_tile(ui, p, t("wolf.hp"), &num(w.hp), Some(p.accent));
                        widgets::stat_tile(ui, p, t("wolf.reserve_hp"), &num(w.reserve_hp), None);
                        let sp = match w.sp_cost {
                            Some(0) => t("wolf.free").to_owned(),
                            other => num(other),
                        };
                        widgets::stat_tile(ui, p, t("wolf.sp_cost"), &sp, None);
                    });
                });
                ui.add_space(6.0);
                if !w.ability.is_empty() {
                    widgets::titled_card(ui, p, "✨", t("wolf.ability"), |ui| {
                        ui.label(RichText::new(&w.ability).color(p.text));
                    });
                    ui.add_space(4.0);
                }
                list_card(ui, p, "⭐", t("wolf.traits"), &w.traits);
                ui.columns(2, |cols| {
                    list_card(&mut cols[0], p, "✔", t("common.advantages"), &w.advantages);
                    list_card(
                        &mut cols[1],
                        p,
                        "✖",
                        t("common.disadvantages"),
                        &w.disadvantages,
                    );
                });
                sources_card(ui, p, &w.sources);
            },
        );
    }

    fn characters_tab(&mut self, ui: &mut Ui, p: &Palette, catalog: &Catalog) {
        let items: Vec<(&str, &str)> = catalog
            .characters
            .iter()
            .map(|c| (c.id.as_str(), c.name.as_str()))
            .collect();
        master_detail(
            ui,
            p,
            "characters",
            220.0,
            &items,
            &mut self.selected_character,
            |ui, id| {
                let Some(c) = catalog.characters.iter().find(|c| c.id == id) else {
                    return;
                };
                widgets::card(ui, p, |ui| {
                    ui.label(
                        RichText::new(format!("👤 {}", c.name))
                            .size(22.0)
                            .strong()
                            .color(p.text),
                    );
                });
                ui.add_space(6.0);
                list_card(ui, p, "⭐", t("character.abilities"), &c.abilities);
                list_card(ui, p, "✔", t("common.advantages"), &c.advantages);
            },
        );
    }

    fn modes_tab(&mut self, ui: &mut Ui, p: &Palette, catalog: &Catalog) {
        let items: Vec<(&str, &str)> = catalog
            .modes
            .iter()
            .map(|m| (m.id.as_str(), m.name.as_str()))
            .collect();
        master_detail(
            ui,
            p,
            "modes",
            220.0,
            &items,
            &mut self.selected_mode,
            |ui, id| {
                let Some(m) = catalog.modes.iter().find(|m| m.id == id) else {
                    return;
                };
                widgets::card(ui, p, |ui| {
                    ui.label(RichText::new(&m.name).size(22.0).strong().color(p.text));
                    ui.label(
                        RichText::new(format!(
                            "🏆 {}: {}",
                            t("mode.win_condition"),
                            m.win_condition
                        ))
                        .color(p.text_weak),
                    );
                });
                ui.add_space(6.0);
                list_card(ui, p, "📜", t("mode.rules"), &m.rules);
                list_card(ui, p, "💡", t("mode.tactics"), &m.tactics);
                let names: Vec<String> = m
                    .recommended_equipment
                    .iter()
                    .filter_map(|id| catalog.weapon(id).map(|w| w.name.clone()))
                    .collect();
                if !names.is_empty() {
                    list_card(ui, p, "🎒", t("mode.equipment"), &names);
                }
                sources_card(ui, p, &m.sources);
            },
        );
    }

    // -- Guides --------------------------------------------------------------

    fn guides_tab(&mut self, ui: &mut Ui, p: &Palette, catalog: &Catalog) {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.guide_query)
                    .hint_text(t("guides.search"))
                    .desired_width(220.0),
            );
            if widgets::chip(ui, p, t("common.all"), self.guide_category.is_none()).clicked() {
                self.guide_category = None;
            }
            for cat in GuideCategory::ALL {
                if !catalog.guides.iter().any(|g| g.category == cat) {
                    continue;
                }
                let selected = self.guide_category == Some(cat);
                let label = format!("{} {}", cat.icon(), t(cat.i18n_key()));
                if widgets::chip(ui, p, &label, selected).clicked() {
                    self.guide_category = if selected { None } else { Some(cat) };
                }
            }
        });
        ui.add_space(6.0);
        let visible =
            filter::filter_guides(&catalog.guides, self.guide_category, &self.guide_query);
        if visible.is_empty() {
            widgets::empty_state(ui, p, "📚", t("common.no_results"));
            return;
        }
        let items: Vec<(&str, &str)> = visible
            .iter()
            .map(|g| (g.id.as_str(), g.title.as_str()))
            .collect();
        master_detail(
            ui,
            p,
            "guides",
            300.0,
            &items,
            &mut self.selected_guide,
            |ui, id| {
                let Some(g) = catalog.guide(id) else { return };
                widgets::card(ui, p, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(g.category.icon()).size(26.0));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&g.title).size(20.0).strong().color(p.text));
                            ui.horizontal_wrapped(|ui| {
                                widgets::badge(
                                    ui,
                                    t(g.category.i18n_key()),
                                    p.accent,
                                    p.accent_soft,
                                );
                                ui.label(
                                    RichText::new(tf(
                                        "guides.updated",
                                        g.updated.format("%d.%m.%Y"),
                                    ))
                                    .small()
                                    .color(p.text_weak),
                                );
                            });
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new(&g.summary).color(p.text_weak));
                });
                ui.add_space(6.0);
                for section in &g.sections {
                    list_card(ui, p, "›", &section.heading, &section.points);
                }
                sources_card(ui, p, &g.sources);
            },
        );
    }
}

/// Lists where a piece of information comes from, with clickable links.
fn sources_card(ui: &mut Ui, p: &Palette, sources: &[SourceLink]) {
    if sources.is_empty() {
        return;
    }
    widgets::titled_card(ui, p, "🔗", t("guides.sources"), |ui| {
        for s in sources {
            ui.horizontal_wrapped(|ui| {
                let resp = ui
                    .add(
                        egui::Label::new(RichText::new(&s.title).color(p.accent))
                            .sense(egui::Sense::click()),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(&s.url);
                if resp.clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&s.url));
                }
                if !s.date.is_empty() {
                    ui.label(RichText::new(&s.date).small().color(p.text_weak));
                }
            });
        }
        ui.add_space(2.0);
        ui.label(
            RichText::new(t("guides.sources_note"))
                .small()
                .color(p.text_weak),
        );
    });
    ui.add_space(4.0);
}

fn weapon_row(
    ui: &mut Ui,
    p: &Palette,
    w: &Weapon,
    selected: bool,
    favorite: bool,
) -> egui::Response {
    let size = Vec2::new(ui.available_width(), 46.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let hover = ui
        .ctx()
        .animate_bool_with_time(resp.id, resp.hovered() || selected, 0.12);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let bg = widgets::lerp_color(p.surface, p.surface_hover, hover);
        painter.rect_filled(rect.shrink2(Vec2::new(0.0, 2.0)), 8.0, bg);
        if selected {
            painter.rect_stroke(
                rect.shrink2(Vec2::new(0.0, 2.0)),
                8.0,
                egui::Stroke::new(1.0, p.accent),
                egui::StrokeKind::Inside,
            );
        }
        painter.text(
            rect.left_center() + Vec2::new(12.0, 0.0),
            egui::Align2::LEFT_CENTER,
            w.category.glyph(),
            egui::FontId::proportional(18.0),
            p.text,
        );
        painter.text(
            rect.left_center() + Vec2::new(42.0, -8.0),
            egui::Align2::LEFT_CENTER,
            &w.name,
            egui::FontId::proportional(14.5),
            p.text,
        );
        painter.text(
            rect.left_center() + Vec2::new(42.0, 9.0),
            egui::Align2::LEFT_CENTER,
            format!(
                "{} · {} {}",
                t(w.category.i18n_key()),
                w.damage,
                t("weapon.stat.damage_short")
            ),
            egui::FontId::proportional(11.5),
            p.text_weak,
        );
        if favorite {
            painter.text(
                rect.right_center() - Vec2::new(12.0, 0.0),
                egui::Align2::RIGHT_CENTER,
                "★",
                egui::FontId::proportional(16.0),
                p.accent,
            );
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn comparison_table(ui: &mut Ui, p: &Palette, a: &Weapon, b: &Weapon) {
    let rows = filter::compare(a, b);
    let (sa, sb) = filter::score(&rows);
    ui.add_space(6.0);
    egui::Grid::new("compare_grid")
        .num_columns(3)
        .spacing([16.0, 6.0])
        .striped(true)
        .show(ui, |ui| {
            ui.label("");
            ui.label(RichText::new(&a.name).strong().color(p.text));
            ui.label(RichText::new(&b.name).strong().color(p.text));
            ui.end_row();
            for r in &rows {
                ui.label(RichText::new(t(r.label_key)).color(p.text_weak));
                let wins = r.a_wins();
                let cell = |ui: &mut Ui, v: f32, win: bool| {
                    let color = if win { p.accent } else { p.text };
                    let text = if win {
                        format!("{v:.0} ▲")
                    } else {
                        format!("{v:.0}")
                    };
                    ui.label(RichText::new(text).color(color).monospace());
                };
                cell(ui, r.a, wins == Some(true));
                cell(ui, r.b, wins == Some(false));
                ui.end_row();
            }
        });
    ui.add_space(4.0);
    let verdict = match sa.cmp(&sb) {
        std::cmp::Ordering::Greater => tf("companion.compare_winner", &a.name),
        std::cmp::Ordering::Less => tf("companion.compare_winner", &b.name),
        std::cmp::Ordering::Equal => t("companion.compare_tie").to_owned(),
    };
    ui.label(
        RichText::new(format!("{verdict} ({sa}–{sb})"))
            .strong()
            .color(p.accent),
    );
    ui.label(
        RichText::new(t("companion.compare_note"))
            .small()
            .color(p.text_weak),
    );
}

/// Generic master (list) / detail layout for simple catalog sections.
fn master_detail(
    ui: &mut Ui,
    p: &Palette,
    id: &str,
    list_width: f32,
    items: &[(&str, &str)],
    selected: &mut Option<String>,
    detail: impl FnOnce(&mut Ui, &str),
) {
    if items.is_empty() {
        widgets::empty_state(ui, p, "📭", t("common.no_data"));
        return;
    }
    if selected
        .as_deref()
        .is_none_or(|s| !items.iter().any(|(i, _)| *i == s))
    {
        *selected = Some(items[0].0.to_owned());
    }
    let height = ui.available_height();
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(list_width, height),
            Layout::top_down(Align::Min),
            |ui| {
                ScrollArea::vertical()
                    .id_salt((id, "list"))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (item_id, name) in items {
                            let is_sel = selected.as_deref() == Some(*item_id);
                            if widgets::nav_item(ui, p, "›", name, is_sel, true).clicked() {
                                *selected = Some((*item_id).to_owned());
                            }
                        }
                    });
            },
        );
        ui.separator();
        ui.vertical(|ui| {
            ScrollArea::vertical()
                .id_salt((id, "detail"))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(sel) = selected.clone() {
                        detail(ui, &sel);
                    }
                });
        });
    });
}

fn list_card(ui: &mut Ui, p: &Palette, icon: &str, title: &str, items: &[String]) {
    widgets::titled_card(ui, p, icon, title, |ui| {
        ui.set_min_width(ui.available_width());
        if items.is_empty() {
            ui.label(RichText::new(t("common.no_data")).color(p.text_weak));
        } else {
            widgets::bullet_list(ui, p, items, p.accent);
        }
    });
    ui.add_space(4.0);
}

// -- News / events / patch notes -------------------------------------------

fn news_tab(ui: &mut Ui, ctx: &mut AppContext) {
    let p = ctx.palette;
    ctx.news
        .ensure_started(&ctx.spawner, &ctx.db, &ctx.http, &ctx.config.news);
    ui.horizontal(|ui| {
        let busy = ctx.news.is_loading();
        if ui
            .add_enabled(!busy, egui::Button::new(format!("⟳ {}", t("news.refresh"))))
            .clicked()
        {
            ctx.news
                .refresh(&ctx.spawner, &ctx.db, &ctx.http, &ctx.config.news, true);
        }
        if busy {
            ui.spinner();
        }
        ui.label(
            RichText::new(tf("news.sources", ctx.config.news.feeds.len()))
                .small()
                .color(p.text_weak),
        );
    });
    if let Some(err) = &ctx.news.last_error {
        ui.label(RichText::new(t("news.partial_error")).color(p.danger))
            .on_hover_text(err);
    }
    ui.add_space(6.0);
    ScrollArea::vertical()
        .id_salt("news_list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if ctx.news.items.is_empty() {
                let text = if ctx.config.news.feeds.is_empty() {
                    t("news.no_feeds")
                } else {
                    t("news.empty")
                };
                widgets::empty_state(ui, &p, "📰", text);
            }
            for item in &ctx.news.items {
                news_card(ui, &p, item, true);
                ui.add_space(4.0);
            }
        });
}

/// A single news item; clicking the title opens the browser.
pub fn news_card(ui: &mut Ui, p: &Palette, item: &NewsItem, show_summary: bool) {
    widgets::card(ui, p, |ui| {
        ui.set_min_width(ui.available_width());
        let resp = ui.add(
            egui::Label::new(RichText::new(&item.title).strong().color(p.text))
                .sense(egui::Sense::click()),
        );
        if resp
            .clone()
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(&item.link));
        }
        resp.on_hover_text(&item.link);
        ui.horizontal(|ui| {
            ui.label(RichText::new(&item.source).small().color(p.accent));
            if let Some(ts) = item.published_at {
                ui.label(
                    RichText::new(format::local_datetime(ts))
                        .small()
                        .color(p.text_weak),
                );
            }
        });
        if show_summary && !item.summary.is_empty() {
            ui.label(RichText::new(&item.summary).color(p.text_weak));
        }
    });
}

fn events_tab(ui: &mut Ui, p: &Palette, catalog: &Catalog) {
    let today = chrono::Local::now().date_naive();
    let events = catalog.current_and_upcoming_events(today);
    ScrollArea::vertical()
        .id_salt("events")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if events.is_empty() {
                widgets::empty_state(ui, p, "📅", t("events.none"));
            }
            for e in events {
                widgets::card(ui, p, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&e.title).strong().color(p.text));
                        if e.is_active(today) {
                            widgets::badge(ui, t("events.active"), egui::Color32::WHITE, p.accent);
                        } else {
                            let days = (e.starts_on - today).num_days();
                            widgets::badge(
                                ui,
                                &tf("events.in_days", days),
                                p.text,
                                p.surface_hover,
                            );
                        }
                    });
                    ui.label(
                        RichText::new(format!(
                            "{} – {}",
                            e.starts_on.format("%d.%m.%Y"),
                            e.ends_on.format("%d.%m.%Y")
                        ))
                        .small()
                        .color(p.text_weak),
                    );
                    if !e.description.is_empty() {
                        ui.label(RichText::new(&e.description).color(p.text_weak));
                    }
                });
                ui.add_space(4.0);
            }
        });
}

fn patch_notes_tab(ui: &mut Ui, p: &Palette, catalog: &Catalog) {
    let mut notes: Vec<_> = catalog.patch_notes.iter().collect();
    notes.sort_by_key(|n| std::cmp::Reverse(n.date));
    ScrollArea::vertical()
        .id_salt("patch_notes")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if notes.is_empty() {
                widgets::empty_state(ui, p, "📝", t("common.no_data"));
            }
            for n in notes {
                widgets::titled_card(
                    ui,
                    p,
                    "📝",
                    &format!("{} — {}", n.version, n.date.format("%d.%m.%Y")),
                    |ui| {
                        ui.set_min_width(ui.available_width());
                        widgets::bullet_list(ui, p, &n.highlights, p.accent);
                    },
                );
                ui.add_space(4.0);
            }
        });
}
