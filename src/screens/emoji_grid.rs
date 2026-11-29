//! Emoji grid: twelve per row, categories as section labels, a lime ring on the selection.
//! Colour emoji arrive in phase 5 (Core Text rasterising); until then egui draws the font's glyphs.

use super::EMOJI_COLS;
use crate::ui::components::*;
use crate::ui::theme::*;
use crate::App;
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, UiBuilder};

const CELL_H: f32 = 48.0;

impl App {
    pub(crate) fn draw_emoji(&mut self, ui: &mut egui::Ui, body: Rect, list: &[(&'static str, &'static str, &'static str)]) {
        if list.is_empty() {
            ui.painter().text(body.center(), Align2::CENTER_CENTER, format!("No emoji match “{}”", self.query.trim()), font(15.0, Weight::Regular), TEXT);
            return;
        }
        let mut clicked = None;
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let w = ui.available_width();
                let grid_w = w - 24.0;
                let cell_w = grid_w / EMOJI_COLS as f32;
                let mut i = 0;
                let mut start = 0;
                while start < list.len() {
                    let cat = list[start].2;
                    let end = list[start..].iter().position(|e| e.2 != cat).map(|p| start + p).unwrap_or(list.len());
                    let (r, _) = ui.allocate_exact_size(vec2(w, SECTION_H), Sense::hover());
                    paint_section(ui.painter(), r, if cat == "Frequently Used" { "Frequently used" } else { cat });
                    for row in list[start..end].chunks(EMOJI_COLS) {
                        let (rr, _) = ui.allocate_exact_size(vec2(w, CELL_H + 2.0), Sense::hover());
                        for (j, (e, _, _)) in row.iter().enumerate() {
                            let cell = Rect::from_min_size(pos2(rr.left() + 12.0 + j as f32 * cell_w, rr.top() + 1.0), vec2(cell_w, CELL_H)).shrink2(vec2(1.0, 0.0));
                            let resp = ui.interact(cell, ui.id().with(("emoji", i)), Sense::click());
                            crate::ui::a11y::option(&resp, row[j].1, i == self.sel);
                            if i == self.sel {
                                self.a11y_active = Some(resp.id);
                            }
                            let p = ui.painter();
                            if i == self.sel {
                                p.rect_filled(cell, CornerRadius::same(ROW_RADIUS), SELECT);
                                p.rect_stroke(cell, CornerRadius::same(ROW_RADIUS), Stroke::new(1.5, ACCENT), StrokeKind::Inside);
                                if self.sel_moved {
                                    resp.scroll_to_me(None);
                                }
                            } else if resp.hovered() {
                                p.rect_filled(cell, CornerRadius::same(ROW_RADIUS), RAISED);
                            }
                            match self.emoji_texture(e) {
                                Some(t) => {
                                    let r = Rect::from_center_size(cell.center(), vec2(32.0, 32.0));
                                    p.image(t, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), egui::Color32::WHITE);
                                }
                                None => {
                                    p.text(cell.center(), Align2::CENTER_CENTER, *e, FontId::proportional(28.0), TEXT);
                                }
                            }
                            if resp.clicked() {
                                clicked = Some((i, resp.double_clicked()));
                            }
                            i += 1;
                        }
                    }
                    start = end;
                }
                ui.add_space(8.0);
            });
        });
        self.sel_moved = false;
        if let Some((i, run)) = clicked {
            self.sel = i;
            if run {
                if let Some((e, _, _)) = list.get(i) {
                    let it = crate::Item {
                        id: format!("emoji.{e}"),
                        title: String::new(),
                        subtitle: String::new(),
                        accessory: String::new(),
                        icon: crate::Icon::Row(RowIcon::Module(Module::Emoji)),
                        act: crate::Act::Emoji(e.to_string()),
                    };
                    self.run(&it, crate::ActionId::Primary);
                }
            }
        }
    }
}
