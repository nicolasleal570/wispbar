//! Stand-ins for non-macOS builds: the launcher behaves like a normal window.

use super::Signal;
use eframe::egui;
use std::sync::mpsc::{Receiver, Sender};

pub struct Hotkeys {
    pub report: String,
}

impl Hotkeys {
    pub fn start(_ctx: egui::Context, _tx: Sender<Signal>) -> Option<Hotkeys> {
        None
    }
}

pub fn configure_window() -> bool {
    true
}

pub fn hide() {}

pub fn show() {}

pub fn is_active() -> bool {
    true
}

pub fn watch_pasteboard(ctx: egui::Context) -> Receiver<String> {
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
