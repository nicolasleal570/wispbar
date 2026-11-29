//! First-run setup: a window whose left rail is the "setup ledger", filling in as you go.

use super::hotkeys::{spec_keys, spec_label};
use super::settings::{claim_to, srow_icon_note};
use crate::ui::components::*;
use crate::ui::theme::*;
use crate::{platform, system, App, Panel};
use eframe::egui::{self, pos2, vec2, Align, Align2, CornerRadius, Layout, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder};

pub const ONBOARDING_SIZE: [f32; 2] = [960.0, 620.0];
pub const LAST_STEP: usize = 5;
/// The step that can't be left forward until both permissions are granted.
pub const PERMISSIONS_STEP: usize = 4;
const RAIL_W: f32 = 280.0;
const BOTTOM_H: f32 = 64.0;

fn mark(p: &egui::Painter, rect: Rect) {
    let s = rect.width();
    p.rect_filled(rect, CornerRadius::same((s * 0.24) as u8), SELECT);
    p.rect_stroke(rect, CornerRadius::same((s * 0.24) as u8), Stroke::new(1.0, EDGE), StrokeKind::Inside);
    let c = rect.center();
    let bar = Rect::from_center_size(pos2(c.x - s * 0.14, c.y), vec2((s * 0.06).max(3.0), s * 0.42));
    p.rect_filled(bar, CornerRadius::same(2), ACCENT);
    for i in 0..3 {
        p.circle_filled(pos2(c.x + s * (0.0 + 0.11 * i as f32), c.y), (s * 0.03).max(1.2), DECOR);
    }
}

/// A key drawn like a Mac keyboard key: symbol top-left, word bottom-left; lime when pressed.
fn big_key(p: &egui::Painter, rect: Rect, symbol: Option<&'static str>, word: &str, lit: bool) {
    let (fill, ink) = if lit { (ACCENT_FAINT, ACCENT) } else { (SELECT, KEY_GLYPH) };
    p.rect_filled(rect, CornerRadius::same(11), fill);
    p.rect_stroke(rect, CornerRadius::same(11), Stroke::new(if lit { 1.5 } else { 1.0 }, if lit { ACCENT } else { EDGE }), StrokeKind::Inside);
    if let Some(g) = symbol {
        crate::ui::glyph::paint(p, Rect::from_min_size(rect.min + vec2(14.0, 12.0), vec2(18.0, 18.0)), g, ink, 2.2);
    }
    p.text(pos2(rect.left() + 14.0, rect.bottom() - 14.0), Align2::LEFT_CENTER, word, font(13.0, Weight::Regular), ink);
}

impl App {
    fn rail(&self, ui: &mut Ui, rect: Rect, step: usize) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, SUNK);
        p.line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0, LINE));
        mark(p, Rect::from_min_size(rect.min + vec2(22.0, 28.0), vec2(26.0, 26.0)));
        p.text(rect.min + vec2(58.0, 34.0), Align2::LEFT_CENTER, "Set up Wispbar", font(13.0, Weight::Semibold), TEXT);
        p.text(rect.min + vec2(58.0, 50.0), Align2::LEFT_CENTER, "setup ledger", mono(11.0), TEXT3);
        let enabled = 7 - self.data.disabled.len();
        let toggle = self.data.hotkeys.get("toggle").map(|s| spec_label(s)).unwrap_or_else(|| "⌥Space".into());
        let perms = [platform::accessibility_allowed(), self.status.folders == Some(true)].iter().filter(|x| **x).count();
        let lines = [
            ("Hotkey", toggle),
            ("The line", format!("{} / 5 moves", self.practice.done.iter().filter(|x| **x).count())),
            ("Modules", format!("{enabled} of 7 on")),
            ("Permissions", format!("{perms} of 2")),
            ("Try it", if self.data.onboarded { "Done".into() } else { "—".into() }),
        ];
        for (i, (label, value)) in lines.iter().enumerate() {
            let n = i + 1;
            let r = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 80.0 + i as f32 * 46.0), vec2(rect.width() - 20.0, 44.0));
            let now = n == step;
            let done = n < step;
            if now {
                p.rect_filled(r, CornerRadius::same(8), SELECT);
            }
            let cy = r.center().y;
            p.text(pos2(r.left() + 12.0, cy), Align2::LEFT_CENTER, format!("{n:02}"), mono(11.5), if done || now { ACCENT } else { DECOR });
            let g = p.layout_no_wrap((*label).to_owned(), font(13.5, Weight::Regular), if now { TEXT } else if done { TEXT2 } else { TEXT3 });
            let lw = g.size().x;
            p.galley(pos2(r.left() + 40.0, cy - g.size().y / 2.0), g, TEXT);
            let right = r.right() - 12.0;
            let vx = if done {
                let vg = p.layout_no_wrap(value.clone(), mono(12.0), TEXT);
                let x = right - vg.size().x;
                p.galley(pos2(x, cy - vg.size().y / 2.0), vg, TEXT);
                x
            } else if now {
                p.rect_filled(Rect::from_center_size(pos2(right - 1.0, cy), vec2(2.0, 14.0)), CornerRadius::same(1), ACCENT);
                right - 2.0
            } else {
                p.text(pos2(right, cy), Align2::RIGHT_CENTER, "—", mono(12.0), DECOR);
                right - 10.0
            };
            leader(p, r.left() + 40.0 + lw + 8.0, vx - 8.0, cy + 1.0, if now { LEADER } else { EDGE });
        }
        let g = line(p, "Every line can be changed later in", font(12.0, Weight::Regular), TEXT3, rect.width() - 44.0);
        p.galley(pos2(rect.left() + 22.0, rect.bottom() - 48.0), g, TEXT3);
        let g = p.layout_no_wrap("Settings".to_owned(), font(12.0, Weight::Regular), TEXT3);
        let gw = g.size().x;
        let y = rect.bottom() - 26.0;
        p.galley(pos2(rect.left() + 22.0, y - g.size().y / 2.0), g, TEXT3);
        paint_combo(p, pos2(rect.left() + 22.0 + gw + 8.0, y), &["⌘", ","], KeyTone::Quiet);
    }

    fn eyebrow(ui: &mut Ui, n: usize, t: &str, title: &str, sub: &str) {
        ui.label(egui::RichText::new(format!("{n:02} — {}", t.to_uppercase())).font(mono(11.5)).color(ACCENT));
        ui.add_space(10.0);
        ui.label(egui::RichText::new(title).font(font(26.0, Weight::Semibold)).color(TEXT));
        ui.add_space(8.0);
        ui.label(egui::RichText::new(sub).font(font(14.0, Weight::Regular)).color(TEXT2));
    }

    /// `t`: how far this step has faded in; `shift`: how far it still has to slide (pt, signed).
    pub(crate) fn draw_onboarding(&mut self, ui: &mut Ui, rect: Rect, step: usize, t: f32, shift: f32) {
        let p = ui.painter().clone();
        let bottom = Rect::from_min_max(pos2(rect.left(), rect.bottom() - BOTTOM_H), rect.max);
        let (content, left) = if step == 0 {
            (Rect::from_min_max(rect.min, pos2(rect.right(), bottom.top())), None)
        } else {
            let rail = Rect::from_min_max(rect.min, pos2(rect.left() + RAIL_W, rect.bottom()));
            (Rect::from_min_max(pos2(rail.right(), rect.top()), pos2(rect.right(), bottom.top())), Some(rail))
        };
        if let Some(r) = left {
            self.rail(ui, r, step);
        }
        let inner = content.shrink2(vec2(44.0, 0.0));
        let inner = Rect::from_min_max(pos2(inner.left(), inner.top() + 40.0), inner.max).translate(vec2(shift, 0.0));
        ui.scope_builder(UiBuilder::new().max_rect(inner), |ui| {
            ui.multiply_opacity(t);
            ui.spacing_mut().item_spacing.y = 0.0;
            match step {
                0 => self.ob_welcome(ui),
                1 => self.ob_hotkey(ui),
                2 => self.ob_line(ui),
                3 => {
                    Self::eyebrow(ui, 3, "Modules", "Your toolkit", "Switch off what you won't use. Aliases and shortcuts open a module straight from the line.");
                    ui.add_space(20.0);
                    self.module_rows(ui, true);
                }
                4 => self.ob_permissions(ui),
                _ => self.ob_try(ui),
            }
        });
        // bottom bar
        let bar_left = left.map(|r| r.right()).unwrap_or(rect.left());
        let bar = Rect::from_min_max(pos2(bar_left, bottom.top()), bottom.max);
        p.line_segment([bar.left_top(), bar.right_top()], Stroke::new(1.0, LINE));
        let blocked = step == PERMISSIONS_STEP && !self.permissions_ok();
        let counter = if step == 0 { "Five short steps · about a minute".to_string() } else { format!("{step:02} / 05") };
        let cg = p.layout_no_wrap(counter, if step == 0 { font(12.5, Weight::Regular) } else { mono(12.0) }, TEXT3);
        let cw = cg.size().x;
        p.galley(pos2(bar.left() + 20.0, bar.center().y - cg.size().y / 2.0), cg, TEXT3);
        if blocked {
            p.text(pos2(bar.left() + 20.0 + cw + 14.0, bar.center().y), Align2::LEFT_CENTER, "Allow both permissions to continue", font(12.5, Weight::Regular), WARNING);
        }
        let mut go: Option<usize> = None;
        let mut finish = false;
        ui.scope_builder(UiBuilder::new().max_rect(bar.shrink2(vec2(16.0, 15.0))).layout(Layout::right_to_left(Align::Center)), |ui| {
            let label = match step {
                0 => "Begin setup",
                1 => "Use this shortcut",
                5 => "Open Wispbar",
                _ => "Continue",
            };
            let resp = primary_button_enabled(ui, label, &["↵"], !blocked);
            if blocked {
                resp.on_hover_text("Wispbar needs Accessibility and Files & Folders to work");
            } else if resp.clicked() {
                if step == LAST_STEP {
                    finish = true;
                } else {
                    go = Some(step + 1);
                }
            }
            if step == 2 {
                if ghost_button(ui, "Skip", &[]).clicked() {
                    go = Some(step + 1);
                }
            }
            if step > 0 {
                if ghost_button(ui, "Back", &["⌘", "["]).clicked() {
                    go = Some(step - 1);
                }
            }
        });
        if finish {
            self.finish_onboarding();
        } else if let Some(s) = go {
            if self.recording.take().is_some() {
                self.apply_hotkeys();
            }
            self.panel = Some(Panel::Onboarding(s));
        }
    }

    fn ob_welcome(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 440.0), Sense::hover());
        let p = ui.painter();
        let c = r.center().x;
        mark(p, Rect::from_center_size(pos2(c, r.top() + 50.0), vec2(72.0, 72.0)));
        p.text(pos2(c, r.top() + 112.0), Align2::CENTER_CENTER, "WISPBAR", mono(11.5), TEXT3);
        p.text(pos2(c, r.top() + 150.0), Align2::CENTER_CENTER, "Everything on your Mac,", font(36.0, Weight::Semibold), TEXT);
        p.text(pos2(c, r.top() + 194.0), Align2::CENTER_CENTER, "one line away.", font(36.0, Weight::Semibold), TEXT);
        p.text(pos2(c, r.top() + 240.0), Align2::CENTER_CENTER, "Open apps, find files, do the math, paste from your history and move windows —", font(15.0, Weight::Regular), TEXT2);
        p.text(pos2(c, r.top() + 262.0), Align2::CENTER_CENTER, "without leaving the keyboard.", font(15.0, Weight::Regular), TEXT2);
        let demo = Rect::from_min_size(pos2(c - 280.0, r.top() + 300.0), vec2(560.0, 52.0 + 64.0));
        p.rect_filled(demo, CornerRadius::same(11), SUNK);
        p.rect_stroke(demo, CornerRadius::same(11), Stroke::new(1.0, LINE), StrokeKind::Inside);
        let top = Rect::from_min_size(demo.min, vec2(demo.width(), 52.0));
        p.line_segment([top.left_bottom(), top.right_bottom()], Stroke::new(1.0, LINE));
        let g = p.layout_no_wrap("1440px to rem".into(), font(16.0, Weight::Regular), TEXT);
        let gw = g.size().x;
        p.galley(pos2(top.left() + 16.0, top.center().y - g.size().y / 2.0), g, TEXT);
        p.rect_filled(Rect::from_center_size(pos2(top.left() + 18.0 + gw, top.center().y), vec2(2.0, 19.0)), CornerRadius::same(1), ACCENT);
        // the answer row, like the calculator's ledger line without its captions
        let row = Rect::from_min_max(pos2(demo.left(), top.bottom()), demo.max).shrink(6.0);
        p.rect_filled(row, CornerRadius::same(8), SELECT);
        let cy = row.center().y;
        let gi = p.layout_no_wrap("1440 px".into(), mono(22.0), TEXT);
        let wi = gi.size().x;
        p.galley(pos2(row.left() + 16.0, cy - gi.size().y / 2.0), gi, TEXT);
        let key_x = row.right() - 16.0 - key_width(p, "↵");
        paint_key(p, pos2(key_x, cy), "↵", KeyTone::Accent);
        let ga = p.layout_no_wrap("90 rem".into(), mono(22.0), ACCENT);
        let ax = key_x - 12.0 - ga.size().x;
        p.galley(pos2(ax, cy - ga.size().y / 2.0), ga, ACCENT);
        leader(p, row.left() + 16.0 + wi + 12.0, ax - 12.0, cy + 2.0, LEADER);
    }

    fn ob_hotkey(&mut self, ui: &mut Ui) {
        Self::eyebrow(ui, 1, "Hotkey", "Choose the keys that open Wispbar", "Most people keep ⌘Space — it's the one your hands already know.");
        ui.add_space(30.0);
        let spec = self.data.hotkeys.get("toggle").cloned().unwrap_or_default();
        let keys = spec_keys(&spec);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0), Sense::hover());
        let p = ui.painter().clone();
        let mut x = r.left();
        for (i, k) in keys.iter().enumerate() {
            if i > 0 {
                p.text(pos2(x + 12.0, r.center().y), Align2::CENTER_CENTER, "+", font(18.0, Weight::Regular), TEXT3);
                x += 24.0;
            }
            let (sym, word, w): (Option<&'static str>, &str, f32) = match k.as_str() {
                "⌘" => (Some("key-cmd"), "command", 96.0),
                "⌥" => (Some("key-option"), "option", 96.0),
                "⌃" => (Some("key-control"), "control", 96.0),
                "⇧" => (Some("key-shift"), "shift", 110.0),
                "space" => (None, "space", 260.0),
                other => (None, other, 80.0),
            };
            big_key(&p, Rect::from_min_size(pos2(x, r.top()), vec2(w, 80.0)), sym, word, true);
            x += w;
        }
        ui.add_space(26.0);
        let spot = self.status.spotlight == Some(true) && spec == "cmd+space";
        let (b, _) = ui.allocate_exact_size(vec2(ui.available_width().min(640.0), 66.0), Sense::hover());
        let p = ui.painter().clone();
        let (edge, fill, title, sub) = if spot {
            (WARNING, WARNING.gamma_multiply(0.06), "Spotlight is still using ⌘Space", "Turn off its shortcut in Keyboard Shortcuts › Spotlight. This line turns green once it's free.")
        } else {
            (ACCENT_LINE, ACCENT_FAINT, "This shortcut is ready", "Press it from any app to open the line.")
        };
        p.rect_filled(b, CornerRadius::same(10), fill);
        p.rect_stroke(b, CornerRadius::same(10), Stroke::new(1.0, edge.gamma_multiply(0.6)), StrokeKind::Inside);
        p.text(b.left_top() + vec2(16.0, 22.0), Align2::LEFT_CENTER, title, font(13.5, Weight::Medium), if spot { WARNING } else { TEXT });
        let g = line(&p, sub, font(12.5, Weight::Regular), TEXT3, b.width() - 220.0);
        p.galley(b.left_top() + vec2(16.0, 36.0), g, TEXT3);
        if spot {
            let btn = Rect::from_min_size(pos2(b.right() - 190.0, b.center().y - 15.0), vec2(176.0, 30.0));
            let resp = ui.interact(btn, ui.id().with("open-kb"), Sense::click());
            crate::ui::a11y::button(&resp, "Open Keyboard Shortcuts");
            p.rect_filled(btn, CornerRadius::same(7), if resp.hovered() { SELECT } else { CONTROL_FILL });
            p.text(btn.center(), Align2::CENTER_CENTER, "Open Keyboard Shortcuts", font(12.5, Weight::Medium), TEXT);
            if resp.clicked() {
                system::open(platform::KEYBOARD_SHORTCUTS_SETTINGS);
            }
        }
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            let (lr, _) = ui.allocate_exact_size(vec2(44.0, 30.0), Sense::hover());
            ui.painter().text(pos2(lr.left(), lr.center().y), Align2::LEFT_CENTER, "Or use", font(12.5, Weight::Regular), TEXT3);
            ui.add_space(4.0);
            for choice in ["cmd+space", "alt+space", "ctrl+space"] {
                let keys = spec_keys(choice);
                let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
                let w = combo_width(ui.painter(), &refs) + 20.0;
                let (r, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                crate::ui::a11y::tab(&resp, &crate::ui::a11y_keys(&spec_label(choice)), spec == choice);
                let on = spec == choice;
                let fill = match (on, resp.hovered()) {
                    (true, _) => ACCENT_FAINT,
                    (false, true) => RAISED,
                    _ => egui::Color32::TRANSPARENT,
                };
                ui.painter().rect_filled(r, CornerRadius::same(7), fill);
                ui.painter().rect_stroke(r, CornerRadius::same(7), Stroke::new(if on { 1.5 } else { 1.0 }, if on { ACCENT } else if resp.hovered() { LEADER } else { EDGE }), StrokeKind::Inside);
                paint_combo(ui.painter(), pos2(r.left() + 10.0, r.center().y), &refs, KeyTone::Quiet);
                if resp.clicked() {
                    self.data.hotkeys.insert("toggle".into(), choice.into());
                    self.dirty = true;
                    self.apply_hotkeys();
                }
                ui.add_space(4.0);
            }
            if self.recording.as_deref() == Some("toggle") {
                self.hotkey_cell(ui, "toggle");
            } else {
                let custom = !spec.is_empty() && !["cmd+space", "alt+space", "ctrl+space"].contains(&spec.as_str());
                let g = ui.painter().layout_no_wrap(if custom { "Change…" } else { "Other…" }.to_owned(), font(12.5, Weight::Regular), TEXT2);
                let kw = combo_width(ui.painter(), &["⌘", "R"]);
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 32.0 + kw, 30.0), Sense::click());
                crate::ui::a11y::button(&resp, if custom { "Change shortcut" } else { "Other shortcut" });
                let fill = match (custom, resp.hovered()) {
                    (true, _) => ACCENT_FAINT,
                    (false, true) => RAISED,
                    _ => egui::Color32::TRANSPARENT,
                };
                ui.painter().rect_filled(r, CornerRadius::same(7), fill);
                ui.painter().rect_stroke(r, CornerRadius::same(7), Stroke::new(if custom { 1.5 } else { 1.0 }, if custom { ACCENT } else if resp.hovered() { LEADER } else { EDGE }), StrokeKind::Inside);
                ui.painter().galley(pos2(r.left() + 12.0, r.center().y - g.size().y / 2.0), g, TEXT2);
                paint_combo(ui.painter(), pos2(r.right() - 10.0 - kw, r.center().y), &["⌘", "R"], KeyTone::Quiet);
                if resp.on_hover_text("Record any shortcut").clicked() {
                    self.start_recording("toggle");
                }
            }
        });
        if let Some(note) = &self.shortcut_note {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(note).font(font(12.5, Weight::Regular)).color(WARNING));
        }
        ui.add_space(8.0);
        self.conflict_bar(ui, "toggle");
    }

    fn ob_line(&mut self, ui: &mut Ui) {
        Self::eyebrow(ui, 2, "The line", "Five moves cover everything", "Try each one here. Nothing runs for real, so you can't break anything.");
        ui.add_space(26.0);
        let moves: [(&[&str], &str, &str); 5] = [
            (&["abc"], "Type", "Apps, files, commands and math."),
            (&["⌃J", "⌃K"], "Move", "Down and up, like in Vim."),
            (&["⇥"], "Scope", "Jump into the selected module."),
            (&["⌘", "K"], "Act", "Every action for the selection."),
            (&["esc"], "Step back", "Close actions or leave a scope."),
        ];
        const STEP: f32 = 56.0;
        let w = ui.available_width();
        let list_w = w - 350.0;
        let (area, _) = ui.allocate_exact_size(vec2(w, moves.len() as f32 * STEP), Sense::hover());
        let p = ui.painter().clone();
        let pr = &self.practice;
        let next = pr.done.iter().position(|d| !d).unwrap_or(moves.len());
        for (i, (keys, title, sub)) in moves.iter().enumerate() {
            let r = Rect::from_min_size(pos2(area.left(), area.top() + i as f32 * STEP), vec2(list_w, STEP - 4.0));
            let done = pr.done[i];
            let now = i == next;
            if now {
                p.rect_filled(r, CornerRadius::same(9), SELECT);
            }
            let c = pos2(r.left() + 21.0, r.top() + 19.0);
            if done {
                paint_check(&p, c, 18.0);
            } else {
                p.circle_stroke(c, 8.5, Stroke::new(1.5, if now { ACCENT } else { LEADER }));
            }
            p.text(pos2(r.left() + 42.0, r.top() + 19.0), Align2::LEFT_CENTER, *title, font(13.5, Weight::Regular), if done || now { TEXT } else { TEXT2 });
            p.text(pos2(r.left() + 42.0, r.top() + 36.0), Align2::LEFT_CENTER, *sub, font(12.0, Weight::Regular), TEXT3);
            let kw = combo_width(&p, keys);
            paint_combo(&p, pos2(r.right() - 12.0 - kw, r.top() + 19.0), keys, if now { KeyTone::Accent } else { KeyTone::Quiet });
        }

        // the practice line: a tiny launcher with three modules to move through
        let demo = Rect::from_min_size(pos2(area.left() + list_w + 24.0, area.top()), vec2(326.0, moves.len() as f32 * STEP - 4.0));
        p.rect_filled(demo, CornerRadius::same(11), SUNK);
        p.rect_stroke(demo, CornerRadius::same(11), Stroke::new(1.0, LINE), StrokeKind::Inside);
        let head = Rect::from_min_size(demo.min, vec2(demo.width(), 46.0));
        p.line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0, LINE));
        let mut x = head.left() + 14.0;
        if let Some(m) = pr.scope {
            let (module, label) = (PRACTICE_MODULES[m].1, PRACTICE_MODULES[m].2);
            x = paint_scope_token(&p, pos2(x, head.center().y), &Scope { module, label }) + 8.0;
        }
        if pr.text.is_empty() {
            let ph = if pr.scope.is_some() { "Filter entries" } else { "Type to search" };
            p.text(pos2(x + 4.0, head.center().y), Align2::LEFT_CENTER, ph, font(15.0, Weight::Regular), TEXT3);
            p.rect_filled(Rect::from_center_size(pos2(x + 1.0, head.center().y), vec2(2.0, 17.0)), CornerRadius::same(1), ACCENT);
        } else {
            let g = p.layout_no_wrap(pr.text.clone(), font(15.0, Weight::Regular), TEXT);
            let gw = g.size().x;
            p.galley(pos2(x, head.center().y - g.size().y / 2.0), g, TEXT);
            p.rect_filled(Rect::from_center_size(pos2(x + gw + 2.0, head.center().y), vec2(2.0, 17.0)), CornerRadius::same(1), ACCENT);
        }
        let rows = pr.rows();
        let sel = pr.sel.min(rows.len().saturating_sub(1));
        let mut y = head.bottom() + 6.0;
        if pr.actions {
            paint_section(&p, Rect::from_min_size(pos2(demo.left() - 4.0, y - 6.0), vec2(demo.width(), 26.0)), "Actions");
            y += 22.0;
            let module = pr.scope.unwrap_or_else(|| rows.get(sel).map(|r| r.0).unwrap_or(0));
            for (i, (g, t)) in PRACTICE_ACTIONS[module].iter().enumerate() {
                let rr = Rect::from_min_size(pos2(demo.left(), y + i as f32 * 38.0), vec2(demo.width(), 38.0));
                paint_row(&p, rr, &RowIcon::Bare(g), &RowSpec { title: t, ..Default::default() }, i == 0, false);
            }
        } else if rows.is_empty() {
            p.text(pos2(demo.center().x, y + 40.0), Align2::CENTER_CENTER, "Nothing matches — esc clears", font(12.5, Weight::Regular), TEXT3);
        } else {
            let mut header_done = false;
            for (i, (_, icon, title, fallback)) in rows.iter().enumerate() {
                if *fallback && !header_done {
                    header_done = true;
                    let label = format!("Use “{}” with", pr.text);
                    paint_section(&p, Rect::from_min_size(pos2(demo.left() - 4.0, y), vec2(demo.width(), 26.0)), &label);
                    y += 24.0;
                }
                let rr = Rect::from_min_size(pos2(demo.left(), y), vec2(demo.width(), 38.0));
                y += 38.0;
                let spec = RowSpec { title, mono: pr.scope == Some(0), ..Default::default() };
                paint_row(&p, rr, icon, &spec, i == sel, false);
            }
        }
        p.text(pos2(demo.left() + 14.0, demo.bottom() - 16.0), Align2::LEFT_CENTER, "↑ ↓ and ⌃N ⌃P move too · nothing here runs", font(11.5, Weight::Regular), TEXT3);
    }

    fn ob_permissions(&mut self, ui: &mut Ui) {
        Self::eyebrow(ui, 4, "Permissions", "Two permissions, then you're set", "Wispbar needs both to work. Each one says what it's used for.");
        ui.add_space(16.0);
        let ax = platform::accessibility_allowed();
        let mut open_ax = false;
        srow_icon_note(ui, RowIcon::Neutral("shield"), "Accessibility", "Unlocks Window Management and paste into the app in front", |ui| {
            if ax {
                allowed(ui);
            } else if primary_button(ui, "Allow", &[]).clicked() || crate::ui::kbnav::take(crate::ui::kbnav::Nav::Activate) {
                open_ax = true;
            }
        });
        if open_ax {
            system::open(platform::ACCESSIBILITY_SETTINGS);
        }
        let folders = self.status.folders;
        let mut ask_folders = false;
        srow_icon_note(ui, RowIcon::Module(Module::Files), "Files & Folders", "Unlocks File Search in Desktop, Documents and Downloads", |ui| {
            if folders == Some(true) {
                allowed(ui);
            } else if folders == Some(false) {
                // macOS asks only once; after a "Don't Allow" the switch lives in System Settings
                if primary_button(ui, "Open Settings", &[]).clicked() || crate::ui::kbnav::take(crate::ui::kbnav::Nav::Activate) {
                    ask_folders = true;
                }
            } else if primary_button_enabled(ui, "Allow", &[], ax).clicked() || (ax && crate::ui::kbnav::take(crate::ui::kbnav::Nav::Activate)) {
                ask_folders = true;
            }
        });
        if ask_folders {
            if folders == Some(false) {
                system::open(platform::FILES_SETTINGS);
            } else {
                self.status.folders = Some(platform::folders_readable());
                if self.status.folders == Some(true) {
                    self.start_file_index();
                }
            }
        }
        let mut login = self.status.login;
        srow_icon_note(ui, RowIcon::Neutral("open"), "Open at login", "Start Wispbar quietly when you log in", |ui| {
            if toggle(ui, &mut login).changed() && platform::set_open_at_login(login).is_ok() {
                self.status.login = login;
            }
        });
        let mut prefs = self.data.prefs.clone();
        srow_icon_note(ui, RowIcon::Module(Module::Clipboard), "Skip private clipboard items", "Copies that password managers mark as private are never kept", |ui| {
            toggle(ui, &mut prefs.skip_private);
        });
        self.set_prefs(prefs);
        ui.add_space(14.0);
        let note = if self.status.folders == Some(false) {
            "A folder was declined. Switch Wispbar on under Files & Folders; this updates by itself."
        } else {
            "Accessibility opens System Settings: switch Wispbar on, then come back here."
        };
        ui.label(egui::RichText::new(note).font(font(12.5, Weight::Regular)).color(TEXT3));
        claim_to(ui, ui.cursor().top());
    }

    fn ob_try(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let spec = self.data.hotkeys.get("toggle").cloned().unwrap_or_else(|| "alt+space".into());
        let label = spec_label(&spec);
        let (r, _) = ui.allocate_exact_size(vec2(w, 440.0), Sense::hover());
        let p = ui.painter();
        let c = r.center().x;
        p.text(pos2(c, r.top() + 8.0), Align2::CENTER_CENTER, "05 — TRY IT", mono(11.5), ACCENT);
        p.text(pos2(c, r.top() + 44.0), Align2::CENTER_CENTER, "Open Wispbar from anywhere", font(30.0, Weight::Semibold), TEXT);
        p.text(pos2(c, r.top() + 80.0), Align2::CENTER_CENTER, format!("Press {label}. This window closes and the line opens where you are."), font(14.0, Weight::Regular), TEXT2);
        let keys = spec_keys(&spec);
        let widths: Vec<f32> = keys.iter().map(|k| if k == "space" { 260.0 } else { 96.0 }).collect();
        let total: f32 = widths.iter().sum::<f32>() + 24.0 * (keys.len().saturating_sub(1)) as f32;
        let mut x = c - total / 2.0;
        for (i, k) in keys.iter().enumerate() {
            if i > 0 {
                p.text(pos2(x + 12.0, r.top() + 160.0), Align2::CENTER_CENTER, "+", font(18.0, Weight::Regular), TEXT3);
                x += 24.0;
            }
            let sym = match k.as_str() {
                "⌘" => Some("key-cmd"),
                "⌥" => Some("key-option"),
                "⌃" => Some("key-control"),
                "⇧" => Some("key-shift"),
                _ => None,
            };
            let word = match k.as_str() {
                "⌘" => "command",
                "⌥" => "option",
                "⌃" => "control",
                "⇧" => "shift",
                other => other,
            };
            big_key(p, Rect::from_min_size(pos2(x, r.top() + 120.0), vec2(widths[i], 80.0)), sym, word, held(ui, k));
            x += widths[i];
        }
        // say what's left to press while the modifiers are down
        let down: Vec<&String> = keys.iter().filter(|k| held(ui, k)).collect();
        if !down.is_empty() && down.len() < keys.len() {
            let rest: Vec<String> = keys.iter().filter(|k| !held(ui, k)).map(|k| if k == "space" { "Space".to_string() } else { k.clone() }).collect();
            let downs: String = down.iter().map(|k| k.as_str()).collect();
            p.text(pos2(c, r.top() + 222.0), Align2::CENTER_CENTER, format!("{downs} is held — now press {}", rest.join(" ")), font(12.5, Weight::Regular), TEXT2);
            ui.ctx().request_repaint();
        }
        // the receipt
        let rec = Rect::from_center_size(pos2(c, r.top() + 330.0), vec2(380.0, 190.0));
        p.rect_filled(rec, CornerRadius::same(10), SUNK);
        p.rect_stroke(rec, CornerRadius::same(10), Stroke::new(1.0, LINE), StrokeKind::Inside);
        p.text(rec.left_top() + vec2(18.0, 20.0), Align2::LEFT_CENTER, "YOUR SETUP", mono(11.0), TEXT3);
        let rows = [
            ("Hotkey", label.clone()),
            ("Modules", format!("{} of 7 on", 7 - self.data.disabled.len())),
            ("Accessibility", if platform::accessibility_allowed() { "Allowed".into() } else { "Not yet".into() }),
            ("Files & Folders", match self.status.folders { Some(true) => "Allowed".into(), _ => "Not yet".into() }),
            ("Clipboard", self.data.clipboard_keep.replace("P1W", "1 week").replace("P1D", "1 day").replace("P1M", "1 month").replace("P3M", "3 months").replace("unlimited", "Forever")),
            ("Open at login", if self.status.login { "On".into() } else { "Off".into() }),
        ];
        for (i, (a, b)) in rows.iter().enumerate() {
            let y = rec.top() + 46.0 + i as f32 * 24.0;
            let ga = p.layout_no_wrap((*a).to_owned(), font(12.5, Weight::Regular), TEXT2);
            let aw = ga.size().x;
            p.galley(pos2(rec.left() + 18.0, y - ga.size().y / 2.0), ga, TEXT2);
            let gb = p.layout_no_wrap(b.clone(), mono(12.0), TEXT);
            let bx = rec.right() - 18.0 - gb.size().x;
            p.galley(pos2(bx, y - gb.size().y / 2.0), gb, TEXT);
            leader(p, rec.left() + 18.0 + aw + 8.0, bx - 8.0, y + 1.0, EDGE);
        }
    }
}

impl App {
    /// Both permissions the onboarding asks for.
    pub(crate) fn permissions_ok(&self) -> bool {
        platform::accessibility_allowed() && self.status.folders == Some(true)
    }
}

/// Whether a key of a shortcut ("⌘", "space", "K") is held down right now.
fn held(ui: &Ui, k: &str) -> bool {
    ui.input(|i| match k {
        "⌘" => i.modifiers.mac_cmd || i.modifiers.command,
        "⌥" => i.modifiers.alt,
        "⌃" => i.modifiers.ctrl,
        "⇧" => i.modifiers.shift,
        "space" => i.key_down(egui::Key::Space),
        other => egui::Key::from_name(other).is_some_and(|key| i.key_down(key)),
    })
}

fn allowed(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(92.0, 22.0), Sense::hover());
    let p = ui.painter();
    paint_check(p, pos2(r.left() + 9.0, r.center().y), 18.0);
    p.text(pos2(r.left() + 24.0, r.center().y), Align2::LEFT_CENTER, "Allowed", font(13.0, Weight::Regular), ACCENT);
}

/// The modules in the practice line: (id, module, label).
const PRACTICE_MODULES: [(&str, Module, &str); 3] = [("clipboard", Module::Clipboard, "Clipboard"), ("notes", Module::Notes, "Notes"), ("windows", Module::Windows, "Windows")];

/// What ⌘K shows for each practice module.
const PRACTICE_ACTIONS: [[(&str, &str); 2]; 3] = [
    [("clipboard", "Paste to Active App"), ("copy", "Copy to Clipboard")],
    [("open", "Open Note"), ("copy", "Copy as Markdown")],
    [("windows", "Run Layout"), ("keyboard", "Set Shortcut")],
];

/// Entries inside each practice module once scoped.
const PRACTICE_ENTRIES: [[&str; 3]; 3] = [
    ["git rebase -i origin/main", "https://linear.app/wispbar", "brew upgrade --cask"],
    ["Release checklist", "Ideas for the menu bar", "Standup notes"],
    ["Left Half", "Right Half", "Almost Maximize"],
];

/// The onboarding's pretend launcher. `done` follows the five moves: type, move, scope, act, step back.
#[derive(Default)]
pub struct Practice {
    pub done: [bool; 5],
    pub text: String,
    pub sel: usize,
    pub scope: Option<usize>,
    pub actions: bool,
}

impl Practice {
    /// The rows under the line right now: (module index, icon, title, fallback). Like the real line,
    /// typed text never empties it: modules that don't match are offered under "Use … with".
    pub fn rows(&self) -> Vec<(usize, RowIcon, String, bool)> {
        let q = self.text.to_lowercase();
        let all: Vec<(usize, RowIcon, String)> = match self.scope {
            None => PRACTICE_MODULES
                .iter()
                .enumerate()
                .map(|(i, (_, m, label))| {
                    let title = match i {
                        0 => "Clipboard History".to_string(),
                        1 => "Search Notes".to_string(),
                        _ => format!("{label} Layouts"),
                    };
                    (i, RowIcon::Module(*m), title)
                })
                .collect(),
            Some(m) => {
                let icon = match m {
                    0 => "text",
                    1 => "notes",
                    _ => "windows",
                };
                PRACTICE_ENTRIES[m].iter().map(|t| (m, RowIcon::Neutral(icon), t.to_string())).collect()
            }
        };
        let (hits, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|r| q.is_empty() || r.2.to_lowercase().contains(&q));
        let mut out: Vec<_> = hits.into_iter().map(|(m, i, t)| (m, i, t, false)).collect();
        if self.scope.is_none() {
            out.extend(rest.into_iter().map(|(m, i, t)| (m, i, t, true)));
        }
        out
    }
}
