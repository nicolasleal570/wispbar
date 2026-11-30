//! macOS: the launcher is an accessory app (no Dock icon) whose one window floats over every space,
//! full-screen apps included. ⌘Space shows and hides it from anywhere; it hides itself instead of
//! quitting. The pasteboard is read directly so private copies can be skipped.

use super::{HotkeyAction, Signal, PRIVATE_TYPES};
use objc2_foundation::NSPoint;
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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Keeps the system-wide hotkeys registered for as long as it lives.
pub struct Hotkeys {
    manager: GlobalHotKeyManager,
    actions: Arc<Mutex<HashMap<u32, HotkeyAction>>>,
    registered: Mutex<Vec<HotKey>>,
}

/// True while Settings or onboarding is on screen: ⌘Space then reports to the app instead of hiding.
static PANEL_OPEN: AtomicBool = AtomicBool::new(false);
/// Settings › General › Position.
static UPPER_THIRD: AtomicBool = AtomicBool::new(true);

pub fn set_panel_open(open: bool) {
    PANEL_OPEN.store(open, Ordering::Relaxed);
}

pub fn set_upper_third(upper: bool) {
    UPPER_THIRD.store(upper, Ordering::Relaxed);
}

impl Hotkeys {
    /// Installs the handler. Shortcuts are registered with `apply`. Must run on the main thread.
    pub fn start(ctx: egui::Context, tx: Sender<Signal>) -> Option<Hotkeys> {
        let manager = GlobalHotKeyManager::new().ok()?;
        let actions: Arc<Mutex<HashMap<u32, HotkeyAction>>> = Arc::default();
        let map = actions.clone();
        let tx = Mutex::new(tx);
        // Carbon delivers hotkeys on the main thread, so AppKit can be called right here — this works
        // even while the window is hidden and egui is not drawing frames.
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state != HotKeyState::Pressed {
                return;
            }
            let Some(action) = map.lock().ok().and_then(|m| m.get(&e.id).copied()) else { return };
            let signal = match action {
                HotkeyAction::Window(i) => {
                    // screens are read here, on the main thread; the window is moved off it
                    let screens = screen_areas();
                    std::thread::spawn(move || crate::winmgmt::run_from_hotkey(i, screens));
                    return;
                }
                HotkeyAction::Toggle if PANEL_OPEN.load(Ordering::Relaxed) => Signal::TogglePressed,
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
        Some(Hotkeys { manager, actions, registered: Mutex::new(vec![]) })
    }

    /// Replaces every registered shortcut with `bindings` (shortcut such as "alt+cmd+v", action).
    /// Returns one line for the terminal and the shortcuts that could not be registered.
    /// Lets every key through to the window while a new shortcut is being recorded
    /// (no ⌥Space fallback either, or that combination could never be recorded).
    pub fn suspend(&self) {
        let mut reg = self.registered.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.manager.unregister_all(&reg);
        reg.clear();
        self.actions.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    pub fn apply(&self, bindings: &[(String, HotkeyAction)]) -> (String, Vec<String>) {
        let mut reg = self.registered.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.manager.unregister_all(&reg);
        reg.clear();
        let mut map = self.actions.lock().unwrap_or_else(|e| e.into_inner());
        map.clear();
        let mut ok = vec![];
        let mut failed = vec![];
        for (spec, action) in bindings {
            let Ok(hk) = spec.parse::<HotKey>() else {
                failed.push(spec.clone());
                continue;
            };
            if self.manager.register(hk).is_ok() {
                map.insert(hk.id(), *action);
                reg.push(hk);
                ok.push(spec.clone());
            } else {
                failed.push(spec.clone());
            }
        }
        // the launcher must stay reachable: fall back to ⌥Space if its own shortcut failed
        if !map.values().any(|a| *a == HotkeyAction::Toggle) {
            let alt = HotKey::new(Some(Modifiers::ALT), Code::Space);
            if self.manager.register(alt).is_ok() {
                map.insert(alt.id(), HotkeyAction::Toggle);
                reg.push(alt);
                ok.push("alt+space (fallback)".into());
            }
        }
        let report = format!("wispbar hotkeys: {} ok{}", ok.join(", "), if failed.is_empty() { String::new() } else { format!("; failed: {}", failed.join(", ")) });
        (report, failed)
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
    place(&window, mtm);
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

/// Puts the launcher on the screen in use: centred, or with its top a fifth of the way down.
/// The top edge is what is placed, because the window grows downward with its content.
fn place(window: &objc2_app_kit::NSWindow, mtm: MainThreadMarker) {
    let Some(screen) = objc2_app_kit::NSScreen::mainScreen(mtm) else { return };
    let vf = screen.visibleFrame();
    let f = window.frame();
    let x = vf.origin.x + (vf.size.width - f.size.width) / 2.0;
    let top_of_screen = vf.origin.y + vf.size.height;
    let top = if UPPER_THIRD.load(Ordering::Relaxed) {
        top_of_screen - vf.size.height * 0.2
    } else {
        top_of_screen - (vf.size.height - f.size.height) / 2.0
    };
    window.setFrameTopLeftPoint(NSPoint::new(x, top));
}

/// Brings Wispbar to the front on the current space, ready for typing.
pub fn show() {
    if let Some(mtm) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(mtm);
        app.unhide(None);
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
        if let Some(w) = app.windows().firstObject() {
            if !PANEL_OPEN.load(Ordering::Relaxed) {
                place(&w, mtm);
            }
            w.makeKeyAndOrderFront(None);
        }
    }
}

/// The launcher floats above other windows; Settings and onboarding behave like normal windows.
pub fn set_floating(floating: bool) {
    if let Some(mtm) = MainThreadMarker::new() {
        if let Some(w) = NSApplication::sharedApplication(mtm).windows().firstObject() {
            w.setLevel(if floating { NSFloatingWindowLevel } else { objc2_app_kit::NSNormalWindowLevel });
        }
    }
}

/// Settings and onboarding get a solid, dark window with the title bar in the same colour;
/// the launcher goes back to a clear window that draws its own rounded corners.
pub fn set_panel_chrome(panel: bool) {
    use objc2_app_kit::{NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSColor};
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(w) = NSApplication::sharedApplication(mtm).windows().firstObject() else { return };
    if panel {
        // theme BG #101113
        let bg = NSColor::colorWithSRGBRed_green_blue_alpha(16.0 / 255.0, 17.0 / 255.0, 19.0 / 255.0, 1.0);
        w.setBackgroundColor(Some(&bg));
        w.setOpaque(true);
        w.setTitlebarAppearsTransparent(true);
        // SAFETY: a constant AppKit string, valid for the life of the process.
        let dark = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua });
        w.setAppearance(dark.as_deref());
    } else {
        w.setTitlebarAppearsTransparent(false);
        w.setOpaque(false);
        w.setBackgroundColor(Some(&NSColor::clearColor()));
    }
}

/// Centres the window on its screen (Settings, onboarding).
pub fn center_window() {
    if let Some(mtm) = MainThreadMarker::new() {
        if let Some(w) = NSApplication::sharedApplication(mtm).windows().firstObject() {
            w.center();
        }
    }
}

// ---------- permissions and system settings ----------

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(element: CFTypeRef, attribute: CFTypeRef, value: *mut CFTypeRef) -> i32;
    fn AXUIElementSetAttributeValue(element: CFTypeRef, attribute: CFTypeRef, value: CFTypeRef) -> i32;
    fn AXValueCreate(kind: u32, value: *const std::ffi::c_void) -> CFTypeRef;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut std::ffi::c_void) -> bool;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventCreateKeyboardEvent(source: CFTypeRef, key: u16, down: bool) -> CFTypeRef;
    fn CGEventSetFlags(event: CFTypeRef, flags: u64);
    fn CGEventPost(tap: u32, event: CFTypeRef);
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: CFTypeRef);
    fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    fn CFArrayGetCount(array: CFTypeRef) -> isize;
    fn CFArrayGetValueAtIndex(array: CFTypeRef, index: isize) -> CFTypeRef;
}

type CFTypeRef = *const std::ffi::c_void;
const AX_VALUE_CGPOINT: u32 = 1;
const AX_VALUE_CGSIZE: u32 = 2;

// ---------- other apps' windows, through the Accessibility API ----------
// Only Accessibility is needed: no Apple Events, so macOS never asks to control System Events.

/// An owned Core Foundation object, released when dropped.
struct Cf(CFTypeRef);

impl Drop for Cf {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: self.0 came from a Create, Copy or Retain call, so this reference is ours.
            unsafe { CFRelease(self.0) }
        }
    }
}

fn ax_name(name: &str) -> objc2::rc::Retained<objc2_foundation::NSString> {
    objc2_foundation::NSString::from_str(name)
}

fn ax_copy(element: CFTypeRef, attribute: &str) -> Option<Cf> {
    let name = ax_name(attribute);
    let mut out: CFTypeRef = std::ptr::null();
    // SAFETY: NSString is toll-free bridged to CFString; `out` receives a +1 reference or stays null.
    let err = unsafe { AXUIElementCopyAttributeValue(element, objc2::rc::Retained::as_ptr(&name).cast(), &mut out) };
    (err == 0 && !out.is_null()).then(|| Cf(out))
}

/// The app in front once Wispbar has stepped aside: (pid, name). Hides Wispbar if it is in front
/// and waits for macOS to hand the front to the app behind. Safe off the main thread.
pub fn app_behind() -> Result<(i32, String), String> {
    use objc2_app_kit::{NSRunningApplication, NSWorkspace};
    let me = NSRunningApplication::currentApplication();
    let my_pid = me.processIdentifier();
    let workspace = NSWorkspace::sharedWorkspace();
    if workspace.frontmostApplication().is_some_and(|a| a.processIdentifier() == my_pid) {
        me.hide();
    }
    for _ in 0..40 {
        if let Some(app) = workspace.frontmostApplication() {
            if app.processIdentifier() != my_pid {
                let name = app.localizedName().map(|n| n.to_string()).unwrap_or_default();
                return Ok((app.processIdentifier(), name));
            }
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    Err("No app in front".into())
}

/// The focused window of an app, to read and move.
pub struct AxWindow(Cf);

impl AxWindow {
    pub fn of(pid: i32) -> Result<AxWindow, String> {
        // SAFETY: creates a +1 reference to the app's accessibility element.
        let app = Cf(unsafe { AXUIElementCreateApplication(pid) });
        if let Some(w) = ax_copy(app.0, "AXFocusedWindow").or_else(|| ax_copy(app.0, "AXMainWindow")) {
            return Ok(AxWindow(w));
        }
        let windows = ax_copy(app.0, "AXWindows").ok_or("That app has no window to move")?;
        // SAFETY: AXWindows is a CFArray of AXUIElements. The first one is retained by the array,
        // so it gets its own retain before the array is released.
        unsafe {
            if CFArrayGetCount(windows.0) == 0 {
                return Err("That app has no window to move".into());
            }
            Ok(AxWindow(Cf(CFRetain(CFArrayGetValueAtIndex(windows.0, 0)))))
        }
    }

    /// (x, y, width, height), top-left origin on the primary screen.
    pub fn frame(&self) -> Result<(f64, f64, f64, f64), String> {
        let pos = ax_copy(self.0 .0, "AXPosition").ok_or("Couldn't read the window's position")?;
        let size = ax_copy(self.0 .0, "AXSize").ok_or("Couldn't read the window's size")?;
        let mut p = NSPoint::new(0.0, 0.0);
        let mut s = objc2_foundation::NSSize::new(0.0, 0.0);
        // SAFETY: AXPosition holds a CGPoint and AXSize a CGSize; NSPoint/NSSize share their layout.
        unsafe {
            AXValueGetValue(pos.0, AX_VALUE_CGPOINT, (&mut p as *mut NSPoint).cast());
            AXValueGetValue(size.0, AX_VALUE_CGSIZE, (&mut s as *mut objc2_foundation::NSSize).cast());
        }
        Ok((p.x, p.y, s.width, s.height))
    }

    pub fn set_frame(&self, (x, y, w, h): (f64, f64, f64, f64)) -> Result<(), String> {
        let p = NSPoint::new(x.round(), y.round());
        let s = objc2_foundation::NSSize::new(w.round(), h.round());
        // SAFETY: AXValueCreate copies the CGPoint/CGSize it is given and returns a +1 reference.
        let (pos, size) = unsafe {
            (
                Cf(AXValueCreate(AX_VALUE_CGPOINT, (&p as *const NSPoint).cast())),
                Cf(AXValueCreate(AX_VALUE_CGSIZE, (&s as *const objc2_foundation::NSSize).cast())),
            )
        };
        let set = |attr: &str, v: &Cf| {
            let name = ax_name(attr);
            // SAFETY: element and value are live; the name is a bridged CFString.
            unsafe { AXUIElementSetAttributeValue(self.0 .0, objc2::rc::Retained::as_ptr(&name).cast(), v.0) }
        };
        // position, size, position again: a window moved to another screen may resize on arrival
        let a = set("AXPosition", &pos);
        let b = set("AXSize", &size);
        let c = set("AXPosition", &pos);
        if a != 0 && b != 0 && c != 0 {
            return Err("That window can't be moved".into());
        }
        Ok(())
    }
}

/// Each screen's usable area (no menu bar or Dock), top-left origin on the primary screen, the
/// way the Accessibility API measures windows. Main thread only; empty elsewhere.
pub fn screen_areas() -> Vec<(f64, f64, f64, f64)> {
    let Some(mtm) = MainThreadMarker::new() else { return vec![] };
    let screens = objc2_app_kit::NSScreen::screens(mtm);
    let Some(primary_h) = screens.firstObject().map(|s| s.frame().size.height) else { return vec![] };
    screens
        .iter()
        .map(|s| {
            let v = s.visibleFrame();
            (v.origin.x, primary_h - (v.origin.y + v.size.height), v.size.width, v.size.height)
        })
        .collect()
}

/// Presses ⌘V in the app in front, after Wispbar steps aside.
pub fn paste_in_app_behind() -> Result<(), String> {
    app_behind()?;
    std::thread::sleep(Duration::from_millis(60));
    const KEY_V: u16 = 9; // kVK_ANSI_V
    const COMMAND: u64 = 0x0010_0000; // kCGEventFlagMaskCommand
    const HID_TAP: u32 = 0; // kCGHIDEventTap
    for down in [true, false] {
        // SAFETY: a null source is allowed; the event is ours and released after posting.
        unsafe {
            let ev = CGEventCreateKeyboardEvent(std::ptr::null(), KEY_V, down);
            if ev.is_null() {
                return Err("Couldn't press ⌘V".into());
            }
            let ev = Cf(ev);
            CGEventSetFlags(ev.0, COMMAND);
            CGEventPost(HID_TAP, ev.0);
        }
    }
    Ok(())
}

/// System Settings › Accessibility › Display › Reduce motion.
pub fn reduce_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// Whether macOS lets Wispbar move windows and type into other apps.
pub fn accessibility_allowed() -> bool {
    // SAFETY: a plain query with no arguments.
    unsafe { AXIsProcessTrusted() }
}

/// Whether Spotlight's own ⌘Space shortcut is still switched on (None if it can't be read).
pub fn spotlight_uses_cmd_space() -> Option<bool> {
    let plist = dirs::home_dir()?.join("Library/Preferences/com.apple.symbolichotkeys.plist");
    let out = std::process::Command::new("plutil")
        .args(["-extract", "AppleSymbolicHotKeys.64.enabled", "raw", "-o", "-"])
        .arg(&plist)
        .output()
        .ok()?;
    match String::from_utf8_lossy(&out.stdout).trim() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        // no entry: the shortcut has never been changed, so Spotlight still has it
        _ if !out.status.success() => Some(true),
        _ => None,
    }
}

pub const FILES_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";
pub const ACCESSIBILITY_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
pub const KEYBOARD_SHORTCUTS_SETTINGS: &str = "x-apple.systempreferences:com.apple.Keyboard-Settings.extension";

fn launch_agent() -> Option<std::path::PathBuf> {
    Some(dirs::home_dir()?.join("Library/LaunchAgents/app.wispbar.launcher.plist"))
}

/// Whether Wispbar starts when you log in.
pub fn open_at_login() -> bool {
    launch_agent().is_some_and(|p| p.exists())
}

/// Starts (or stops) Wispbar at login with a per-user launch agent.
pub fn set_open_at_login(on: bool) -> Result<(), String> {
    let path = launch_agent().ok_or("no home folder")?;
    if !on {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>app.wispbar.launcher</string>
  <key>ProgramArguments</key><array><string>{}</string></array>
  <key>RunAtLoad</key><true/>
</dict>
</plist>
"#,
        exe.display()
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, plist).map_err(|e| e.to_string())
}

/// Another Wispbar.app is already running (say, one started at login and one opened by hand).
/// Only one can hold the shortcuts, so this one should quit. Builds outside an app bundle
/// (cargo run) have no bundle identifier and never count.
pub fn another_instance_running() -> bool {
    use objc2_app_kit::NSRunningApplication;
    let me = NSRunningApplication::currentApplication();
    let Some(id) = me.bundleIdentifier() else { return false };
    let pid = me.processIdentifier();
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&id)
        .iter()
        .any(|a| a.processIdentifier() != pid && !a.isTerminated())
}

/// Whether Wispbar is the active app (its window has the keyboard).
pub fn is_active() -> bool {
    MainThreadMarker::new().map(|mtm| NSApplication::sharedApplication(mtm).isActive()).unwrap_or(true)
}

/// Polls the pasteboard twice a second and sends each new piece of text, skipping copies marked
/// private (passwords) or transient by the app that made them.
pub fn watch_pasteboard(ctx: egui::Context, skip_private: Arc<AtomicBool>) -> Receiver<String> {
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
                if private && skip_private.load(Ordering::Relaxed) {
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
use objc2_foundation::{NSDictionary, NSRect, NSSize, NSString};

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


// ---------- menu bar icon ----------

/// Where the menu bar menu sends its choices.
static MENU_TX: Mutex<Option<(Sender<Signal>, egui::Context)>> = Mutex::new(None);

pub fn set_signal_sender(tx: Sender<Signal>, ctx: egui::Context) {
    if let Ok(mut s) = MENU_TX.lock() {
        *s = Some((tx, ctx));
    }
}

fn send(signal: Signal) {
    if let Ok(s) = MENU_TX.lock() {
        if let Some((tx, ctx)) = s.as_ref() {
            let _ = tx.send(signal);
            ctx.request_repaint();
        }
    }
}

objc2::define_class!(
    // SAFETY: NSObject has no subclassing requirements and MenuTarget doesn't implement Drop.
    #[unsafe(super(objc2_foundation::NSObject))]
    #[name = "WispbarMenuTarget"]
    struct MenuTarget;

    impl MenuTarget {
        #[unsafe(method(openWispbar:))]
        fn open_wispbar(&self, _sender: Option<&objc2::runtime::AnyObject>) {
            show();
            send(Signal::MenuOpen);
        }

        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: Option<&objc2::runtime::AnyObject>) {
            show();
            send(Signal::MenuSettings);
        }

        #[unsafe(method(quitWispbar:))]
        fn quit_wispbar(&self, _sender: Option<&objc2::runtime::AnyObject>) {
            send(Signal::Quit);
        }
    }
);

impl MenuTarget {
    fn new() -> objc2::rc::Retained<Self> {
        use objc2::AnyThread;
        let this = Self::alloc().set_ivars(());
        // SAFETY: NSObject's init on a freshly allocated object.
        unsafe { objc2::msg_send![super(this), init] }
    }
}

thread_local! {
    /// The status item and its menu's target, kept alive while the icon is shown (main thread only).
    static STATUS: std::cell::RefCell<Option<(objc2::rc::Retained<objc2_app_kit::NSStatusItem>, objc2::rc::Retained<MenuTarget>)>> =
        const { std::cell::RefCell::new(None) };
    static LAST_MENU: std::cell::RefCell<Option<(bool, Option<String>)>> = const { std::cell::RefCell::new(None) };
}

/// The template glyph: three rows, the first one selected. macOS tints it for light and dark menu bars.
const MENU_BAR_GLYPH: &[u8] = include_bytes!("../../assets/menubar-template@2x.png");

/// Shows or hides the menu bar icon; `toggle` is the launcher's shortcut, shown beside Open Wispbar.
pub fn set_menu_bar(show: bool, toggle: Option<&str>) {
    use objc2_app_kit::{NSEventModifierFlags, NSImage, NSMenu, NSMenuItem, NSStatusBar, NSVariableStatusItemLength};
    use objc2::AnyThread;
    use objc2_foundation::{NSData, NSSize, NSString};
    let Some(mtm) = MainThreadMarker::new() else { return };
    // nothing to do when neither the switch nor the shortcut changed
    let wanted = (show, toggle.map(str::to_string));
    if LAST_MENU.with(|l| l.borrow().as_ref() == Some(&wanted)) {
        return;
    }
    LAST_MENU.with(|l| *l.borrow_mut() = Some(wanted));
    STATUS.with(|cell| {
        let mut cell = cell.borrow_mut();
        // rebuilt each time so the shortcut shown stays current
        if let Some((item, _)) = cell.take() {
            NSStatusBar::systemStatusBar().removeStatusItem(&item);
        }
        if !show {
            return;
        }
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let target = MenuTarget::new();
        let target_obj: &objc2::runtime::AnyObject = &target;
        if let Some(button) = item.button(mtm) {
            let data = NSData::with_bytes(MENU_BAR_GLYPH);
            if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
                image.setSize(NSSize::new(18.0, 18.0));
                image.setTemplate(true);
                button.setImage(Some(&image));
            }
            button.setToolTip(Some(&NSString::from_str("Wispbar")));
        }
        let menu = NSMenu::new(mtm);
        let entry = |title: &str, action: objc2::runtime::Sel, key: &super::KeyEquivalent| {
            // SAFETY: a plain menu item; its target outlives it (kept in STATUS).
            let it = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(mtm.alloc::<NSMenuItem>(), &NSString::from_str(title), Some(action), &NSString::from_str(&key.key))
            };
            let mut mask = NSEventModifierFlags::empty();
            if key.cmd {
                mask |= NSEventModifierFlags::Command;
            }
            if key.alt {
                mask |= NSEventModifierFlags::Option;
            }
            if key.ctrl {
                mask |= NSEventModifierFlags::Control;
            }
            if key.shift {
                mask |= NSEventModifierFlags::Shift;
            }
            it.setKeyEquivalentModifierMask(mask);
            // SAFETY: the target is an NSObject that responds to the action.
            unsafe { it.setTarget(Some(target_obj)) };
            it
        };
        let open_key = toggle.map(super::key_equivalent).unwrap_or_default();
        menu.addItem(&entry("Open Wispbar", objc2::sel!(openWispbar:), &open_key));
        menu.addItem(&entry("Settings…", objc2::sel!(openSettings:), &super::key_equivalent("cmd+comma")));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&entry("Quit Wispbar", objc2::sel!(quitWispbar:), &super::key_equivalent("cmd+q")));
        item.setMenu(Some(&menu));
        *cell = Some((item, target));
    });
}
