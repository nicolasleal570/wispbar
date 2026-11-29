//! macOS: the launcher is an accessory app (no Dock icon) whose one window floats over every space,
//! full-screen apps included. ⌘Space shows and hides it from anywhere; it hides itself instead of
//! quitting. The pasteboard is read directly so private copies can be skipped.

use super::{HotkeyAction, Signal, PRIVATE_TYPES};
use eframe::egui;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use objc2::rc::autoreleasepool;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSFloatingWindowLevel, NSPasteboard, NSPasteboardTypeString,
    NSWindowCollectionBehavior,
};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::Duration;

/// Keeps the system-wide hotkeys registered for as long as it lives.
pub struct Hotkeys {
    _manager: GlobalHotKeyManager,
    /// One line for the terminal: which hotkeys were registered.
    pub report: String,
}

impl Hotkeys {
    /// Registers ⌘Space (show/hide), ⌥⌘V (clipboard) and ⌃⌘Space (emoji). Must run on the main thread.
    pub fn start(ctx: egui::Context, tx: Sender<Signal>) -> Option<Hotkeys> {
        let manager = GlobalHotKeyManager::new().ok()?;
        let wanted: [(Option<Modifiers>, Code, HotkeyAction, &str); 3] = [
            (Some(Modifiers::META), Code::Space, HotkeyAction::Toggle, "⌘Space"),
            (Some(Modifiers::ALT | Modifiers::META), Code::KeyV, HotkeyAction::Open("clipboard"), "⌥⌘V"),
            (Some(Modifiers::CONTROL | Modifiers::META), Code::Space, HotkeyAction::Open("emoji"), "⌃⌘Space"),
        ];
        let mut actions: HashMap<u32, HotkeyAction> = HashMap::new();
        let mut report = vec![];
        for (mods, code, action, name) in wanted {
            let hk = HotKey::new(mods, code);
            match manager.register(hk) {
                Ok(()) => {
                    actions.insert(hk.id(), action);
                    report.push(format!("{name} ok"));
                }
                Err(e) => {
                    report.push(format!("{name} failed ({e})"));
                    // ⌘Space can be held by Spotlight; fall back to ⌥Space so the launcher stays reachable
                    if action == HotkeyAction::Toggle {
                        let alt = HotKey::new(Some(Modifiers::ALT), Code::Space);
                        if manager.register(alt).is_ok() {
                            actions.insert(alt.id(), HotkeyAction::Toggle);
                            report.push("⌥Space ok (fallback)".into());
                        }
                    }
                }
            }
        }
        let tx = Mutex::new(tx);
        // Carbon delivers hotkeys on the main thread, so AppKit can be called right here — this works
        // even while the window is hidden and egui is not drawing frames.
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state != HotKeyState::Pressed {
                return;
            }
            let Some(action) = actions.get(&e.id).copied() else { return };
            let signal = match action {
                HotkeyAction::Toggle if is_active() => {
                    hide();
                    Signal::Hidden
                }
                HotkeyAction::Toggle => {
                    show();
                    Signal::Shown
                }
                HotkeyAction::Open(module) => {
                    show();
                    Signal::Open(module)
                }
            };
            if let Ok(tx) = tx.lock() {
                let _ = tx.send(signal);
            }
            ctx.request_repaint();
        }));
        Some(Hotkeys { _manager: manager, report: format!("wispbar hotkeys: {}", report.join(", ")) })
    }
}

/// Makes Wispbar an accessory app and floats its window over every space and full-screen app.
/// Returns false until the window exists (call it again on the next frame).
pub fn configure_window() -> bool {
    let Some(mtm) = MainThreadMarker::new() else { return false };
    let app = NSApplication::sharedApplication(mtm);
    let windows = app.windows();
    let Some(window) = windows.firstObject() else { return false };
    let _ = app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    window.setLevel(NSFloatingWindowLevel);
    window.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary);
    window.center();
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
    window.makeKeyAndOrderFront(None);
    true
}

/// Hides Wispbar; the app that was in front before gets the keyboard back.
pub fn hide() {
    if let Some(mtm) = MainThreadMarker::new() {
        NSApplication::sharedApplication(mtm).hide(None);
    }
}

/// Brings Wispbar to the front on the current space, ready for typing.
pub fn show() {
    if let Some(mtm) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(mtm);
        app.unhide(None);
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
        if let Some(w) = app.windows().firstObject() {
            w.makeKeyAndOrderFront(None);
        }
    }
}

/// Whether Wispbar is the active app (its window has the keyboard).
pub fn is_active() -> bool {
    MainThreadMarker::new().map(|mtm| NSApplication::sharedApplication(mtm).isActive()).unwrap_or(true)
}

/// Polls the pasteboard twice a second and sends each new piece of text, skipping copies marked
/// private (passwords) or transient by the app that made them.
pub fn watch_pasteboard(ctx: egui::Context) -> Receiver<String> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut last = autoreleasepool(|_| NSPasteboard::generalPasteboard().changeCount());
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let text = autoreleasepool(|_| {
                let pb = NSPasteboard::generalPasteboard();
                let count = pb.changeCount();
                if count == last {
                    return None;
                }
                last = count;
                let private = pb
                    .types()
                    .map(|types| types.iter().any(|t| PRIVATE_TYPES.contains(&t.to_string().as_str())))
                    .unwrap_or(false);
                if private {
                    return None;
                }
                // SAFETY: a constant string defined by AppKit.
                let string_type = unsafe { NSPasteboardTypeString };
                pb.stringForType(string_type).map(|s| s.to_string())
            });
            if let Some(t) = text {
                if tx.send(t).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        }
    });
    rx
}
