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

// ---------- drawing with AppKit (app icons, colour emoji) ----------

use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::{
    NSBitmapImageRep, NSDeviceRGBColorSpace, NSFont, NSFontAttributeName, NSGraphicsContext, NSStringDrawing, NSWorkspace,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

/// macOS draws emoji in colour, so every emoji in the table can be shown.
pub const NATIVE_EMOJI: bool = true;

/// Runs `draw` into a `px`×`px` RGBA bitmap and returns its premultiplied pixels, top row first.
fn rasterise(px: u32, draw: impl FnOnce(f64)) -> Option<Vec<u8>> {
    autoreleasepool(|_| {
        let n = px as isize;
        // SAFETY: null planes ask AppKit to allocate the buffer; the colour space name is AppKit's constant.
        let rep = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                n,
                n,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                n * 4,
                32,
            )
        }?;
        let gctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&gctx));
        draw(px as f64);
        NSGraphicsContext::restoreGraphicsState_class();
        let data = rep.bitmapData();
        if data.is_null() {
            return None;
        }
        let stride = rep.bytesPerRow() as usize;
        let row = px as usize * 4;
        let mut out = Vec::with_capacity(row * px as usize);
        for y in 0..px as usize {
            // SAFETY: the buffer holds `px` rows of `stride` bytes, each at least `row` long.
            out.extend_from_slice(unsafe { std::slice::from_raw_parts(data.add(y * stride), row) });
        }
        Some(out)
    })
}

/// The Finder icon of a file, folder or app, `px` pixels square.
pub fn file_icon(path: &std::path::Path, px: u32) -> Option<Vec<u8>> {
    let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(&path.to_string_lossy()));
    rasterise(px, |side| image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(side, side))))
}

/// One emoji drawn by Apple Color Emoji, centred in a `px`-pixel square.
pub fn emoji_image(e: &str, px: u32) -> Option<Vec<u8>> {
    let font = NSFont::fontWithName_size(&NSString::from_str("Apple Color Emoji"), px as f64 * 0.78)?;
    // SAFETY: an AppKit constant.
    let key: &NSString = unsafe { NSFontAttributeName };
    let value: &AnyObject = &font;
    let attrs: objc2::rc::Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_slices(&[key], &[value]);
    let text = NSString::from_str(e);
    // SAFETY: the attributes dictionary maps an attribute name to its value, as AppKit expects.
    let size = unsafe { text.sizeWithAttributes(Some(&attrs)) };
    rasterise(px, |side| unsafe {
        text.drawAtPoint_withAttributes(NSPoint::new((side - size.width) / 2.0, (side - size.height) / 2.0), Some(&attrs));
    })
}
