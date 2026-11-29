//! Forms as ledger lines (Create Snippet, Create Quicklink) and the live-markdown note editor.

use crate::ui::components::*;
use crate::ui::theme::*;
use crate::{store, App, View};
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, pos2, vec2, Align2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, TextEdit, UiBuilder};

const SNIPPET_PLACEHOLDERS: [&str; 7] = ["{clipboard}", "{cursor}", "{date}", "{time}", "{uuid}", "{argument name=\"\"}", "{snippet name=\"\"}"];
const LINK_PLACEHOLDERS: [&str; 4] = ["{query}", "{argument name=\"\"}", "{clipboard}", "{date}"];
const BODY_ROWS: usize = 8;

/// Hairline chips listing the placeholders a field accepts.
fn insert_row(ui: &mut egui::Ui, items: &[&str]) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
    let p = ui.painter();
    let cy = r.center().y;
    p.text(pos2(r.left(), cy), Align2::LEFT_CENTER, "insert", mono(SIZE_MONO_SMALL), TEXT3);
    let mut x = r.left() + 90.0;
    for t in items {
        let g = p.layout_no_wrap((*t).to_owned(), mono(11.5), TEXT2);
        let cw = g.size().x + 12.0;
        if x + cw > r.right() {
            break;
        }
        let chip = Rect::from_min_size(pos2(x, cy - 10.0), vec2(cw, 20.0));
        p.rect_stroke(chip, CornerRadius::same(4), Stroke::new(1.0, EDGE), StrokeKind::Inside);
        p.galley(pos2(chip.left() + 6.0, cy - g.size().y / 2.0), g, TEXT2);
        x += cw + 6.0;
    }
}

/// Live markdown for the note editor: marks stay visible but quiet; headings grow; done tasks dim.
fn markdown_job(text: &str, wrap: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    let fmt = |size: f32, w: Weight, color| TextFormat { font_id: font(size, w), color, ..Default::default() };
    for line in text.split_inclusive('\n') {
        let t = line.trim_end_matches('\n');
        let nl = if line.ends_with('\n') { "\n" } else { "" };
        if let Some(h) = t.strip_prefix("# ") {
            job.append("# ", 0.0, fmt(22.0, Weight::Regular, DECOR));
            job.append(h, 0.0, fmt(22.0, Weight::Semibold, TEXT));
        } else if let Some(h) = t.strip_prefix("## ") {
            job.append("## ", 0.0, fmt(16.0, Weight::Regular, DECOR));
            job.append(h, 0.0, fmt(16.0, Weight::Semibold, TEXT2));
        } else if let Some(h) = t.strip_prefix("- [x] ").or_else(|| t.strip_prefix("- [X] ")) {
            job.append(&t[..6], 0.0, fmt(14.0, Weight::Regular, ACCENT));
            let mut f = fmt(14.0, Weight::Regular, TEXT3);
            f.strikethrough = Stroke::new(1.0, TEXT3);
            job.append(h, 0.0, f);
        } else if let Some(h) = t.strip_prefix("- [ ] ") {
            job.append("- [ ] ", 0.0, fmt(14.0, Weight::Regular, DECOR));
            job.append(h, 0.0, fmt(14.0, Weight::Regular, TEXT));
        } else if let Some(h) = t.strip_prefix("- ") {
            job.append("- ", 0.0, fmt(14.0, Weight::Regular, DECOR));
            job.append(h, 0.0, fmt(14.0, Weight::Regular, TEXT));
        } else {
            job.append(t, 0.0, fmt(14.0, Weight::Regular, TEXT));
        }
        if !nl.is_empty() {
            job.append(nl, 0.0, fmt(14.0, Weight::Regular, TEXT));
        }
    }
    job
}

fn state(e: &Option<String>) -> FieldState<'_> {
    match e {
        Some(m) => FieldState::Error(m.as_str()),
        None => FieldState::Normal,
    }
}

impl App {
    pub(crate) fn form_height(&self) -> f32 {
        match self.view {
            View::CreateSnippet => 8.0 + 44.0 * 2.0 + (BODY_ROWS as f32 * 19.0 + 28.0) + 44.0 + 12.0,
            _ => 8.0 + 44.0 * 2.0 + 44.0 + 12.0,
        }
    }

    pub(crate) fn draw_form(&mut self, ui: &mut egui::Ui, body: Rect) {
        let is_snippet = self.view == View::CreateSnippet;
        let focus = std::mem::take(&mut self.focus_search);
        ui.scope_builder(UiBuilder::new().max_rect(body.shrink2(vec2(S4, 0.0))), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(4.0);
            let err_for = |field: usize, f: &crate::Form| (f.error_field == field && !f.error.is_empty()).then(|| f.error.clone());
            let e0 = err_for(0, &self.form);
            let e1 = err_for(1, &self.form);
            let e2 = err_for(2, &self.form);
            let name = form_line(ui, "name", &mut self.form.name, false, state(&e0));
            if focus {
                name.request_focus();
            }
            if is_snippet {
                form_line(ui, "keyword", &mut self.form.keyword, true, state(&e2));
                // body: a label column and the placeholder-aware editor
                let w = ui.available_width();
                let h = BODY_ROWS as f32 * 19.0 + 28.0;
                let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
                let p = ui.painter().clone();
                p.text(pos2(r.left(), r.top() + 22.0), Align2::LEFT_CENTER, "body", mono(SIZE_MONO_SMALL), TEXT3);
                let ed = Rect::from_min_max(pos2(r.left() + 90.0, r.top() + 12.0), pos2(r.right(), r.bottom() - 8.0));
                let resp = ui
                    .scope_builder(UiBuilder::new().max_rect(ed), |ui| placeholder_editor(ui, &mut self.form.text, BODY_ROWS))
                    .inner;
                let gap = r.bottom() - ui.cursor().top();
                if gap > 0.0 {
                    ui.add_space(gap);
                }
                let rule = if e1.is_some() { ERROR } else if resp.has_focus() { ACCENT } else { LINE };
                p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, rule));
                if let Some(m) = &e1 {
                    p.text(pos2(r.right(), r.top() + 22.0), Align2::RIGHT_CENTER, m, font(12.0, Weight::Regular), ERROR);
                }
                insert_row(ui, &SNIPPET_PLACEHOLDERS);
            } else {
                form_line(ui, "link", &mut self.form.text, true, state(&e1));
                insert_row(ui, &LINK_PLACEHOLDERS);
            }
        });
    }

    pub(crate) fn draw_note_editor(&mut self, ui: &mut egui::Ui, body: Rect, id: &str) {
        let Some(pos) = self.data.notes.iter().position(|n| n.id == id) else {
            self.back();
            return;
        };
        let r = body.shrink2(vec2(24.0, 14.0));
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let mut layouter = |ui: &egui::Ui, s: &str, wrap: f32| ui.fonts(|f| f.layout_job(markdown_job(s, wrap)));
                let resp = ui.add(
                    TextEdit::multiline(&mut self.data.notes[pos].body)
                        .id(Id::new("note_body"))
                        .frame(false)
                        .hint_text(egui::RichText::new("Start writing…").color(TEXT3).font(font(14.0, Weight::Regular)))
                        .desired_width(f32::INFINITY)
                        .desired_rows(16)
                        .layouter(&mut layouter),
                );
                if self.focus_search {
                    resp.request_focus();
                    self.focus_search = false;
                }
                if resp.changed() {
                    self.data.notes[pos].modified = store::now();
                    self.dirty = true;
                }
            });
        });
    }
}
