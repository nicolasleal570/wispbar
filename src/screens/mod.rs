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
use crate::ui::theme::*;
use crate::{title_case, Act, App, Item, Section, View};
use eframe::egui::{self, pos2, vec2, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind};

/// Emoji per row in the emoji grid.
pub const EMOJI_COLS: usize = 12;
/// The launcher grows with its content between these heights, then scrolls.
const MIN_H: f32 = 300.0;
const MAX_H: f32 = 580.0;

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
        Act::Suggest(_) | Act::Settings => Module::Files,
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
        if let Some(panel) = self.panel {
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
                let full = ui.max_rect();
                ui.painter().rect_filled(full, CornerRadius::ZERO, BG);
                match panel {
                    crate::Panel::Settings(tab) => self.draw_settings(ui, full, tab),
                    crate::Panel::Onboarding(step) => self.draw_onboarding(ui, full, step),
                }
                self.draw_panel_toast(ui.painter(), full);
            });
            return;
        }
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

            self.draw_header(ui, header, selected);
            match self.view.clone() {
                View::Emoji => self.draw_emoji(ui, body, emoji_list),
                View::NoteEdit(id) => self.draw_note_editor(ui, body, &id),
                View::CreateSnippet | View::CreateQuicklink => self.draw_form(ui, body),
                View::QuicklinkArg(id) => self.draw_quicklink_arg(ui, body, &id),
                _ if self.actions_open => {
                    if let Some(it) = selected {
                        self.draw_actions(ui, body, it);
                    }
                }
                _ => self.draw_list(ui, body, sections, selected),
            }
            self.draw_footer(&p, footer, selected);
            p.rect_stroke(full, CornerRadius::same(WIN_RADIUS), Stroke::new(1.0, EDGE), StrokeKind::Inside);
        });
    }

    fn draw_header(&mut self, ui: &mut egui::Ui, rect: Rect, selected: Option<&Item>) {
        if self.actions_open {
            if let Some(it) = selected {
                let label = short(&it.title, 28);
                let resp = search_line(
                    ui,
                    Id::new("action-filter"),
                    rect,
                    Some(Scope { module: item_module(it), label: &label }),
                    &mut self.action_query,
                    "Filter actions",
                    None,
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
                let hint: Option<(&str, &[&str])> = if self.view == View::Root {
                    Some(("Scope", &["⇥"]))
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
        let Some((msg, ok, at)) = self.toast.as_ref().filter(|t| t.2.elapsed() < std::time::Duration::from_millis(2600)) else { return };
        let _ = at;
        let g = p.layout_no_wrap(msg.clone(), font(12.5, Weight::Regular), TEXT);
        let w = g.size().x + 40.0;
        let r = Rect::from_center_size(pos2(full.center().x, full.bottom() - 90.0), vec2(w, 30.0));
        p.rect_filled(r, CornerRadius::same(15), RAISED);
        p.rect_stroke(r, CornerRadius::same(15), Stroke::new(1.0, EDGE), StrokeKind::Inside);
        p.circle_filled(pos2(r.left() + 15.0, r.center().y), 3.0, if *ok { ACCENT } else { ERROR });
        p.galley(pos2(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, TEXT);
    }

    fn draw_footer(&self, p: &egui::Painter, rect: Rect, selected: Option<&Item>) {
        let toast = self.toast.as_ref().filter(|t| t.2.elapsed() < std::time::Duration::from_millis(2600)).cloned();
        let context = match (&self.view, selected) {
            _ if self.actions_open => "Actions".to_string(),
            (View::Root, _) => "Wispbar".to_string(),
            (View::Emoji, Some(it)) => title_case(&it.title),
            (View::Clipboard, _) => format!("{} entries", self.data.clipboard.len()),
            (v, _) => v.title().to_string(),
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
                hints.push(("Back".into(), vec!["esc"]));
            }
            _ => {
                if let Some(it) = selected {
                    let acts = self.actions_for(it);
                    if let Some(a) = acts.first() {
                        hints.push((a.0.to_string(), vec!["↵"]));
                    }
                    if self.view != View::Root {
                        if let Some(a) = acts.iter().find(|a| a.1 == "⌘↵") {
                            hints.push((a.0.to_string(), vec!["⌘", "↵"]));
                        }
                    }
                    if matches!(it.act, Act::Suggest(_)) {
                        hints.push(("Use it".into(), vec!["⇥"]));
                    } else {
                        hints.push(("Actions".into(), vec!["⌘", "K"]));
                    }
                }
            }
        }
        if !self.data.prefs.show_hints {
            hints.truncate(1);
        }
        let refs: Vec<(&str, &[&str])> = hints.iter().map(|(l, k)| (l.as_str(), k.as_slice())).collect();
        paint_footer(p, rect, left, &refs);
    }
}
