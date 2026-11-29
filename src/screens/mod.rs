//! Ledger screens: the launcher frame (search line, body, footer) and the height it asks the OS for.
//! Each body lives in its own file; all of them draw only through `ui::components`.

mod actions;
mod emoji_grid;
mod forms;
mod list;
mod quicklink;
mod hotkeys;
mod onboarding;
mod settings;

pub(crate) use hotkeys::{spec_from_press, spec_label};
#[cfg(test)]
pub(crate) use hotkeys::spec_keys;
pub(crate) use onboarding::{Practice, LAST_STEP, ONBOARDING_SIZE, PERMISSIONS_STEP};
pub(crate) use settings::{SETTINGS_SIZE, TABS};
pub(crate) const TAB_COUNT: usize = TABS.len();

use crate::ui::components::*;
use crate::ui::motion;
use crate::ui::theme::*;
use crate::{title_case, Act, App, Item, Section, View};
use eframe::egui::{self, pos2, vec2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, UiBuilder};

/// Emoji per row in the emoji grid.
pub const EMOJI_COLS: usize = 12;
/// The launcher grows with its content between these heights, then scrolls.
const MIN_H: f32 = 300.0;
const MAX_H: f32 = 580.0;

/// "3 results", "1 action".
fn plural(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

/// The short form of an action for the footer: "Paste to Active App" → "Paste", "Open Command" → "Open".
pub(crate) fn footer_label(action: &str) -> String {
    let mut s = action;
    for tail in [" to Active App", " to Clipboard", " Command", " Application", " Emoji", " Snippet", " Quicklink", " Note", " Layout", " Answer"] {
        if let Some(t) = s.strip_suffix(tail) {
            s = t;
            break;
        }
    }
    s.to_string()
}

/// The module an item belongs to, for its scope token.
pub(crate) fn item_module(it: &Item) -> Module {
    match &it.act {
        Act::Clip(_) => Module::Clipboard,
        Act::Emoji(_) => Module::Emoji,
        Act::Note(_) | Act::CreateNote => Module::Notes,
        Act::Snippet(_) => Module::Snippets,
        Act::Quicklink(..) => Module::Quicklinks,
        Act::Win(_) => Module::Windows,
        Act::Calc(_) => Module::Calc,
        Act::Suggest(_) | Act::Settings | Act::Update => Module::Files,
        Act::Go(v) => view_module(v).unwrap_or(Module::Files),
        Act::App(_) | Act::File(_) => Module::Files,
    }
}

fn view_module(v: &View) -> Option<Module> {
    Some(match v {
        View::Root => return None,
        View::Files => Module::Files,
        View::Emoji => Module::Emoji,
        View::Clipboard => Module::Clipboard,
        View::Notes | View::NoteEdit(_) => Module::Notes,
        View::Snippets | View::CreateSnippet => Module::Snippets,
        View::Quicklinks | View::CreateQuicklink | View::QuicklinkArg(_) => Module::Quicklinks,
        View::Windows => Module::Windows,
    })
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n - 1).collect::<String>() + "…"
    }
}

impl App {
    /// Label on the scope token for the current view.
    fn scope_label(&self) -> String {
        match &self.view {
            View::Root => String::new(),
            View::Files => "Files".into(),
            View::Emoji => "Emoji".into(),
            View::Clipboard => "Clipboard".into(),
            View::Notes => "Notes".into(),
            View::NoteEdit(_) => "Note".into(),
            View::Snippets => "Snippets".into(),
            View::CreateSnippet if self.form.editing.is_some() => "Edit Snippet".into(),
            View::CreateSnippet => "New Snippet".into(),
            View::Quicklinks => "Quicklinks".into(),
            View::CreateQuicklink if self.form.editing.is_some() => "Edit Quicklink".into(),
            View::CreateQuicklink => "New Quicklink".into(),
            View::QuicklinkArg(id) => self.data.quicklinks.iter().find(|l| &l.id == id).map(|l| l.name.clone()).unwrap_or_default(),
            View::Windows => "Windows".into(),
        }
    }

    fn placeholder(&self) -> String {
        match &self.view {
            View::Root => "Search apps, commands and files".into(),
            View::Files if !*self.files.done.read().unwrap() => format!("Indexing… {} files so far", crate::calc::fmt_num(self.files.count() as f64)),
            View::Files => format!("Search {} files by name", crate::calc::fmt_num(self.files.count() as f64)),
            View::Emoji => format!("Search {} emoji and symbols", self.drawable_emoji.len()),
            View::Clipboard => format!("Filter {} entries", self.data.clipboard.len()),
            View::Notes => format!("Filter {} notes", self.data.notes.len()),
            View::Snippets => "Filter by name or keyword".into(),
            View::Quicklinks => "Filter quicklinks".into(),
            View::Windows => format!("Filter {} layouts", self.win_cmds.len()),
            _ => String::new(),
        }
    }

    /// Asks the OS for the height this screen needs, so the window hugs its content.
    pub(crate) fn fit_height(&mut self, ctx: &egui::Context, sections: &[Section], selected: Option<&Item>) {
        let body = match &self.view {
            View::Emoji => 374.0,
            View::NoteEdit(_) => 460.0,
            View::CreateSnippet | View::CreateQuicklink => self.form_height(),
            View::QuicklinkArg(_) => self.quicklink_arg_height(),
            _ if self.actions_open => selected.map(|it| self.actions_height(it)).unwrap_or(200.0),
            _ => self.list_height(sections),
        };
        let h = (HEADER_H + body + FOOTER_H).clamp(MIN_H, MAX_H).round();
        if (h - self.last_h).abs() > 0.5 {
            // macOS resizes from the bottom-left corner; pin the top edge so the search line never moves
            let top_left = ctx.input(|i| i.viewport().outer_rect.map(|r| r.min));
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(WIN_W, h)));
            if let Some(pos) = top_left {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }
            self.last_h = h;
        }
    }

    pub(crate) fn draw(
        &mut self,
        ctx: &egui::Context,
        sections: &[Section],
        emoji_list: &[(&'static str, &'static str, &'static str)],
        selected: Option<&Item>,
    ) {
        // fades are tracked every frame so they run each time their screen opens
        let actions_t = motion::fade(ctx, Id::new("actions"), self.actions_open, motion::PANEL);
        motion::fade(ctx, Id::new("expansion"), self.expanded && !self.actions_open, motion::PANEL);
        if let Some(panel) = self.panel {
            // a new tab or step fades in; onboarding steps also slide in from the side they come from
            let now = ctx.input(|i| i.time);
            if self.page_seen != Some(panel) {
                self.page_dir = match (self.page_seen, panel) {
                    (Some(crate::Panel::Onboarding(a)), crate::Panel::Onboarding(b)) if b < a => -1.0,
                    (Some(crate::Panel::Onboarding(_)), crate::Panel::Onboarding(_)) => 1.0,
                    _ => 0.0,
                };
                self.page_seen = Some(panel);
                self.page_since = now;
                self.kb_focus = None;
            }
            let t = motion::since(ctx, self.page_since, motion::PAGE);
            let shift = motion::travel(t, 14.0) * self.page_dir;
            crate::ui::kbnav::begin(self.kb_focus, self.kb_action.take(), std::mem::take(&mut self.kb_moved));
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                let full = ui.max_rect();
                ui.painter().rect_filled(full, CornerRadius::ZERO, BG);
                match panel {
                    crate::Panel::Settings(tab) => self.draw_settings(ui, full, tab, t),
                    crate::Panel::Onboarding(step) => self.draw_onboarding(ui, full, step, t, shift),
                }
                self.draw_panel_toast(ui.painter(), full);
            });
            self.kb_rows = crate::ui::kbnav::end();
            if self.kb_focus.is_some_and(|f| f >= self.kb_rows) {
                self.kb_focus = self.kb_rows.checked_sub(1);
            }
            return;
        }
        self.page_seen = None;
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let full = ui.max_rect();
            let p = ui.painter().clone();
            p.rect_filled(full, CornerRadius::same(WIN_RADIUS), BG);
            let header = Rect::from_min_size(full.min, vec2(full.width(), HEADER_H));
            let footer = Rect::from_min_max(pos2(full.left(), full.bottom() - FOOTER_H), full.max);
            let body = Rect::from_min_max(pos2(full.left(), header.bottom()), pos2(full.right(), footer.top()));

            // the window can be dragged by its footer
            let drag = ui.interact(footer, Id::new("drag_footer"), Sense::click_and_drag());
            if drag.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            // results, not counting the "Use … with" fallbacks
            let results = sections.iter().filter(|s| !s.title.starts_with("Use “")).map(|s| s.items.len()).sum();
            self.draw_header(ui, header, selected, results);
            match self.view.clone() {
                View::Emoji => self.draw_emoji(ui, body, emoji_list),
                View::NoteEdit(id) => self.draw_note_editor(ui, body, &id),
                View::CreateSnippet | View::CreateQuicklink => self.draw_form(ui, body),
                View::QuicklinkArg(id) => self.draw_quicklink_arg(ui, body, &id),
                _ if self.actions_open => {
                    if let Some(it) = selected {
                        // ⌘K rises 6 pt into place as it fades in
                        let mut ui = ui.new_child(UiBuilder::new().max_rect(body));
                        ui.multiply_opacity(actions_t);
                        let b = body.translate(vec2(0.0, motion::travel(actions_t, 6.0)));
                        self.draw_actions(&mut ui, b, it);
                    }
                }
                _ => self.draw_list(ui, body, sections, selected),
            }
            self.draw_footer(&p, footer, selected);
            p.rect_stroke(full, CornerRadius::same(WIN_RADIUS), Stroke::new(1.0, EDGE), StrokeKind::Inside);
            // the line's field names itself and hands VoiceOver the selected row
            let (field, name) = if self.actions_open { ("action-filter", "Filter actions") } else { ("search", "Search apps, commands and files") };
            let active = self.a11y_active.take();
            crate::ui::a11y::search(ctx, Id::new(field), name, active);
        });
    }

    fn draw_header(&mut self, ui: &mut egui::Ui, rect: Rect, selected: Option<&Item>, results: usize) {
        if self.actions_open {
            if let Some(it) = selected {
                let label = short(&it.title, 28);
                let n = self.filtered_actions(it).len();
                let count = plural(n, "action");
                let resp = search_line(
                    ui,
                    Id::new("action-filter"),
                    rect,
                    Some(Scope { module: item_module(it), label: &label }),
                    &mut self.action_query,
                    "Filter actions",
                    Some((&count, &[])),
                );
                if self.focus_search || !resp.has_focus() {
                    resp.request_focus();
                    self.focus_search = false;
                }
                if resp.changed() {
                    self.action_sel = 0;
                }
            }
            return;
        }
        let label = self.scope_label();
        let module = view_module(&self.view);
        let scope = module.map(|m| Scope { module: m, label: &label });
        match self.view.clone() {
            View::NoteEdit(_) | View::CreateSnippet | View::CreateQuicklink => {
                // forms: the token names what is being edited; the fields are in the body
                let right = match self.view {
                    View::CreateSnippet => format!("{} / 65,536", self.form.text.chars().count()),
                    View::NoteEdit(_) => "Markdown".into(),
                    _ => String::new(),
                };
                if let Some(s) = scope {
                    paint_title_line(ui.painter(), rect, &s, &right);
                }
            }
            View::QuicklinkArg(id) => {
                let arg = self
                    .data
                    .quicklinks
                    .iter()
                    .find(|l| l.id == id)
                    .and_then(|l| crate::store::quicklink_argument(&l.link))
                    .unwrap_or_else(|| "query".into());
                let resp = search_line(ui, Id::new("arg"), rect, scope, &mut self.arg, &arg, None);
                if self.focus_search || !resp.has_focus() {
                    resp.request_focus();
                    self.focus_search = false;
                }
            }
            _ => {
                let ph = self.placeholder();
                let count = plural(results, "result");
                let hint: Option<(&str, &[&str])> = if self.view == View::Root && !self.query.trim().is_empty() {
                    Some((&count, &[]))
                } else if self.view == View::Root {
                    Some(("Scope", &["⇥"]))
                } else if self.view == View::Emoji {
                    Some(("Category", &["⌥", "1–9"]))
                } else if matches!(self.view, View::Snippets | View::Quicklinks) {
                    Some(("New", &["⌘", "N"]))
                } else if View::expands(&self.view) {
                    Some((if self.expanded { "Collapse" } else { "Expand" }, &["space"]))
                } else {
                    None
                };
                let before = self.query.clone();
                let resp = search_line(ui, Id::new("search"), rect, scope, &mut self.query, &ph, hint);
                if self.focus_search || !resp.has_focus() {
                    resp.request_focus();
                    self.focus_search = false;
                }
                if self.query != before {
                    self.sel = 0;
                }
            }
        }
    }

    /// A short confirmation pill near the bottom of Settings.
    fn draw_panel_toast(&self, p: &egui::Painter, full: Rect) {
        let Some((msg, ok, at)) = self.toast.as_ref() else { return };
        let age = at.elapsed().as_secs_f32();
        let a = motion::toast_alpha(age);
        if a <= 0.0 {
            return;
        }
        if a < 1.0 {
            p.ctx().request_repaint();
        }
        let mut p = p.clone();
        p.multiply_opacity(a);
        let p = &p;
        let g = p.layout_no_wrap(msg.clone(), font(12.5, Weight::Regular), TEXT);
        let w = g.size().x + 40.0;
        let rise = motion::travel((age / motion::TOAST_IN).min(1.0), 8.0);
        let r = Rect::from_center_size(pos2(full.center().x, full.bottom() - 90.0 + rise), vec2(w, 30.0));
        p.rect_filled(r, CornerRadius::same(15), RAISED);
        p.rect_stroke(r, CornerRadius::same(15), Stroke::new(1.0, EDGE), StrokeKind::Inside);
        p.circle_filled(pos2(r.left() + 15.0, r.center().y), 3.0, if *ok { ACCENT } else { ERROR });
        p.galley(pos2(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, TEXT);
    }

    fn draw_footer(&self, p: &egui::Painter, rect: Rect, selected: Option<&Item>) {
        // a toast fades in over the footer's context line, then the context fades back
        let age = self.toast.as_ref().map(|t| t.2.elapsed().as_secs_f32()).unwrap_or(f32::MAX);
        let toast = self.toast.as_ref().filter(|_| age < motion::TOAST_LIFE).cloned();
        let left_alpha = if toast.is_some() {
            motion::toast_alpha(age)
        } else {
            ((age - motion::TOAST_LIFE) / motion::TOAST_IN).clamp(0.0, 1.0)
        };
        if left_alpha < 1.0 {
            p.ctx().request_repaint();
        }
        // the footer's left is the app's name; Emoji names the selected one and its code point there
        let context = match (&self.view, selected) {
            (View::Emoji, Some(it)) if !self.actions_open => {
                let code = match &it.act {
                    Act::Emoji(e) => e.chars().filter(|c| *c != '\u{fe0f}').map(|c| format!("U+{:04X}", c as u32)).collect::<Vec<_>>().join(" "),
                    _ => String::new(),
                };
                format!("{}   {code}", title_case(&it.title))
            }
            _ => "Wispbar".to_string(),
        };
        let left = match &toast {
            Some((msg, true, _)) => FooterLeft::Toast(msg),
            Some((msg, false, _)) => FooterLeft::Error(msg),
            None => FooterLeft::Text(&context),
        };
        let mut hints: Vec<(String, Vec<&str>)> = vec![];
        match &self.view {
            View::NoteEdit(_) => hints.push(("Done".into(), vec!["esc"])),
            View::CreateSnippet | View::CreateQuicklink => {
                hints.push(("Save".into(), vec!["⌘", "↵"]));
                hints.push(("Next field".into(), vec!["⇥"]));
                hints.push(("Discard".into(), vec!["esc"]));
            }
            _ if self.actions_open => {
                hints.push(("Run".into(), vec!["↵"]));
                hints.push(("Back to results".into(), vec!["esc"]));
            }
            _ => {
                if let Some(it) = selected {
                    let acts = self.actions_for(it);
                    if let Some(a) = acts.first() {
                        let label = match &it.act {
                            Act::Calc(_) => format!("Copy {}", it.subtitle),
                            _ => footer_label(a.0),
                        };
                        hints.push((label, vec!["↵"]));
                    }
                    if self.view != View::Root {
                        if let Some(a) = acts.iter().find(|a| a.1 == "⌘↵") {
                            hints.push((footer_label(a.0), vec!["⌘", "↵"]));
                        }
                    }
                    if self.view == View::Notes {
                        hints.push(("New Note".into(), vec!["⌘", "N"]));
                    }
                    if matches!(it.act, Act::Suggest(_)) {
                        hints.push(("Use it".into(), vec!["⇥"]));
                    } else {
                        hints.push(("Actions".into(), vec!["⌘", "K"]));
                    }
                    if let Act::Go(v) = &it.act {
                        if view_module(v).is_some() {
                            hints.push(("Scope to module".into(), vec!["⇥"]));
                        }
                    }
                    if matches!(it.act, Act::Win(_)) {
                        hints.push(("Record shortcut".into(), vec!["⌘", "R"]));
                    }
                }
            }
        }
        if !self.data.prefs.show_hints {
            hints.truncate(1);
        }
        let refs: Vec<(&str, &[&str])> = hints.iter().map(|(l, k)| (l.as_str(), k.as_slice())).collect();
        paint_footer_faded(p, rect, left, &refs, left_alpha);
    }
}
