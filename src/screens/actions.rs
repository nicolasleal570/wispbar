//! ⌘K: the line becomes a filter over the selected item's actions. The item stays pinned on top.

use crate::ui::components::*;
use crate::ui::theme::*;
use crate::{ActionId, App, Item};
use eframe::egui::{self, vec2, CornerRadius, Rect, Sense, Stroke, StrokeKind, UiBuilder};

fn action_glyph(label: &str, id: ActionId) -> &'static str {
    if matches!(id, ActionId::Delete | ActionId::ClearAll) {
        return "trash";
    }
    if id == ActionId::Edit {
        return "rename";
    }
    let l = label.to_lowercase();
    if l.starts_with("paste") {
        "clipboard"
    } else if l.contains("finder") {
        "finder"
    } else if l.starts_with("copy") {
        "copy"
    } else if l.starts_with("run") {
        "windows"
    } else {
        "open"
    }
}

/// "⇧⌘C" → ["⇧", "⌘", "C"].
fn key_list(k: &str) -> Vec<String> {
    k.chars().map(|c| c.to_string()).collect()
}

impl App {
    pub(crate) fn filtered_actions(&self, it: &Item) -> Vec<(&'static str, &'static str, ActionId)> {
        let q = self.action_query.trim().to_lowercase();
        self.actions_for(it).into_iter().filter(|a| q.is_empty() || a.0.to_lowercase().contains(&q)).collect()
    }

    pub(crate) fn actions_height(&self, it: &Item) -> f32 {
        8.0 + ROW_H + 4.0 + SECTION_H + self.filtered_actions(it).len().max(1) as f32 * ROW_H + 10.0
    }

    pub(crate) fn draw_actions(&mut self, ui: &mut egui::Ui, body: Rect, it: &Item) {
        let acts = self.filtered_actions(it);
        let mut run = None;
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = ui.available_width();
            ui.add_space(8.0);
            // the item being acted on, outlined
            let (r, _) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::hover());
            let ctx_rect = r.shrink2(vec2(ROW_INSET, 0.0));
            ui.painter().rect_stroke(ctx_rect, CornerRadius::same(ROW_RADIUS), Stroke::new(1.0, EDGE), StrokeKind::Inside);
            let (icon, subtitle, _, accessory, mono) = self.row_parts(it);
            paint_row(
                ui.painter(),
                r,
                &icon,
                &RowSpec { title: &it.title, subtitle: &subtitle, accessory: &accessory, mono, ..Default::default() },
                false,
                false,
            );
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(vec2(w, SECTION_H), Sense::hover());
            paint_section(ui.painter(), r, if acts.is_empty() { "No matching actions" } else { "Actions" });
            for (i, (label, key, id)) in acts.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
                let keys = key_list(key);
                let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
                let selected = i == self.action_sel;
                let destructive = matches!(id, ActionId::Delete | ActionId::ClearAll);
                paint_row(
                    ui.painter(),
                    r,
                    &RowIcon::Bare(action_glyph(label, *id)),
                    &RowSpec {
                        title: label,
                        hotkey: if selected && *key == "↵" { &[] } else { &refs },
                        destructive,
                        ..Default::default()
                    },
                    selected,
                    resp.hovered(),
                );
                if resp.hovered() && ui.input(|i| i.pointer.delta() != vec2(0.0, 0.0)) {
                    self.action_sel = i;
                }
                if resp.clicked() {
                    run = Some(*id);
                }
            }
        });
        if let Some(id) = run {
            self.actions_open = false;
            self.action_query.clear();
            let it = it.clone();
            self.run(&it, id);
        }
    }

}
