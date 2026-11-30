//! The global search box in the top bar (Ctrl+K).

use egui::{Key, RichText, Ui};

use super::index::{self, SearchHit};
use crate::app::AppContext;
use crate::app::task::{Pending, take_result};
use crate::i18n::t;
use crate::models::Guide;

#[derive(Default)]
pub struct GlobalSearch {
    query: String,
    selected: usize,
    guides: Vec<Guide>,
    guides_rev: Option<u64>,
    task: Option<Pending<anyhow::Result<Vec<Guide>>>>,
    /// Cached results for `cached_query`.
    hits: Vec<SearchHit>,
    cached_query: String,
}

impl GlobalSearch {
    fn sync(&mut self, ctx: &mut AppContext) {
        if self.guides_rev != Some(ctx.revisions.guides) && self.task.is_none() {
            self.guides_rev = Some(ctx.revisions.guides);
            let repo = ctx.db.guides();
            self.task = Some(ctx.spawner.spawn(async move { Ok(repo.list_all().await?) }));
            self.cached_query.clear();
        }
        if let Some(Ok(g)) = take_result(&mut self.task) {
            self.guides = g;
            self.cached_query.clear();
        }
    }

    /// Renders the search field and its result popup.
    pub fn ui(&mut self, ui: &mut Ui, ctx: &mut AppContext) {
        self.sync(ctx);
        let p = ctx.palette;
        let edit_id = ui.make_persistent_id("global_search");
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::K)) {
            ui.memory_mut(|m| m.request_focus(edit_id));
        }
        let response = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .id(edit_id)
                .hint_text(format!("🔍 {}", t("search.hint")))
                .desired_width(320.0),
        );
        if self.query != self.cached_query {
            self.hits = index::search(&ctx.catalog, &self.guides, &self.query, 12);
            self.cached_query.clone_from(&self.query);
            self.selected = 0;
        }
        let focused = response.has_focus();
        if !focused || self.query.trim().chars().count() < 2 {
            return;
        }

        // Keyboard navigation.
        let (down, up, enter, esc) = ui.input(|i| {
            (
                i.key_pressed(Key::ArrowDown),
                i.key_pressed(Key::ArrowUp),
                i.key_pressed(Key::Enter),
                i.key_pressed(Key::Escape),
            )
        });
        if esc {
            self.query.clear();
            response.surrender_focus();
            return;
        }
        if !self.hits.is_empty() {
            if down {
                self.selected = (self.selected + 1) % self.hits.len();
            }
            if up {
                self.selected = self.selected.checked_sub(1).unwrap_or(self.hits.len() - 1);
            }
        }
        let mut chosen = enter
            .then_some(self.selected)
            .filter(|_| !self.hits.is_empty());

        egui::Area::new(edit_id.with("popup"))
            .fixed_pos(response.rect.left_bottom() + egui::vec2(0.0, 4.0))
            .order(egui::Order::Foreground)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style())
                    .fill(p.surface)
                    .show(ui, |ui| {
                        ui.set_width(380.0);
                        if self.hits.is_empty() {
                            ui.label(RichText::new(t("common.no_results")).color(p.text_weak));
                        }
                        for (i, hit) in self.hits.iter().enumerate() {
                            let selected = i == self.selected;
                            let resp = ui.add(
                                egui::Button::selectable(
                                    selected,
                                    RichText::new(format!("{}  {}", hit.kind.icon(), hit.title))
                                        .color(p.text),
                                )
                                .right_text(
                                    RichText::new(t(hit.kind.i18n_key()))
                                        .small()
                                        .color(p.text_weak),
                                )
                                .min_size(egui::vec2(ui.available_width(), 26.0)),
                            );
                            // Use press so the click lands before the text field
                            // loses focus and the popup closes.
                            if resp.is_pointer_button_down_on() || resp.clicked() {
                                chosen = Some(i);
                            }
                        }
                    });
            });

        if let Some(i) = chosen
            && let Some(hit) = self.hits.get(i).cloned()
        {
            ctx.navigate(hit.route, hit.focus);
            self.query.clear();
            response.surrender_focus();
        }
    }
}
