//! Settings: five tabs of ledger lines — label, dotted leader, control. Every change saves at once and
//! takes effect without a restart.

use super::hotkeys::{spec_keys, spec_label};
use crate::ui::components::*;
use crate::ui::glyph;
use crate::ui::kbnav::{self, Nav};
use crate::ui::theme::*;
use crate::{default_alias, platform, system, winmgmt, App};
use eframe::egui::{self, pos2, vec2, Align, Align2, CornerRadius, Layout, Rect, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder};

pub const TABS: [(&str, &str); 5] = [("sliders", "General"), ("apps", "Modules"), ("clipboard", "Clipboard"), ("windows", "Windows"), ("keyboard", "Shortcuts")];
pub const SETTINGS_SIZE: [f32; 2] = [780.0, 620.0];
const TAB_BAR_H: f32 = 76.0;

/// Modules that can be switched off, aliased and given a shortcut.
pub const MODULES: [(&str, Module, &str); 7] = [
    ("cmd.clipboard", Module::Clipboard, "Clipboard History"),
    ("cmd.snippets", Module::Snippets, "Snippets"),
    ("cmd.notes", Module::Notes, "Notes"),
    ("cmd.quicklinks", Module::Quicklinks, "Quicklinks"),
    ("cmd.files", Module::Files, "File Search"),
    ("cmd.emoji", Module::Emoji, "Emoji & Symbols"),
    ("cmd.windows", Module::Windows, "Window Management"),
];

const RETENTION_CHOICES: [(&str, &str); 5] = [("P1D", "1 day"), ("P1W", "1 week"), ("P1M", "1 month"), ("P3M", "3 months"), ("unlimited", "Forever")];

fn group(ui: &mut Ui, t: &str) {
    ui.add_space(16.0);
    ui.label(egui::RichText::new(t.to_uppercase()).font(mono(11.0)).color(TEXT3));
    ui.add_space(2.0);
}

/// `put`/`scope_builder` move the layout cursor back to the child's bottom; claim the rest of the row.
pub(crate) fn claim_to(ui: &mut Ui, bottom: f32) {
    let gap = bottom - ui.cursor().top();
    if gap > 0.0 {
        ui.add_space(gap);
    }
}

/// One ledger line: label (and a note under it), dotted leader, then `control` aligned right.
pub(crate) fn srow(ui: &mut Ui, label: &str, note: &str, control: impl FnOnce(&mut Ui)) {
    kbnav::row(|focused| srow_inner(ui, label, note, focused, control));
}

/// A Settings row led by an icon (a module's square or a layout diagram), its control at the end.
pub(crate) fn srow_icon(ui: &mut Ui, icon: RowIcon, label: &str, control: impl FnOnce(&mut Ui)) {
    srow_icon_note(ui, icon, label, "", control)
}

/// `srow_icon` with a second line under the label.
pub(crate) fn srow_icon_note(ui: &mut Ui, icon: RowIcon, label: &str, note: &str, control: impl FnOnce(&mut Ui)) {
    kbnav::row(|focused| {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, if note.is_empty() { 40.0 } else { 52.0 }), Sense::hover());
        if focused {
            focus_band(ui, r);
        }
        let p = ui.painter().clone();
        let cy = r.center().y;
        let ir = Rect::from_center_size(pos2(r.left() + 10.0, cy), vec2(20.0, 20.0));
        paint_row_icon(&p, ir, &icon, false, false);
        let g = p.layout_no_wrap(label.to_owned(), font(13.5, Weight::Regular), TEXT);
        let mut label_end = ir.right() + 12.0 + g.size().x;
        if note.is_empty() {
            p.galley(pos2(ir.right() + 12.0, cy - g.size().y / 2.0), g, TEXT);
        } else {
            p.galley(pos2(ir.right() + 12.0, cy - 9.0 - g.size().y / 2.0), g, TEXT);
            let ng = line(&p, note, font(12.0, Weight::Regular), TEXT3, w * 0.55);
            label_end = label_end.max(ir.right() + 12.0 + ng.size().x);
            p.galley(pos2(ir.right() + 12.0, cy + 9.0 - ng.size().y / 2.0), ng, TEXT3);
        }
        let right = Rect::from_min_max(pos2(label_end + 24.0, r.top() + 4.0), pos2(r.right(), r.bottom() - 4.0));
        let used = crate::ui::a11y::labelled(label, || ui.scope_builder(UiBuilder::new().max_rect(right).layout(Layout::right_to_left(Align::Center)), control).response.rect);
        leader(&p, label_end + 10.0, used.left() - 10.0, cy + 1.0, EDGE);
        claim_to(ui, r.bottom());
    })
}

/// The row a keyboard user is on: a soft band behind it, scrolled into view when focus moves there.
pub(crate) fn focus_band(ui: &mut Ui, r: Rect) {
    ui.painter().rect_filled(r.expand2(vec2(12.0, 0.0)), CornerRadius::same(8), SELECT);
    if kbnav::moved() {
        ui.scroll_to_rect(r, None);
    }
}

fn srow_inner(ui: &mut Ui, label: &str, note: &str, focused: bool, control: impl FnOnce(&mut Ui)) {
    let w = ui.available_width();
    let h = if note.is_empty() { 42.0 } else { 48.0 };
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    if focused {
        focus_band(ui, r);
    }
    let p = ui.painter().clone();
    let cy = r.center().y;
    let lg = p.layout_no_wrap(label.to_owned(), font(13.5, Weight::Regular), TEXT);
    let mut label_end = r.left() + lg.size().x;
    if note.is_empty() {
        p.galley(pos2(r.left(), cy - lg.size().y / 2.0), lg, TEXT);
    } else {
        p.galley(pos2(r.left(), cy - 9.0 - lg.size().y / 2.0), lg, TEXT);
        let ng = line(&p, note, font(12.0, Weight::Regular), TEXT3, w * 0.55);
        label_end = label_end.max(r.left() + ng.size().x);
        p.galley(pos2(r.left(), cy + 9.0 - ng.size().y / 2.0), ng, TEXT3);
    }
    let right = Rect::from_min_max(pos2(label_end + 24.0, r.top() + 4.0), pos2(r.right(), r.bottom() - 4.0));
    // the row's label names its control for VoiceOver
    let used = crate::ui::a11y::labelled(label, || ui.scope_builder(UiBuilder::new().max_rect(right).layout(Layout::right_to_left(Align::Center)), control).response.rect);
    leader(&p, label_end + 10.0, used.left() - 10.0, cy + 1.0, EDGE);
    claim_to(ui, r.bottom());
}

fn status_dot(ui: &mut Ui, ok: bool, text: &str) {
    let g = ui.painter().layout_no_wrap(text.to_owned(), font(12.5, Weight::Regular), if ok { TEXT2 } else { WARNING });
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 20.0), Sense::hover());
    ui.painter().circle_filled(pos2(r.left() + 4.0, r.center().y), 4.0, if ok { ACCENT } else { WARNING });
    ui.painter().galley(pos2(r.left() + 14.0, r.center().y - g.size().y / 2.0), g, if ok { TEXT2 } else { WARNING });
}

impl App {
    /// The shortcut for a command, as keycaps you click to record a new one.
    pub(crate) fn hotkey_cell(&mut self, ui: &mut Ui, id: &str) {
        let p = ui.painter().clone();
        if let Some((cid, spec, _)) = self.conflict.clone().filter(|c| c.0 == id) {
            // the combination waiting on Replace or Cancel
            let _ = cid;
            let keys = spec_keys(&spec);
            let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
            let kw = combo_width(&p, &refs);
            let (r, _) = ui.allocate_exact_size(vec2(kw + 20.0, 30.0), Sense::hover());
            p.rect_filled(r, CornerRadius::same(7), WARNING.gamma_multiply(0.08));
            p.rect_stroke(r, CornerRadius::same(7), Stroke::new(1.5, WARNING), StrokeKind::Inside);
            paint_combo(&p, pos2(r.left() + 10.0, r.center().y), &refs, KeyTone::Quiet);
            return;
        }
        if self.recording.as_deref() == Some(id) {
            // the modifiers being held show up live, so it's clear the keys are being heard
            let m = ui.input(|i| i.modifiers);
            let mut held: Vec<&str> = vec![];
            if m.ctrl {
                held.push("⌃");
            }
            if m.alt {
                held.push("⌥");
            }
            if m.shift {
                held.push("⇧");
            }
            if m.mac_cmd || m.command {
                held.push("⌘");
            }
            let text = if held.is_empty() {
                if id == "toggle" { "Hold ⌘ ⌥ or ⌃, then a key · esc cancels" } else { "Hold ⌘ ⌥ or ⌃, then a key · ⌫ clears · esc cancels" }
            } else {
                "+ a key"
            };
            let g = p.layout_no_wrap(text.to_owned(), font(12.0, Weight::Regular), ACCENT);
            let kw = if held.is_empty() { 0.0 } else { combo_width(&p, &held) + 8.0 };
            let (r, _) = ui.allocate_exact_size(vec2(kw + g.size().x + 20.0, 30.0), Sense::hover());
            p.rect_filled(r, CornerRadius::same(7), ACCENT_FAINT);
            p.rect_stroke(r, CornerRadius::same(7), Stroke::new(1.5, ACCENT), StrokeKind::Inside);
            if !held.is_empty() {
                paint_combo(&p, pos2(r.left() + 10.0, r.center().y), &held, KeyTone::Accent);
            }
            p.galley(pos2(r.left() + 10.0 + kw, r.center().y - g.size().y / 2.0), g, ACCENT);
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        let resp = match self.data.hotkeys.get(id).cloned() {
            Some(spec) => {
                let keys = spec_keys(&spec);
                let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
                let w = combo_width(&p, &refs);
                let (r, resp) = ui.allocate_exact_size(vec2(w + 8.0, 26.0), Sense::click());
                if resp.hovered() {
                    p.rect_filled(r, CornerRadius::same(6), SELECT);
                }
                paint_combo(&p, pos2(r.left() + 4.0, r.center().y), &refs, KeyTone::Quiet);
                resp.on_hover_text("Click to record a new shortcut")
            }
            None => {
                let g = p.layout_no_wrap("Record".to_owned(), font(12.5, Weight::Regular), TEXT3);
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 26.0), Sense::click());
                if resp.hovered() {
                    p.rect_filled(r, CornerRadius::same(6), SELECT);
                }
                p.galley(pos2(r.left() + 8.0, r.center().y - g.size().y / 2.0), g, TEXT3);
                resp
            }
        };
        let what = crate::ui::a11y::label_or("Shortcut");
        let now = self.data.hotkeys.get(id).map(|s| crate::ui::a11y_keys(&spec_label(s))).unwrap_or_else(|| "none".into());
        crate::ui::a11y::button(&resp, &format!("{what} shortcut: {now}. Press to record a new one"));
        if resp.clicked() || kbnav::take(Nav::Activate) || kbnav::take(Nav::Record) {
            self.start_recording(id);
        }
    }

    /// `t` is how far the current tab has faded in (0 → 1).
    /// Under a row whose new shortcut another command already uses: say which, and offer Replace or Cancel.
    pub(crate) fn conflict_bar(&mut self, ui: &mut Ui, id: &str) {
        let Some((cid, spec, other)) = self.conflict.clone() else { return };
        if cid != id {
            return;
        }
        let w = ui.available_width();
        ui.add_space(2.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, CornerRadius::same(8), WARNING.gamma_multiply(0.08));
        p.rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, WARNING.gamma_multiply(0.45)), StrokeKind::Inside);
        let text = format!("{} is already used by “{}”.", spec_label(&spec), self.command_name(&other));
        p.text(pos2(r.left() + 14.0, r.center().y), Align2::LEFT_CENTER, text, font(12.5, Weight::Regular), WARNING);
        let mut choice = None;
        ui.scope_builder(UiBuilder::new().max_rect(r.shrink2(vec2(8.0, 3.0))).layout(Layout::right_to_left(Align::Center)), |ui| {
            if ghost_button(ui, "Cancel", &["esc"]).clicked() {
                choice = Some(false);
            }
            if ghost_button(ui, "Replace", &["↵"]).clicked() {
                choice = Some(true);
            }
        });
        claim_to(ui, r.bottom() + 4.0);
        if let Some(c) = choice {
            self.resolve_conflict(c);
        }
    }

    pub(crate) fn draw_settings(&mut self, ui: &mut Ui, rect: Rect, tab: usize, t: f32) {
        let p = ui.painter().clone();
        // tab bar
        let bar = Rect::from_min_size(rect.min, vec2(rect.width(), TAB_BAR_H));
        p.rect_filled(bar, CornerRadius::ZERO, SUNK);
        p.line_segment([bar.left_bottom(), bar.right_bottom()], Stroke::new(1.0, LINE));
        let tw = 84.0;
        let x0 = bar.center().x - tw * TABS.len() as f32 / 2.0;
        for (i, (g, name)) in TABS.iter().enumerate() {
            let r = Rect::from_min_size(pos2(x0 + i as f32 * tw, bar.top() + 10.0), vec2(tw - 6.0, 56.0));
            let resp = ui.interact(r, ui.id().with(("tab", i)), Sense::click());
            let on = i == tab;
            if on {
                p.rect_filled(r, CornerRadius::same(8), SELECT);
            } else if resp.hovered() {
                p.rect_filled(r, CornerRadius::same(8), RAISED);
            }
            crate::ui::a11y::tab(&resp, name, on);
            glyph::paint(&p, Rect::from_center_size(pos2(r.center().x, r.top() + 19.0), vec2(18.0, 18.0)), g, if on { ACCENT } else { TEXT2 }, glyph::STROKE_BARE);
            p.text(pos2(r.center().x, r.top() + 42.0), Align2::CENTER_CENTER, *name, font(11.5, Weight::Medium), if on { TEXT } else { TEXT2 });
            if resp.clicked() {
                self.panel = Some(crate::Panel::Settings(i));
            }
        }
        let body = Rect::from_min_max(pos2(rect.left(), bar.bottom()), rect.max);
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.multiply_opacity(t);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                egui::Frame::new().inner_margin(egui::Margin { left: 36, right: 36, top: 4, bottom: 24 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    match tab {
                        0 => self.settings_general(ui),
                        1 => self.settings_modules(ui),
                        2 => self.settings_clipboard(ui),
                        3 => self.settings_windows(ui),
                        _ => self.settings_shortcuts(ui),
                    }
                });
            });
        });
    }

    fn settings_general(&mut self, ui: &mut Ui) {
        let mut prefs = self.data.prefs.clone();
        group(ui, "Opening");
        srow(ui, "Show and hide Wispbar", "", |ui| self.hotkey_cell(ui, "toggle"));
        let spot = self.status.spotlight == Some(true) && self.data.hotkeys.get("toggle").is_some_and(|s| s == "cmd+space");
        srow(ui, "Spotlight", if spot { "Spotlight still answers ⌘Space" } else { "" }, |ui| {
            if spot {
                if ghost_button(ui, "Open Keyboard Shortcuts", &[]).clicked() || kbnav::take(Nav::Activate) {
                    system::open(platform::KEYBOARD_SHORTCUTS_SETTINGS);
                }
            } else {
                status_dot(ui, true, "⌘Space is free");
            }
        });
        let mut pos = usize::from(prefs.upper_third);
        srow(ui, "Position", "Where the line appears", |ui| {
            segmented(ui, &["Centre", "Upper third"], &mut pos);
        });
        prefs.upper_third = pos == 1;
        srow(ui, "Show in menu bar", "Open, Settings and Quit, one click away", |ui| {
            toggle(ui, &mut prefs.menu_bar);
        });
        let mut login = self.status.login;
        srow(ui, "Open at login", "", |ui| {
            if toggle(ui, &mut login).changed() {
                match platform::set_open_at_login(login) {
                    Ok(()) => self.status.login = login,
                    Err(e) => self.toast(format!("Couldn't change login item: {e}"), false),
                }
            }
        });
        group(ui, "Updates");
        srow(ui, "Check for updates automatically", "Every few hours; you choose when to install", |ui| {
            toggle(ui, &mut prefs.check_updates);
        });
        let (status, ok) = self.update_status();
        let available = matches!(self.update, crate::updater::UpdateState::Available(_));
        let busy = matches!(self.update, crate::updater::UpdateState::Checking | crate::updater::UpdateState::Installing(_));
        srow(ui, &format!("Wispbar {}", crate::updater::CURRENT), &status, |ui| {
            if available {
                if primary_button(ui, "Install and Relaunch", &[]).clicked() || kbnav::take(Nav::Activate) {
                    self.install_update();
                }
            } else if busy {
                status_dot(ui, ok, if matches!(self.update, crate::updater::UpdateState::Checking) { "Checking…" } else { "Installing…" });
            } else if ghost_button(ui, "Check Now", &[]).clicked() || kbnav::take(Nav::Activate) {
                self.check_updates(true);
            }
        });
        group(ui, "The line");
        srow(ui, "Shortcut hints in footer", "", |ui| {
            toggle(ui, &mut prefs.show_hints);
        });
        srow(ui, "Show aliases next to results", "", |ui| {
            toggle(ui, &mut prefs.show_aliases);
        });
        group(ui, "Calculator");
        srow(ui, "Pixels per rem", "", |ui| {
            ui.label(egui::RichText::new("px").font(mono(12.5)).color(TEXT3));
            let resp = ui.add(TextEdit::singleline(&mut self.rem_buf).desired_width(44.0).font(mono(12.5)).horizontal_align(Align::Max));
            if kbnav::take(Nav::Activate) {
                resp.request_focus();
            }
            if resp.changed() {
                if let Ok(v) = self.rem_buf.trim().parse::<f64>() {
                    if v > 0.0 {
                        prefs.rem_px = v;
                    }
                }
            }
        });
        srow(ui, "Work hours per day", "Used for “3 workdays in hours”", |ui| {
            ui.label(egui::RichText::new("h").font(mono(12.5)).color(TEXT3));
            let resp = ui.add(TextEdit::singleline(&mut self.hours_buf).desired_width(44.0).font(mono(12.5)).horizontal_align(Align::Max));
            if kbnav::take(Nav::Activate) {
                resp.request_focus();
            }
            if resp.changed() {
                if let Ok(v) = self.hours_buf.trim().parse::<f64>() {
                    if v > 0.0 && v <= 24.0 {
                        prefs.work_hours = v;
                    }
                }
            }
        });
        self.set_prefs(prefs);
    }

    /// One module line: on/off, alias, shortcut. Shared by Settings and onboarding.
    /// `described`: onboarding adds what each module is for under its name.
    pub(crate) fn module_rows(&mut self, ui: &mut Ui, described: bool) {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
        let p = ui.painter().clone();
        let f = font(11.0, Weight::Regular);
        p.text(pos2(r.left() + 12.0, r.center().y), Align2::LEFT_CENTER, "Module", f.clone(), TEXT3);
        p.text(pos2(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, "On", f.clone(), TEXT3);
        p.text(pos2(r.right() - 66.0, r.center().y), Align2::RIGHT_CENTER, "Shortcut", f.clone(), TEXT3);
        p.text(pos2(r.right() - 222.0, r.center().y), Align2::CENTER_CENTER, "Alias", f, TEXT3);
        let mut changed_modules = false;
        let layouts = format!("{} layouts on your keys", self.win_cmds.len());
        for (id, m, name) in MODULES {
            let (r, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
            let focused = kbnav::enter();
            if focused {
                focus_band(ui, r.shrink2(vec2(12.0, 0.0)));
            }
            let on = !self.data.disabled.iter().any(|d| d == id);
            let p = ui.painter().clone();
            let cy = r.center().y;
            let icon = Rect::from_center_size(pos2(r.left() + 12.0 + 10.0, cy), vec2(20.0, 20.0));
            module_square(&p, icon, m);
            if !on {
                p.rect_filled(icon, CornerRadius::same(5), egui::Color32::from_black_alpha(140));
            }
            let g = p.layout_no_wrap(name.to_owned(), font(13.5, Weight::Regular), if on { TEXT } else { TEXT3 });
            let mut name_end = icon.right() + 12.0 + g.size().x;
            let about = match id {
                "cmd.clipboard" => "Everything you copy, searchable",
                "cmd.snippets" => "Reusable text with placeholders",
                "cmd.notes" => "Quick markdown notes",
                "cmd.quicklinks" => "Links that take an argument",
                "cmd.files" => "Names in your folders",
                "cmd.emoji" => "Search and paste",
                _ => layouts.as_str(),
            };
            if described {
                p.galley(pos2(icon.right() + 12.0, cy - 8.0 - g.size().y / 2.0), g, TEXT);
                let ag = p.layout_no_wrap(about.to_owned(), font(11.5, Weight::Regular), TEXT3);
                name_end = name_end.max(icon.right() + 12.0 + ag.size().x);
                p.galley(pos2(icon.right() + 12.0, cy + 9.0 - ag.size().y / 2.0), ag, TEXT3);
            } else {
                p.galley(pos2(icon.right() + 12.0, cy - g.size().y / 2.0), g, TEXT);
            }
            let mut on_now = on;
            let col = |l: f32, rr: f32| Rect::from_min_max(pos2(r.right() - l, r.top() + 6.0), pos2(r.right() - rr, r.bottom() - 6.0));
            crate::ui::a11y::labelled(name, || ui.scope_builder(UiBuilder::new().max_rect(col(52.0, 12.0)).layout(Layout::right_to_left(Align::Center)), |ui| toggle(ui, &mut on_now)));
            crate::ui::a11y::labelled(name, || ui.scope_builder(UiBuilder::new().max_rect(col(66.0 + 150.0, 62.0)).layout(Layout::right_to_left(Align::Center)), |ui| self.hotkey_cell(ui, id)));
            let alias_rect = col(222.0 + 26.0, 222.0 - 26.0);
            ui.scope_builder(UiBuilder::new().max_rect(alias_rect).layout(Layout::left_to_right(Align::Center)), |ui| {
                let alias = self.data.aliases.entry(id.to_string()).or_insert_with(|| default_alias(id).unwrap_or("").to_string());
                let resp = ui.add(TextEdit::singleline(alias).desired_width(alias_rect.width() - 8.0).font(mono(12.0)).horizontal_align(Align::Center));
                crate::ui::a11y::search(ui.ctx(), resp.id, &format!("Alias for {name}"), None);
                if kbnav::take(Nav::Alias) {
                    resp.request_focus();
                }
                if resp.changed() {
                    self.dirty = true;
                }
            });
            kbnav::leave();
            leader(&p, name_end + 10.0, alias_rect.left() - 10.0, cy + 1.0, EDGE);
            claim_to(ui, r.bottom());
            self.conflict_bar(ui, id);
            if on_now != on {
                if on_now {
                    self.data.disabled.retain(|d| d != id);
                } else {
                    self.data.disabled.push(id.to_string());
                }
                changed_modules = true;
            }
        }
        if changed_modules {
            self.dirty = true;
            self.apply_hotkeys();
        }
        // what the keyboard does here
        ui.add_space(10.0);
        let (r, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
        let p = ui.painter();
        let mut x = r.left() + 12.0;
        for (label, keys) in [("Toggle", &["space"][..]), ("Edit alias", &["A"][..]), ("Record hotkey", &["⌘", "R"][..])] {
            let g = p.layout_no_wrap(label.to_owned(), font(12.0, Weight::Regular), TEXT3);
            let gw = g.size().x;
            p.galley(pos2(x, r.center().y - g.size().y / 2.0), g, TEXT3);
            x += gw + 7.0;
            paint_combo(p, pos2(x, r.center().y), keys, KeyTone::Quiet);
            x += combo_width(p, keys) + 18.0;
        }
    }

    fn settings_modules(&mut self, ui: &mut Ui) {
        group(ui, "Modules");
        self.module_rows(ui, false);
        ui.add_space(10.0);
        ui.label(egui::RichText::new("A module that's off disappears from the line and its shortcut stops working. Aliases open a module when you type them and press Tab.").font(font(12.0, Weight::Regular)).color(TEXT3));
    }

    fn settings_clipboard(&mut self, ui: &mut Ui) {
        let mut prefs = self.data.prefs.clone();
        group(ui, "History");
        let mut keep = RETENTION_CHOICES.iter().position(|(c, _)| *c == self.data.clipboard_keep).unwrap_or(1);
        let before = keep;
        srow(ui, "Keep history for", "", |ui| {
            let labels: Vec<&str> = RETENTION_CHOICES.iter().map(|c| c.1).collect();
            segmented(ui, &labels, &mut keep);
        });
        if keep != before {
            self.data.clipboard_keep = RETENTION_CHOICES[keep].0.to_string();
            self.data.prune_clipboard();
            self.dirty = true;
        }
        group(ui, "Privacy");
        srow(ui, "Skip items marked private", "Passwords from 1Password, Bitwarden and other managers", |ui| {
            toggle(ui, &mut prefs.skip_private);
        });
        group(ui, "Return key");
        let mut ret = usize::from(!prefs.paste_on_return);
        let note = if crate::platform::accessibility_allowed() { "Paste needs Accessibility — it's allowed" } else { "Paste needs Accessibility, which isn't allowed yet" };
        srow(ui, "On a clipboard entry", note, |ui| {
            segmented(ui, &["Paste in app", "Copy"], &mut ret);
        });
        prefs.paste_on_return = ret == 0;
        group(ui, "Storage");
        let bytes: usize = self.data.clipboard.iter().map(|c| c.text.len()).sum();
        let label = format!("{} entries · {}", self.data.clipboard.len(), crate::human_size(bytes as u64));
        srow(ui, &label, "Stored on this Mac only", |ui| {
            let text = if self.confirm_clear { "Click again to clear" } else { "Clear history…" };
            let g = ui.painter().layout_no_wrap(text.to_owned(), font(12.5, Weight::Regular), ERROR);
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 28.0), Sense::click());
            let fill = if self.confirm_clear { ERROR.gamma_multiply(0.18) } else { egui::Color32::TRANSPARENT };
            ui.painter().rect_filled(r, CornerRadius::same(7), fill);
            ui.painter().rect_stroke(r, CornerRadius::same(7), Stroke::new(1.0, ERROR.gamma_multiply(0.5)), StrokeKind::Inside);
            ui.painter().galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, ERROR);
            if resp.clicked() || kbnav::take(Nav::Activate) {
                if self.confirm_clear {
                    self.data.clipboard.clear();
                    self.dirty = true;
                    self.confirm_clear = false;
                    self.toast("Clipboard history cleared", true);
                } else {
                    self.confirm_clear = true;
                }
            }
        });
        self.set_prefs(prefs);
    }

    fn settings_windows(&mut self, ui: &mut Ui) {
        let mut prefs = self.data.prefs.clone();
        let pick = |ui: &mut Ui, opts: &[f64], value: &mut f64, fmt: &dyn Fn(f64) -> String| {
            let labels: Vec<String> = opts.iter().map(|v| fmt(*v)).collect();
            let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
            let mut i = opts.iter().position(|o| (o - *value).abs() < 1e-6).unwrap_or(0);
            if segmented(ui, &refs, &mut i).changed() {
                *value = opts[i];
            }
        };
        let px = |v: f64| format!("{v}");
        let pct = |v: f64| format!("{}%", (v * 100.0).round());
        group(ui, "Layout");
        srow(ui, "Gap between windows", "Points", |ui| pick(ui, &[0.0, 8.0, 16.0, 32.0, 64.0], &mut prefs.inner_gap, &px));
        srow(ui, "Gap to screen edges", "Points", |ui| pick(ui, &[0.0, 8.0, 16.0, 32.0, 64.0], &mut prefs.outer_gap, &px));
        srow(ui, "Almost Maximize", "", |ui| pick(ui, &[0.6, 0.7, 0.8, 0.9], &mut prefs.almost, &pct));
        let (rw, rmw, rmh) = winmgmt::REASONABLE;
        srow(ui, "Reasonable Size", "", |ui| {
            ui.label(egui::RichText::new(format!("{}% · max {rmw} × {rmh}", rw * 100.0)).font(mono(12.5)).color(TEXT2));
        });
        group(ui, "Moving");
        srow(ui, "Step for Make Larger and Nudge", "Points", |ui| pick(ui, &[16.0, 32.0, 64.0, 128.0], &mut prefs.step, &px));
        srow(ui, "Repeat to cycle sizes", "½ → ⅔ → ⅓", |ui| {
            toggle(ui, &mut prefs.cycle_sizes);
        });
        let set = self.data.hotkeys.keys().filter(|k| k.starts_with("window.")).count();
        group(ui, &format!("Shortcuts · {set} of {} set", self.win_cmds.len()));
        srow(ui, "Layout shortcuts", "Give any layout a shortcut that works from every app", |ui| {
            if ghost_button(ui, "Open Shortcuts", &["⌘", "5"]).clicked() || kbnav::take(Nav::Activate) {
                self.panel = Some(crate::Panel::Settings(4));
            }
        });
        self.set_prefs(prefs);
    }

    fn settings_shortcuts(&mut self, ui: &mut Ui) {
        ui.add_space(12.0);
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
        ui.painter().rect_filled(r, CornerRadius::same(7), SUNK);
        ui.painter().rect_stroke(r, CornerRadius::same(7), Stroke::new(1.0, LINE), StrokeKind::Inside);
        glyph::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(14.0, 14.0)), "search", TEXT3, glyph::STROKE_BARE);
        let field = Rect::from_min_max(pos2(r.left() + 34.0, r.top() + 7.0), pos2(r.right() - 90.0, r.bottom() - 7.0));
        ui.put(field, TextEdit::singleline(&mut self.settings_filter).frame(false).hint_text("Filter commands").font(font(13.0, Weight::Regular)));
        let set = self.data.hotkeys.len();
        ui.painter().text(pos2(r.right() - 12.0, r.center().y), Align2::RIGHT_CENTER, format!("{set} set"), font(12.0, Weight::Regular), TEXT3);
        claim_to(ui, r.bottom());
        let q = self.settings_filter.trim().to_lowercase();
        let matches = |t: &str| q.is_empty() || t.to_lowercase().contains(&q);
        let general = [("toggle", "Show and hide Wispbar")];
        let windows: Vec<(String, String)> = self.win_cmds.iter().map(|c| (format!("window.{}", c.key), c.title.to_string())).collect();
        if general.iter().any(|g| matches(g.1)) {
            group(ui, "General");
            for (id, label) in general {
                if matches(label) {
                    srow(ui, label, "", |ui| self.hotkey_cell(ui, id));
                    self.conflict_bar(ui, id);
                }
            }
        }
        if MODULES.iter().any(|m| matches(m.2)) {
            group(ui, "Modules");
            for (id, m, label) in MODULES {
                if matches(label) {
                    srow_icon(ui, RowIcon::Module(m), label, |ui| self.hotkey_cell(ui, id));
                    self.conflict_bar(ui, id);
                }
            }
        }
        if windows.iter().any(|w| matches(&w.1)) {
            group(ui, "Window Management");
            for (i, (id, label)) in windows.iter().enumerate() {
                if matches(label) {
                    let icon = RowIcon::Layout(super::list::win_frac(&self.win_cmds[i]));
                    srow_icon(ui, icon, label, |ui| self.hotkey_cell(ui, id));
                    self.conflict_bar(ui, id);
                }
            }
        }
        if let Some(msg) = &self.shortcut_note {
            ui.add_space(10.0);
            ui.label(egui::RichText::new(msg).font(font(12.5, Weight::Regular)).color(WARNING));
        }
    }
}

impl App {
    /// The line under the version in Settings › General, and whether it's good news.
    fn update_status(&self) -> (String, bool) {
        use crate::updater::UpdateState::*;
        match &self.update {
            Idle => ("Not checked yet".into(), true),
            Checking => ("Looking for a new version".into(), true),
            UpToDate => ("Up to date".into(), true),
            Available(r) => (format!("Version {} is ready to install", r.version), true),
            Installing(v) => (format!("Installing {v}; Wispbar reopens by itself"), true),
            Failed(e) => (e.clone(), false),
        }
    }
}
