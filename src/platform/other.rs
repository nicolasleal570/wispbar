//! Stand-ins for non-macOS builds: the launcher behaves like a normal window.

use super::{HotkeyAction, Signal};
use eframe::egui;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

pub struct Hotkeys;

impl Hotkeys {
    pub fn start(_ctx: egui::Context, _tx: Sender<Signal>) -> Option<Hotkeys> {
        None
    }
    pub fn suspend(&self) {}
    pub fn apply(&self, _bindings: &[(String, HotkeyAction)]) -> (String, Vec<String>) {
        (String::new(), vec![])
    }
}

pub fn set_panel_open(_open: bool) {}
pub fn set_upper_third(_upper: bool) {}
pub fn set_floating(_floating: bool) {}
pub fn center_window() {}
pub fn set_panel_chrome(_panel: bool) {}
pub fn set_signal_sender(_tx: Sender<Signal>, _ctx: egui::Context) {}
pub fn set_menu_bar(_show: bool, _toggle: Option<&str>) {}
pub fn reduce_motion() -> bool {
    false
}
pub fn accessibility_allowed() -> bool {
    false
}
pub fn spotlight_uses_cmd_space() -> Option<bool> {
    None
}
pub const ACCESSIBILITY_SETTINGS: &str = "";
pub const FILES_SETTINGS: &str = "";
pub const KEYBOARD_SHORTCUTS_SETTINGS: &str = "";
pub fn open_at_login() -> bool {
    false
}
pub fn set_open_at_login(_on: bool) -> Result<(), String> {
    Err("Only on macOS".into())
}

pub fn configure_window() -> bool {
    true
}

pub fn hide() {}

pub fn show() {}

pub fn is_active() -> bool {
    true
}

pub fn watch_pasteboard(ctx: egui::Context, _skip_private: Arc<AtomicBool>) -> Receiver<String> {
    crate::system::watch_clipboard(ctx)
}

/// Emoji come from egui's own font here, so only those it can draw are listed.
pub const NATIVE_EMOJI: bool = false;

pub fn file_icon(_path: &std::path::Path, _px: u32) -> Option<Vec<u8>> {
    None
}

pub fn emoji_image(_e: &str, _px: u32) -> Option<Vec<u8>> {
    None
}

pub fn app_behind() -> Result<(i32, String), String> {
    Err("Window management works on macOS".into())
}

pub struct AxWindow;

impl AxWindow {
    pub fn of(_pid: i32) -> Result<AxWindow, String> {
        Err("Window management works on macOS".into())
    }
    pub fn frame(&self) -> Result<(f64, f64, f64, f64), String> {
        Err("Window management works on macOS".into())
    }
    pub fn set_frame(&self, _f: (f64, f64, f64, f64)) -> Result<(), String> {
        Err("Window management works on macOS".into())
    }
}

pub fn screen_areas() -> Vec<(f64, f64, f64, f64)> {
    vec![]
}

pub fn paste_in_app_behind() -> Result<(), String> {
    Err("Pasting works on macOS".into())
}

pub fn another_instance_running() -> bool {
    false
}
