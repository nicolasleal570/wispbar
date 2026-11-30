//! Settings and onboarding: the launcher window turns into a normal titled window while one is open.

use crate::screens::{spec_from_press, spec_label, ONBOARDING_SIZE, SETTINGS_SIZE, TAB_COUNT};
use crate::ui::theme::*;
use crate::{platform, App, Panel};
use eframe::egui::{self, vec2, Key, Modifiers};
use std::time::{Duration, Instant};

impl App {
    pub(crate) fn enter_panel(&mut self, p: Panel) {
        let was_open = self.panel.is_some();
        self.panel = Some(p);
        self.actions_open = false;
        self.recording = None;
        self.confirm_clear = false;
        if let Panel::Settings(_) = p {
            self.rem_buf = trim_num(self.data.prefs.rem_px);
            self.hours_buf = trim_num(self.data.prefs.work_hours);
        }
        self.status.checked = None;
        if was_open {
            return;
        }
        let (title, size) = match p {
            Panel::Settings(_) => ("Wispbar Settings", SETTINGS_SIZE),
            Panel::Onboarding(_) => ("Welcome to Wispbar", ONBOARDING_SIZE),
        };
        platform::set_panel_open(true);
        platform::set_floating(false);
        platform::set_panel_chrome(true);
        let ctx = self.ctx.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.into()));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(size[0], size[1])));
        if self.shot.is_none() {
            platform::show();
        }
        self.center_in = 3;
    }

    /// Back to the plain launcher; `show` keeps it on screen, otherwise it hides.
    pub(crate) fn leave_panel(&mut self, show: bool) {
        if self.panel.take().is_none() {
            return;
        }
        self.recording = None;
        self.apply_hotkeys();
        self.save();
        let ctx = self.ctx.clone();
        ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Title("Wispbar".into()));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(WIN_W, WIN_H)));
        platform::set_panel_open(false);
        platform::set_floating(true);
        platform::set_panel_chrome(false);
        self.last_h = WIN_H;
        self.reset_to_root();
        if show {
            platform::show();
            self.focus_search = true;
        } else {
            self.hide_window();
        }
        self.was_focused = None;
    }

    pub(crate) fn finish_onboarding(&mut self) {
        self.data.onboarded = true;
        self.dirty = true;
        self.start_file_index();
        self.leave_panel(true);
    }

    /// Spotlight and login state can change in System Settings while ours is open.
    pub(crate) fn refresh_status(&mut self) {
        if self.status.checked.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) {
            return;
        }
        self.status.spotlight = platform::spotlight_uses_cmd_space();
        self.status.login = platform::open_at_login();
        // once macOS has answered (here: no), reading again never re-prompts, so the row can follow
        // the switch in System Settings › Files & Folders
        if self.status.folders == Some(false) {
            self.status.folders = Some(platform::folders_readable());
            if self.status.folders == Some(true) {
                self.start_file_index();
            }
        }
        // a shortcut another app held (Spotlight's ⌘Space) is taken as soon as it's switched off there
        if !self.refused.is_empty() && self.recording.is_none() {
            self.apply_hotkeys();
        }
        self.status.checked = Some(Instant::now());
        self.ctx.request_repaint_after(Duration::from_millis(1600));
    }

    /// Recording a shortcut: no other shortcut may fire meanwhile.
    pub(crate) fn start_recording(&mut self, id: &str) {
        if let Some(h) = &self.hotkeys {
            h.suspend();
        }
        self.recording = Some(id.to_string());
        self.shortcut_note = None;
    }

    fn stop_recording(&mut self) {
        self.recording = None;
        self.apply_hotkeys();
    }

    /// Takes the next key press as the new shortcut. Esc cancels, ⌫ clears.
    fn capture_recording(&mut self, ctx: &egui::Context) {
        let Some(id) = self.recording.clone() else { return };
        let presses: Vec<(Key, Modifiers)> = ctx.input_mut(|i| {
            let mut out = vec![];
            let held = i.modifiers;
            i.events.retain(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    out.push((*key, *modifiers));
                    false
                }
                // egui turns ⌘C / ⌘X / ⌘V (with any extra modifiers) into clipboard events
                egui::Event::Copy => {
                    out.push((Key::C, held));
                    false
                }
                egui::Event::Cut => {
                    out.push((Key::X, held));
                    false
                }
                egui::Event::Paste(_) => {
                    out.push((Key::V, held));
                    false
                }
                egui::Event::Text(_) => false,
                _ => true,
            });
            out
        });
        for (key, mods) in presses {
            if mods.is_none() && key == Key::Escape {
                self.stop_recording();
                return;
            }
            if mods.is_none() && (key == Key::Backspace || key == Key::Delete) {
                if id == "toggle" {
                    self.shortcut_note = Some("Wispbar needs a shortcut to open.".into());
                } else {
                    self.data.hotkeys.remove(&id);
                    self.dirty = true;
                }
                self.stop_recording();
                return;
            }
            let Some(spec) = spec_from_press(key, mods) else {
                if !matches!(key, Key::Enter | Key::Tab) || mods.any() {
                    self.shortcut_note = Some("Hold ⌘, ⌥ or ⌃ while you press the key, so typing never triggers it.".into());
                }
                continue;
            };
            let taken: Vec<String> = self.data.hotkeys.iter().filter(|(k, v)| **v == spec && **k != id).map(|(k, _)| k.clone()).collect();
            if let Some(other) = taken.first() {
                if other == "toggle" {
                    self.shortcut_note = Some(format!("{} opens Wispbar. Pick another.", spec_label(&spec)));
                    continue;
                }
                // another command has it: ask in place, Replace (↵) or Cancel (esc)
                self.conflict = Some((id.clone(), spec, other.clone()));
                self.stop_recording();
                return;
            }
            self.data.hotkeys.insert(id.clone(), spec.clone());
            self.dirty = true;
            self.stop_recording();
            return;
        }
    }

    /// Replace: the shortcut moves to the command being recorded. Cancel: nothing changes.
    pub(crate) fn resolve_conflict(&mut self, replace: bool) {
        let Some((id, spec, other)) = self.conflict.take() else { return };
        if replace {
            self.data.hotkeys.remove(&other);
            self.data.hotkeys.insert(id.clone(), spec.clone());
            self.dirty = true;
            self.apply_hotkeys();
            let msg = format!("{} moved to {}", spec_label(&spec), self.command_name(&id));
            self.toast(msg, true);
        }
    }

    pub(crate) fn command_name(&self, id: &str) -> String {
        if id == "toggle" {
            return "Open Wispbar".into();
        }
        if let Some(k) = id.strip_prefix("window.") {
            if let Some(c) = self.win_cmds.iter().find(|c| c.key == k) {
                return c.title.to_string();
            }
        }
        crate::core_commands().into_iter().find(|c| c.id == id).map(|c| c.title).unwrap_or_else(|| id.to_string())
    }

    /// Per-frame work while a panel is open.
    pub(crate) fn panel_frame(&mut self, ctx: &egui::Context) {
        if self.center_in > 0 {
            self.center_in -= 1;
            if self.center_in == 0 {
                // again once the title bar exists: changing the window style can reset it
                platform::set_panel_chrome(true);
                platform::center_window();
            }
            ctx.request_repaint();
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.quitting {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if matches!(self.panel, Some(Panel::Onboarding(_))) {
                    self.data.onboarded = true;
                    self.dirty = true;
                    self.start_file_index();
                }
                self.leave_panel(false);
                return;
            }
        }
        self.refresh_status();
        if self.conflict.is_some() {
            let consume = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            if consume(Key::Enter) {
                self.resolve_conflict(true);
            } else if consume(Key::Escape) {
                self.resolve_conflict(false);
            }
            return;
        }
        if self.recording.is_some() {
            self.capture_recording(ctx);
            return;
        }
        self.panel_keys(ctx);
    }

    fn panel_keys(&mut self, ctx: &egui::Context) {
        let consume = |k: Key, m: Modifiers| ctx.input_mut(|i| i.consume_key(m, k));
        if consume(Key::Q, Modifiers::COMMAND) {
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let editing = ctx.memory(|m| m.focused().is_some());
        // rows: ↑↓ or ⌃J/⌃K move, Space (↵ in Settings) works the row, ←→ step a choice, ⌘R records, A edits an alias
        let rows_here = match self.panel {
            Some(Panel::Settings(_)) => true,
            Some(Panel::Onboarding(s)) => s == 3 || s == 4,
            None => false,
        };
        if rows_here && self.kb_rows > 0 {
            use crate::ui::kbnav::Nav;
            if crate::nav_down(ctx) {
                self.kb_focus = Some(self.kb_focus.map_or(0, |f| (f + 1).min(self.kb_rows - 1)));
                self.kb_moved = true;
                ctx.memory_mut(|m| m.stop_text_input());
            } else if crate::nav_up(ctx) {
                self.kb_focus = Some(self.kb_focus.map_or(0, |f| f.saturating_sub(1)));
                self.kb_moved = true;
                ctx.memory_mut(|m| m.stop_text_input());
            } else if self.kb_focus.is_some() && !editing {
                let settings = matches!(self.panel, Some(Panel::Settings(_)));
                if consume(Key::Space, Modifiers::NONE) || (settings && consume(Key::Enter, Modifiers::NONE)) {
                    self.kb_action = Some(Nav::Activate);
                } else if consume(Key::ArrowRight, Modifiers::NONE) {
                    self.kb_action = Some(Nav::Next);
                } else if consume(Key::ArrowLeft, Modifiers::NONE) {
                    self.kb_action = Some(Nav::Prev);
                } else if consume(Key::R, Modifiers::COMMAND) {
                    self.kb_action = Some(Nav::Record);
                } else if consume(Key::A, Modifiers::NONE) {
                    self.kb_action = Some(Nav::Alias);
                    // the letter that asked for the field isn't typed into it
                    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
                }
                if self.kb_action.is_some() {
                    ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == " ")));
                }
            }
        }
        match self.panel {
            Some(Panel::Settings(tab)) => {
                if consume(Key::W, Modifiers::COMMAND) || (!editing && consume(Key::Escape, Modifiers::NONE)) {
                    self.leave_panel(true);
                    return;
                }
                if editing && consume(Key::Escape, Modifiers::NONE) {
                    ctx.memory_mut(|m| m.stop_text_input());
                }
                let nums = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
                for (i, k) in nums.iter().enumerate().take(TAB_COUNT) {
                    if consume(*k, Modifiers::COMMAND) {
                        self.enter_panel(Panel::Settings(i));
                    }
                }
                if consume(Key::OpenBracket, Modifiers::COMMAND) && tab > 0 {
                    self.enter_panel(Panel::Settings(tab - 1));
                }
                if consume(Key::CloseBracket, Modifiers::COMMAND) && tab + 1 < TAB_COUNT {
                    self.enter_panel(Panel::Settings(tab + 1));
                }
            }
            Some(Panel::Onboarding(step)) => {
                if step == 2 {
                    self.practice_keys(ctx);
                }
                if step == 1 && consume(Key::R, Modifiers::COMMAND) {
                    self.start_recording("toggle");
                    return;
                }
                if consume(Key::OpenBracket, Modifiers::COMMAND) && step > 0 {
                    self.panel = Some(Panel::Onboarding(step - 1));
                }
                let blocked = step == crate::screens::PERMISSIONS_STEP && !self.permissions_ok();
                if (consume(Key::Enter, Modifiers::NONE) || consume(Key::CloseBracket, Modifiers::COMMAND)) && !editing && !blocked {
                    if step >= crate::screens::LAST_STEP {
                        self.finish_onboarding();
                    } else {
                        self.panel = Some(Panel::Onboarding(step + 1));
                    }
                }
            }
            None => {}
        }
    }

    /// The practice line on step 2 behaves like the real one, minus running anything.
    fn practice_keys(&mut self, ctx: &egui::Context) {
        let consume = |k: Key, m: Modifiers| ctx.input_mut(|i| i.consume_key(m, k));
        let pr = &mut self.practice;
        let rows = pr.rows().len();
        if !pr.actions {
            if crate::nav_down(ctx) {
                if rows > 0 {
                    pr.sel = (pr.sel + 1).min(rows - 1);
                }
                pr.done[1] = true;
            }
            if crate::nav_up(ctx) {
                pr.sel = pr.sel.saturating_sub(1);
                pr.done[1] = true;
            }
        } else {
            // the action list moves too
            let _ = crate::nav_down(ctx) || crate::nav_up(ctx);
        }
        if consume(Key::Tab, Modifiers::NONE) && pr.scope.is_none() && !pr.actions {
            if let Some(r) = pr.rows().get(pr.sel.min(rows.saturating_sub(1))) {
                pr.scope = Some(r.0);
                pr.text.clear();
                pr.sel = 0;
                pr.done[2] = true;
            }
        }
        if consume(Key::K, Modifiers::COMMAND) && rows > 0 {
            pr.actions = !pr.actions;
            pr.done[3] |= pr.actions;
        }
        if consume(Key::Escape, Modifiers::NONE) {
            if pr.actions {
                pr.actions = false;
                pr.done[4] = true;
            } else if pr.scope.is_some() {
                pr.scope = None;
                pr.text.clear();
                pr.sel = 0;
                pr.done[4] = true;
            } else {
                pr.text.clear();
            }
        }
        if !pr.actions && consume(Key::Backspace, Modifiers::NONE) {
            pr.text.pop();
            pr.sel = 0;
        }
        let typed: String = ctx.input(|i| i.events.iter().filter_map(|e| if let egui::Event::Text(t) = e { Some(t.clone()) } else { None }).collect());
        if !typed.is_empty() && !pr.actions {
            pr.text.push_str(&typed);
            pr.text = pr.text.chars().rev().take(24).collect::<Vec<_>>().into_iter().rev().collect();
            pr.sel = 0;
            pr.done[0] = true;
        }
    }
}

fn trim_num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}
