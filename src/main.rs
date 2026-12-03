mod calc;
mod panels;
mod platform;
mod screens;
mod search;
mod emoji;
mod store;
mod system;
#[cfg(test)]
mod tests;
mod ui;
mod updater;
mod winmgmt;

use eframe::egui::{self, Color32, Event, FontId, Key, Modifiers};
use ui::components::{Module, RowIcon};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use store::Data;

// ---------- look: every colour, size and font comes from the Ledger theme ----------
use ui::theme::{self, *};

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    // release tooling, used by scripts/make-update-key.sh and scripts/bundle.sh
    for (flag, f) in [("--update-keygen", updater::cli_keygen as fn(&str) -> Result<(), String>), ("--update-sign", updater::cli_sign)] {
        if let Some(i) = args.iter().position(|a| a == flag) {
            let arg = args.get(i + 1).map(String::as_str).unwrap_or("");
            if let Err(e) = f(arg) {
                eprintln!("error: {e}");
                std::process::exit(1);
            }
            std::process::exit(0);
        }
    }
    // one Wispbar at a time: a second copy couldn't get the shortcuts, so it steps aside
    if !args.iter().any(|a| a == "--screenshot" || a == "--gallery") && platform::another_instance_running() {
        eprintln!("Wispbar is already running");
        return Ok(());
    }
    if args.iter().any(|a| a == "--gallery") {
        return ui::gallery::run();
    }
    let shot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1).cloned());

    let mut vp = egui::ViewportBuilder::default()
        .with_title("Wispbar")
        .with_inner_size([WIN_W, WIN_H])
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true);
    if shot.is_some() {
        vp = vp.with_active(false);
        #[cfg(target_os = "windows")]
        {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut opts = eframe::NativeOptions { viewport: vp, centered: true, ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        opts.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned());
    let (start_view, start_query) = (arg("--view"), arg("--query"));
    let args = args.clone();
    eframe::run_native(
        "Wispbar",
        opts,
        Box::new(move |cc| {
            let mut app = App::new(cc, shot);
            if let Some(v) = start_view.as_deref() {
                let v = match v {
                    "files" => Some(View::Files),
                    "emoji" => Some(View::Emoji),
                    "clipboard" => Some(View::Clipboard),
                    "notes" => Some(View::Notes),
                    "snippets" => Some(View::Snippets),
                    "quicklinks" => Some(View::Quicklinks),
                    "windows" => Some(View::Windows),
                    "create-snippet" => Some(View::CreateSnippet),
                    _ => None,
                };
                if let Some(v) = v {
                    app.go(v);
                }
            }
            if let Some(q) = start_query {
                app.query = q;
            }
            // screenshot helper: open the actions list (⌘K) on the first entry
            if args.iter().any(|a| a == "--actions") {
                app.actions_open = true;
            }
            let num = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse::<usize>().ok());
            if let Some(t) = num("--settings") {
                app.pending_panel = Some(Panel::Settings(t));
            }
            if let Some(s) = num("--onboarding") {
                app.pending_panel = Some(Panel::Onboarding(s));
            }
            Ok(Box::new(app))
        }),
    )
}

/// The screen a module shortcut opens.
fn module_view(module: &str) -> Option<View> {
    Some(match module {
        "clipboard" => View::Clipboard,
        "emoji" => View::Emoji,
        "files" => View::Files,
        "notes" => View::Notes,
        "snippets" => View::Snippets,
        "quicklinks" => View::Quicklinks,
        "windows" => View::Windows,
        _ => return None,
    })
}

/// ↓, or the Vim (⌃J) and Emacs (⌃N) equivalents.
fn nav_down(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown) || i.consume_key(Modifiers::CTRL, Key::J) || i.consume_key(Modifiers::CTRL, Key::N))
}

/// ↑, or ⌃K / ⌃P.
fn nav_up(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp) || i.consume_key(Modifiers::CTRL, Key::K) || i.consume_key(Modifiers::CTRL, Key::P))
}

// ---------- model ----------

#[derive(Clone, PartialEq, Debug)]
enum View {
    Root,
    Files,
    Emoji,
    Clipboard,
    Notes,
    NoteEdit(String),
    Snippets,
    CreateSnippet,
    Quicklinks,
    CreateQuicklink,
    QuicklinkArg(String),
    Windows,
}

impl View {
    fn title(&self) -> &'static str {
        match self {
            View::Root => "",
            View::Files => "Search Files",
            View::Emoji => "Search Emoji & Symbols",
            View::Clipboard => "Clipboard History",
            View::Notes => "Search Notes",
            View::NoteEdit(_) => "Note",
            View::Snippets => "Search Snippets",
            View::CreateSnippet => "Create Snippet",
            View::Quicklinks => "Search Quicklinks",
            View::CreateQuicklink => "Create Quicklink",
            View::QuicklinkArg(_) => "Open Quicklink",
            View::Windows => "Window Management",
        }
    }
    /// Views whose selected entry opens in place by default.
    fn expands(v: &View) -> bool {
        matches!(v, View::Clipboard | View::Files | View::Snippets | View::Notes | View::Windows)
    }
    fn is_form(&self) -> bool {
        matches!(self, View::NoteEdit(_) | View::CreateSnippet | View::CreateQuicklink)
    }
}

#[derive(Clone)]
enum Icon {
    App(String),
    Row(RowIcon),
    Win(usize),
}

#[derive(Clone, PartialEq)]
enum Act {
    App(PathBuf),
    Go(View),
    Win(usize),
    Quicklink(String, Option<String>),
    Calc(String),
    File(PathBuf),
    Clip(usize),
    Emoji(String),
    Note(String),
    Snippet(String),
    CreateNote,
    /// "Did you mean …?": replaces the query with the suggestion.
    Suggest(String),
    /// Opens the Settings window.
    Settings,
    /// Installs the new version found by the update check.
    Update,
}

/// The launcher window can turn into one of these normal, titled windows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Panel {
    /// Settings, with the tab index.
    Settings(usize),
    /// First-run setup, with the step index.
    Onboarding(usize),
}

/// System states shown in Settings and onboarding, re-read every couple of seconds while open.
#[derive(Default)]
struct Status {
    spotlight: Option<bool>,
    /// None until the user asks: reading the folders is what makes macOS show its prompt.
    folders: Option<bool>,
    login: bool,
    checked: Option<Instant>,
}

#[derive(Clone)]
struct Item {
    id: String,
    title: String,
    subtitle: String,
    accessory: String,
    icon: Icon,
    act: Act,
}

struct Section {
    title: String,
    items: Vec<Item>,
}

#[derive(Clone, Copy, PartialEq)]
enum ActionId {
    Primary,
    Secondary,
    Reveal,
    CopyPath,
    Delete,
    ClearAll,
    Edit,
    /// Record a system-wide shortcut for the item (window layouts).
    Record,
}

fn glyph_item(id: &str, title: &str, subtitle: &str, m: Module, act: Act) -> Item {
    Item { id: id.into(), title: title.into(), subtitle: subtitle.into(), accessory: String::new(), icon: Icon::Row(RowIcon::Module(m)), act }
}

/// Built-in aliases: typing one and pressing ⇥ scopes the line to that module.
fn default_alias(id: &str) -> Option<&'static str> {
    Some(match id {
        "cmd.clipboard" => "cb",
        "cmd.files" => "f",
        "cmd.emoji" => "e",
        "cmd.notes" => "n",
        "cmd.snippets" => "sn",
        "cmd.quicklinks" => "q",
        "cmd.windows" => "w",
        "cmd.snippet.create" => "ns",
        "cmd.note.create" => "nn",
        _ => return None,
    })
}


/// The core commands shown in the root search.
fn core_commands() -> Vec<Item> {
    vec![
        glyph_item("cmd.files", "Search Files", "Files", Module::Files, Act::Go(View::Files)),
        glyph_item("cmd.emoji", "Search Emoji & Symbols", "Emoji", Module::Emoji, Act::Go(View::Emoji)),
        glyph_item("cmd.clipboard", "Clipboard History", "Clipboard", Module::Clipboard, Act::Go(View::Clipboard)),
        glyph_item("cmd.notes", "Search Notes", "Notes", Module::Notes, Act::Go(View::Notes)),
        glyph_item("cmd.note.create", "Create Note", "Notes", Module::Notes, Act::CreateNote),
        glyph_item("cmd.snippets", "Search Snippets", "Snippets", Module::Snippets, Act::Go(View::Snippets)),
        glyph_item("cmd.snippet.create", "Create Snippet", "Snippets", Module::Snippets, Act::Go(View::CreateSnippet)),
        glyph_item("cmd.quicklinks", "Search Quicklinks", "Quicklinks", Module::Quicklinks, Act::Go(View::Quicklinks)),
        glyph_item("cmd.quicklink.create", "Create Quicklink", "Quicklinks", Module::Quicklinks, Act::Go(View::CreateQuicklink)),
        glyph_item("cmd.windows", "Window Management", "Window Management", Module::Windows, Act::Go(View::Windows)),
        Item {
            id: "cmd.settings".into(),
            title: "Wispbar Settings".into(),
            subtitle: "Wispbar".into(),
            accessory: String::new(),
            icon: Icon::Row(RowIcon::Neutral("sliders")),
            act: Act::Settings,
        },
    ]
}

/// Match quality: 0 exact, 1 prefix, 2 word prefix, 3 initials, 4 contains, None = no match.
fn match_tier(title: &str, extra: &str, q: &str) -> Option<u8> {
    let t = title.to_lowercase();
    if t == q {
        return Some(0);
    }
    if t.starts_with(q) {
        return Some(1);
    }
    let words: Vec<&str> = t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| w.starts_with(q)) {
        return Some(2);
    }
    let initials: String = words.iter().filter_map(|w| w.chars().next()).collect();
    if q.len() >= 2 && initials.starts_with(q) {
        return Some(3);
    }
    if t.contains(q) {
        return Some(4);
    }
    let e = extra.to_lowercase();
    if !e.is_empty() && e.split_whitespace().any(|w| w.starts_with(q)) {
        return Some(5);
    }
    None
}

enum Msg {
    Toast(String, bool),
    /// An update check finished: the newer release, none, or why it couldn't tell.
    Checked(Result<Option<updater::Release>, String>, bool),
    /// Installing failed; on success the app quits instead.
    InstallFailed(String),
    Installed,
}

struct Form {
    name: String,
    text: String,
    keyword: String,
    error: String,
    /// Which line the error belongs to: 0 name, 1 body or link, 2 keyword.
    error_field: usize,
    /// The snippet or quicklink being changed; None while creating one.
    editing: Option<String>,
}

struct App {
    data: Data,
    view: View,
    stack: Vec<View>,
    query: String,
    sel: usize,
    sel_moved: bool,
    focus_search: bool,
    actions_open: bool,
    action_sel: usize,
    toast: Option<(String, bool, Instant)>,
    apps: Vec<system::AppEntry>,
    files: system::FileIndex,
    file_cache: (String, Vec<(String, PathBuf, bool)>, usize),
    win_cmds: Vec<winmgmt::WinCmd>,
    win_state: Arc<Mutex<winmgmt::State>>,
    clip_rx: Option<Receiver<String>>,
    clipboard: Option<arboard::Clipboard>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    form: Form,
    arg: String,
    shot: Option<String>,
    frame: u64,
    shot_sent: bool,
    dirty: bool,
    drawable_emoji: Vec<(&'static str, &'static str, &'static str)>,
    /// The selected entry is shown in full under its row (Space toggles).
    expanded: bool,
    /// Filter typed while the actions list (⌘K) is open.
    action_query: String,
    /// Window height last sent to the OS; the window follows its content.
    last_h: f32,
    /// Kept for measuring text outside a frame (wrapping clipboard entries).
    ctx: egui::Context,
    /// System-wide hotkeys; while registered, Wispbar hides instead of quitting.
    hotkeys: Option<platform::Hotkeys>,
    signals: Receiver<platform::Signal>,
    hidden_at: Option<Instant>,
    was_focused: Option<bool>,
    /// The native window has been made a floating, all-spaces panel.
    configured: bool,
    /// App and file icons and colour emoji drawn by the system, by key ("path:", "ext:", "emoji:").
    images: std::cell::RefCell<std::collections::HashMap<String, Option<egui::TextureHandle>>>,
    /// How many new images may still be drawn this frame; the rest arrive over the next frames.
    image_budget: std::cell::Cell<u32>,
    /// Settings or onboarding, when the window is showing one.
    panel: Option<Panel>,
    pending_panel: Option<Panel>,
    /// Frames to wait before centring a newly opened panel (its size must apply first).
    center_in: u8,
    quitting: bool,
    status: Status,
    /// Command id whose shortcut is being recorded.
    recording: Option<String>,
    shortcut_note: Option<String>,
    confirm_clear: bool,
    settings_filter: String,
    rem_buf: String,
    hours_buf: String,
    /// The onboarding's practice line.
    practice: screens::Practice,
    skip_private: Arc<std::sync::atomic::AtomicBool>,
    /// False in tests: nothing is written to the user's data file.
    persist: bool,
    /// The list and query the selection highlight last glided in; a change snaps it instead.
    glide_key: String,
    /// The Settings tab or onboarding step on screen, when it arrived, and which way it slides in.
    page_seen: Option<Panel>,
    page_since: f64,
    page_dir: f32,
    /// The row VoiceOver reads as focused: the selected one, set while the list is drawn.
    a11y_active: Option<egui::Id>,
    /// Keyboard focus among Settings and onboarding rows, the key for it this frame, how many rows there are.
    kb_focus: Option<usize>,
    kb_action: Option<ui::kbnav::Nav>,
    kb_moved: bool,
    kb_rows: usize,
    /// A recorded shortcut another command already uses: (command, shortcut, the other command), waiting for Replace or Cancel.
    conflict: Option<(String, String, String)>,
    /// Shortcuts macOS refused last time (another app has them); retried while Settings or setup is open.
    refused: Vec<String>,
    /// Where the update check stands, and when it last ran.
    update: updater::UpdateState,
    update_checked: Option<Instant>,
    /// File search has started reading the disk (not before setup asks for Files & Folders).
    files_started: bool,
}

/// What `App::build` needs from the outside world; tests pass empty ones.
struct Wiring {
    ctx: egui::Context,
    data: Data,
    apps: Vec<system::AppEntry>,
    files: system::FileIndex,
    shot: Option<String>,
    hotkeys: Option<platform::Hotkeys>,
    signals: Receiver<platform::Signal>,
    clip_rx: Option<Receiver<String>>,
    clipboard: Option<arboard::Clipboard>,
    skip_private: Arc<std::sync::atomic::AtomicBool>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, shot: Option<String>) -> App {
        eprintln!("{}", theme::install_fonts(&cc.egui_ctx));
        theme::apply_visuals(&cc.egui_ctx);

        let skip_private = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let clip_rx = if shot.is_none() { Some(platform::watch_pasteboard(cc.egui_ctx.clone(), skip_private.clone())) } else { None };
        let (signal_tx, signals) = channel();
        platform::set_signal_sender(signal_tx.clone(), cc.egui_ctx.clone());
        let hotkeys = if shot.is_none() { platform::Hotkeys::start(cc.egui_ctx.clone(), signal_tx) } else { None };
        let data = Data::load();
        // reading Desktop, Documents and Downloads is what makes macOS ask for Files & Folders, so on
        // first launch the scan waits for setup's permission step instead of asking before it shows
        let index_now = data.onboarded || shot.is_some();
        let mut app = App::build(Wiring {
            ctx: cc.egui_ctx.clone(),
            data,
            apps: system::scan_apps(),
            files: if index_now { system::FileIndex::start() } else { system::FileIndex::empty() },
            shot,
            hotkeys,
            signals,
            clip_rx,
            clipboard: arboard::Clipboard::new().ok(),
            skip_private,
        });
        // screenshots can show a waiting update
        if let (Some(_), Ok(v)) = (&app.shot, std::env::var("WISPBAR_SHOT_UPDATE")) {
            app.update = updater::UpdateState::Available(updater::Release { version: v, notes: String::new(), zip_url: String::new(), sig_url: String::new() });
        }
        app.files_started = index_now;
        if !app.data.onboarded && app.shot.is_none() {
            app.pending_panel = Some(Panel::Onboarding(0));
        }
        app
    }

    fn build(w: Wiring) -> App {
        let (tx, rx) = channel();
        let mut app = App {
            data: w.data,
            view: View::Root,
            stack: vec![],
            query: String::new(),
            sel: 0,
            sel_moved: false,
            focus_search: true,
            actions_open: false,
            action_sel: 0,
            toast: None,
            apps: w.apps,
            files: w.files,
            file_cache: (String::from("\u{0}"), vec![], 0),
            win_cmds: winmgmt::commands(),
            win_state: Arc::new(Mutex::new(winmgmt::State::default())),
            clip_rx: w.clip_rx,
            clipboard: w.clipboard,
            tx,
            rx,
            form: Form { name: String::new(), text: String::new(), keyword: String::new(), error: String::new(), error_field: 0, editing: None },
            arg: String::new(),
            shot: w.shot,
            frame: 0,
            shot_sent: false,
            dirty: false,
            drawable_emoji: vec![],
            expanded: false,
            action_query: String::new(),
            last_h: WIN_H,
            ctx: w.ctx,
            hotkeys: w.hotkeys,
            signals: w.signals,
            hidden_at: None,
            was_focused: None,
            configured: false,
            images: Default::default(),
            image_budget: std::cell::Cell::new(0),
            panel: None,
            pending_panel: None,
            center_in: 0,
            quitting: false,
            status: Status::default(),
            recording: None,
            shortcut_note: None,
            confirm_clear: false,
            settings_filter: String::new(),
            rem_buf: String::new(),
            hours_buf: String::new(),
            practice: screens::Practice::default(),
            skip_private: w.skip_private,
            persist: true,
            glide_key: String::new(),
            page_seen: None,
            page_since: 0.0,
            page_dir: 0.0,
            a11y_active: None,
            kb_focus: None,
            kb_action: None,
            kb_moved: false,
            kb_rows: 0,
            conflict: None,
            refused: vec![],
            update: updater::UpdateState::Idle,
            update_checked: None,
            files_started: true,
        };
        app.apply_prefs();
        app.apply_hotkeys();
        ui::motion::set_reduced(platform::reduce_motion());
        app
    }

    /// Commands that belong to modules switched on in Settings.
    fn commands(&self) -> Vec<Item> {
        let off = |id: &str| self.data.disabled.iter().any(|d| d == id);
        core_commands()
            .into_iter()
            .filter(|c| {
                let owner = match c.id.as_str() {
                    "cmd.note.create" => "cmd.notes",
                    "cmd.snippet.create" => "cmd.snippets",
                    "cmd.quicklink.create" => "cmd.quicklinks",
                    other => other,
                };
                !off(owner)
            })
            .collect()
    }

    /// The alias typed to reach a command: the one set in Settings, else the built-in one.
    fn alias_for(&self, id: &str) -> Option<String> {
        match self.data.aliases.get(id) {
            Some(a) if a.trim().is_empty() => None,
            Some(a) => Some(a.trim().to_lowercase()),
            None => default_alias(id).map(str::to_string),
        }
    }

    fn set_prefs(&mut self, p: store::Prefs) {
        if p != self.data.prefs {
            self.data.prefs = p;
            self.dirty = true;
            self.apply_prefs();
        }
    }

    /// Hands the preferences to the parts that use them (calculator, window commands, pasteboard).
    fn apply_prefs(&self) {
        let p = &self.data.prefs;
        calc::set_rates(p.rem_px, p.work_hours);
        winmgmt::set_settings(winmgmt::Settings { inner_gap: p.inner_gap, outer_gap: p.outer_gap, step: p.step, almost: p.almost, cycle_sizes: p.cycle_sizes });
        platform::set_upper_third(p.upper_third);
        platform::set_menu_bar(p.menu_bar && self.shot.is_none(), self.data.hotkeys.get("toggle").map(String::as_str));
        self.skip_private.store(p.skip_private, std::sync::atomic::Ordering::Relaxed);
    }

    /// Registers every shortcut from Settings (modules that are off get none).
    fn apply_hotkeys(&mut self) {
        let bindings = self.hotkey_bindings();
        let Some(h) = &self.hotkeys else { return };
        let (report, failed) = h.apply(&bindings);
        eprintln!("{report}");
        platform::set_menu_bar(self.data.prefs.menu_bar && self.shot.is_none(), self.data.hotkeys.get("toggle").map(String::as_str));
        self.shortcut_note = if failed.is_empty() {
            None
        } else if failed.iter().any(|f| f == "cmd+space") && self.status.spotlight != Some(false) {
            Some("Spotlight still has ⌘Space. Turn its shortcut off in Keyboard Shortcuts, or pick another; Wispbar takes it as soon as it's free.".into())
        } else {
            Some(format!(
                "macOS refused {}. Another app (Spotlight, Raycast, Alfred…) may be using it; Wispbar takes it as soon as it's free.",
                failed.iter().map(|f| screens::spec_label(f)).collect::<Vec<_>>().join(", ")
            ))
        };
        let toggle = self.data.hotkeys.get("toggle").cloned().unwrap_or_default();
        if failed.contains(&toggle) && toggle != "alt+space" {
            if let Some(n) = &mut self.shortcut_note {
                n.push_str(" Until then, ⌥Space opens Wispbar.");
            }
        }
        self.refused = failed;
    }

    /// The launcher's shortcut while Settings or onboarding is open. The last onboarding step asks
    /// for it, so there it finishes setup; Settings gives way to the launcher, like Open Wispbar.
    fn toggle_pressed(&mut self) {
        match self.panel {
            Some(Panel::Onboarding(screens::LAST_STEP)) => self.finish_onboarding(),
            Some(Panel::Settings(_)) => self.leave_panel(true),
            _ => {}
        }
    }

    /// The system-wide shortcuts to register: what each saved shortcut does.
    fn hotkey_bindings(&self) -> Vec<(String, platform::HotkeyAction)> {
        let modules = ["clipboard", "emoji", "files", "notes", "snippets", "quicklinks", "windows"];
        let mut bindings = vec![];
        for (id, spec) in &self.data.hotkeys {
            let action = if id == "toggle" {
                Some(platform::HotkeyAction::Toggle)
            } else if let Some(m) = id.strip_prefix("cmd.") {
                modules.iter().find(|x| **x == m).filter(|_| !self.data.disabled.contains(id)).map(|m| platform::HotkeyAction::Open(m))
            } else if let Some(k) = id.strip_prefix("window.") {
                self.win_cmds.iter().position(|c| c.key == k).filter(|_| !self.data.disabled.iter().any(|d| d == "cmd.windows")).map(platform::HotkeyAction::Window)
            } else {
                None
            };
            if let Some(a) = action {
                bindings.push((spec.clone(), a));
            }
        }
        bindings.sort_by(|a, b| a.0.cmp(&b.0));
        bindings
    }

    fn save(&mut self) {
        if self.shot.is_none() && self.persist {
            self.data.save();
        }
        self.dirty = false;
    }

    fn toast(&mut self, s: impl Into<String>, ok: bool) {
        self.toast = Some((s.into(), ok, Instant::now()));
    }

    fn go(&mut self, v: View) {
        if v == View::CreateSnippet || v == View::CreateQuicklink {
            self.form = Form { name: String::new(), text: String::new(), keyword: String::new(), error: String::new(), error_field: 0, editing: None };
        }
        if v == View::Files {
            // keep the typed text: searching files from the root carries it over
        } else {
            self.query.clear();
        }
        self.stack.push(self.view.clone());
        self.expanded = View::expands(&v);
        self.view = v;
        self.sel = 0;
        self.actions_open = false;
        self.action_query.clear();
        self.focus_search = true;
    }

    /// An empty note is not kept. This runs on every way out of the note editor, not just Esc:
    /// clicking another app, ⌘W, ⌘Space and the 90-second reset all leave through here.
    fn drop_empty_note(&mut self) {
        if let View::NoteEdit(id) = &self.view {
            let id = id.clone();
            let before = self.data.notes.len();
            self.data.notes.retain(|n| n.id != id || !n.body.trim().is_empty());
            if self.data.notes.len() != before {
                self.dirty = true;
            }
        }
    }

    fn back(&mut self) {
        self.drop_empty_note();
        if let Some(v) = self.stack.pop() {
            self.expanded = View::expands(&v);
            self.view = v;
            self.query.clear();
            self.sel = 0;
            self.actions_open = false;
            self.focus_search = true;
        }
    }

    fn copy(&mut self, text: &str) -> bool {
        match self.clipboard.as_mut() {
            Some(c) => c.set_text(text.to_string()).is_ok(),
            None => false,
        }
    }

    fn copy_and_close(&mut self, text: &str, what: &str) {
        if self.copy(text) {
            self.toast(format!("Copied {what} to clipboard"), true);
        } else {
            self.toast("Couldn't reach the clipboard", false);
        }
    }

    fn paste(&mut self, text: &str) {
        if !self.copy(text) {
            self.toast("Couldn't reach the clipboard", false);
            return;
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = match winmgmt::paste_into_front_app() {
                Ok(()) => tx.send(Msg::Toast("Pasted to the app behind".into(), true)),
                Err(e) => tx.send(Msg::Toast(format!("Copied. {e}"), false)),
            };
        });
    }

    // ---------- building the list ----------

    fn sections(&mut self) -> Vec<Section> {
        let q = self.query.trim().to_lowercase();
        match self.view.clone() {
            View::Root => self.root_sections(&q),
            View::Files => {
                if self.file_cache.0 != q || self.file_cache.2 != self.files.count() {
                    let hits = self.files.search(&q, 60);
                    self.file_cache = (q.clone(), hits, self.files.count());
                }
                let items: Vec<Item> = self.file_cache.1.iter().map(|(n, p, d)| file_item(n, p, *d)).collect();
                let title = if q.is_empty() { String::new() } else { format!("Files · {}", items.len()) };
                vec![Section { title, items }]
            }
            View::Clipboard => {
                let items = self
                    .data
                    .clipboard
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| q.is_empty() || c.text.to_lowercase().contains(&q))
                    .map(|(i, c)| clip_item(i, &c.text))
                    .collect::<Vec<_>>();
                let today = chrono::Local::now().date_naive();
                let (mut t, mut older) = (vec![], vec![]);
                for it in items {
                    let Act::Clip(i) = it.act else { continue };
                    let d = chrono::DateTime::from_timestamp(self.data.clipboard[i].copied_at, 0)
                        .map(|d| d.with_timezone(&chrono::Local).date_naive());
                    if d == Some(today) {
                        t.push(it)
                    } else {
                        older.push(it)
                    }
                }
                vec![Section { title: counted("Today", t.len()), items: t }, Section { title: counted("Earlier", older.len()), items: older }]
            }
            View::Notes => {
                let mut notes = self.data.notes.clone();
                notes.sort_by(|a, b| b.modified.cmp(&a.modified));
                let items: Vec<Item> = notes
                    .iter()
                    .filter(|n| q.is_empty() || n.body.to_lowercase().contains(&q))
                    .map(|n| Item {
                        id: n.id.clone(),
                        title: n.title(),
                        subtitle: note_preview(&n.body),
                        accessory: relative_time(n.modified),
                        icon: Icon::Row(RowIcon::Module(Module::Notes)),
                        act: Act::Note(n.id.clone()),
                    })
                    .collect();
                vec![Section { title: counted("Notes", items.len()), items }]
            }
            View::Snippets => {
                let items: Vec<Item> = self
                    .data
                    .snippets
                    .iter()
                    .filter(|s| q.is_empty() || match_tier(&s.name, &format!("{} {}", s.keyword, s.text), &q).is_some())
                    .map(|s| Item {
                        id: format!("snippet.{}", s.id),
                        title: s.name.clone(),
                        subtitle: String::new(),
                        accessory: s.keyword.clone(),
                        icon: Icon::Row(RowIcon::Module(Module::Snippets)),
                        act: Act::Snippet(s.id.clone()),
                    })
                    .collect();
                vec![Section { title: counted("Snippets", items.len()), items }]
            }
            View::Quicklinks => {
                let items: Vec<Item> = self
                    .data
                    .quicklinks
                    .iter()
                    .filter(|l| q.is_empty() || match_tier(&l.name, &l.link, &q).is_some())
                    .map(|l| quicklink_item(l, None))
                    .collect();
                vec![Section { title: counted("Quicklinks", items.len()), items }]
            }
            View::Windows => {
                let groups = ["Halves", "Thirds", "Fourths", "Quarters", "Sixths", "Size", "Move"];
                let mut out: Vec<Section> = groups.iter().map(|g| Section { title: (*g).into(), items: vec![] }).collect();
                for (i, c) in self.win_cmds.iter().enumerate() {
                    if q.is_empty() || match_tier(c.title, c.desc, &q).is_some() {
                        let g = groups.iter().position(|g| *g == win_group(c.key)).unwrap_or(5);
                        out[g].items.push(win_item(i, c));
                    }
                }
                out
            }
            View::QuicklinkArg(id) => {
                let items: Vec<Item> = self
                    .data
                    .quicklinks
                    .iter()
                    .filter(|l| l.id == id)
                    .map(|l| quicklink_item(l, Some(self.arg.clone())))
                    .collect();
                vec![Section { title: String::new(), items }]
            }
            _ => vec![],
        }
    }

    fn all_root_items(&self) -> Vec<Item> {
        let mut items = self.commands();
        items.extend(self.update_item());
        for (i, c) in self.win_cmds.iter().enumerate() {
            items.push(win_item(i, c));
        }
        for l in &self.data.quicklinks {
            items.push(quicklink_item(l, None));
        }
        for a in &self.apps {
            items.push(Item {
                id: format!("app.{}", a.path.display()),
                title: a.name.clone(),
                subtitle: String::new(),
                accessory: "Application".into(),
                icon: Icon::App(a.name.clone()),
                act: Act::App(a.path.clone()),
            });
        }
        items
    }

    fn root_sections(&mut self, q: &str) -> Vec<Section> {
        let all = self.all_root_items();
        if q.is_empty() {
            let mut visited: Vec<(f64, Item)> =
                all.iter().filter_map(|it| { let s = self.data.score(&it.id); (s > 0.0).then(|| (s, it.clone())) }).collect();
            visited.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut out = vec![];
            if let Some(it) = self.update_item() {
                out.push(Section { title: "Wispbar".into(), items: vec![it] });
            }
            if !visited.is_empty() {
                out.push(Section { title: "Suggestions".into(), items: visited.into_iter().take(5).map(|x| x.1).collect() });
            }
            out.push(Section { title: "Commands".into(), items: self.commands() });
            return out;
        }
        let mut out = vec![];
        // a snippet's keyword (like "!bye") brings it straight to the top, ready to paste
        if !self.data.disabled.iter().any(|d| d == "cmd.snippets") {
            let starts_word = q.chars().next().is_some_and(|c| !c.is_alphanumeric());
            let mut by_kw: Vec<&store::Snippet> = self
                .data
                .snippets
                .iter()
                .filter(|s| {
                    let kw = s.keyword.trim().to_lowercase();
                    !kw.is_empty() && (kw == q || ((starts_word || q.chars().count() >= 2) && kw.starts_with(q)))
                })
                .collect();
            by_kw.sort_by_key(|s| (s.keyword.trim().to_lowercase() != q, s.keyword.len()));
            if !by_kw.is_empty() {
                out.push(Section {
                    title: "Snippets".into(),
                    items: by_kw
                        .into_iter()
                        .map(|s| Item {
                            id: format!("snippet.{}", s.id),
                            title: s.name.clone(),
                            subtitle: String::new(),
                            accessory: s.keyword.clone(),
                            icon: Icon::Row(RowIcon::Module(Module::Snippets)),
                            act: Act::Snippet(s.id.clone()),
                        })
                        .collect(),
                });
            }
        }
        if let Some(r) = calc::evaluate(q) {
            out.push(Section {
                title: "Calculator".into(),
                items: vec![Item {
                    id: "calc".into(),
                    title: r.input.clone(),
                    subtitle: r.output.clone(),
                    accessory: format!("{}|{}", r.in_label, r.out_label),
                    icon: Icon::Row(RowIcon::Module(Module::Calc)),
                    act: Act::Calc(r.copy.clone()),
                }],
            });
        }
        // a quicklink name followed by text fills its argument
        let mut ql = vec![];
        for l in &self.data.quicklinks {
            let n = l.name.to_lowercase();
            if let Some(rest) = q.strip_prefix(&format!("{n} ")) {
                if store::quicklink_argument(&l.link).is_some() {
                    ql.push(quicklink_item(l, Some(rest.to_string())));
                }
            }
        }
        let mut hits: Vec<(u8, f64, Item)> = all
            .into_iter()
            .filter_map(|it| {
                let tier = if self.alias_for(&it.id).as_deref() == Some(q) { 0 } else { match_tier(&it.title, &it.subtitle, q)? };
                Some((tier, self.data.score(&it.id), it))
            })
            .collect();
        hits.sort_by(|a, b| {
            // frecency first among good matches, then match quality, then shorter names
            let ga = (a.0 > 2) as u8;
            let gb = (b.0 > 2) as u8;
            ga.cmp(&gb)
                .then(b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                .then(a.0.cmp(&b.0))
                .then(a.2.title.len().cmp(&b.2.title.len()))
        });
        let mut results: Vec<Item> = ql;
        results.extend(hits.into_iter().take(40).map(|x| x.2));
        if results.is_empty() && q.chars().count() >= 4 {
            let mut words: Vec<String> = self.all_root_items().iter().map(|i| i.title.to_lowercase()).collect();
            words.extend(self.data.notes.iter().map(|n| n.title().to_lowercase()));
            words.extend(self.data.snippets.iter().map(|s| s.name.to_lowercase()));
            if let Some(s) = search::did_you_mean(q, &words) {
                out.push(Section {
                    title: format!("No matches for “{q}”"),
                    items: vec![Item {
                        id: String::new(),
                        title: format!("Did you mean “{s}”?"),
                        subtitle: String::new(),
                        accessory: String::new(),
                        icon: Icon::Row(RowIcon::Bare("search")),
                        act: Act::Suggest(s),
                    }],
                });
            }
        }
        out.push(Section { title: "Results".into(), items: results });
        if q.len() >= 2 {
            if self.file_cache.0 != q || self.file_cache.2 != self.files.count() {
                let hits = self.files.search(q, 60);
                self.file_cache = (q.to_string(), hits, self.files.count());
            }
            let files: Vec<Item> = self.file_cache.1.iter().take(5).map(|(n, p, d)| file_item(n, p, *d)).collect();
            if !files.is_empty() {
                out.push(Section { title: "Files".into(), items: files });
            }
        }
        out.push(Section {
            title: format!("Use “{}” with", self.query.trim()),
            items: vec![
                glyph_item("fallback.files", "Search Files", "Files", Module::Files, Act::Go(View::Files)),
                glyph_item("fallback.emoji", "Search Emoji & Symbols", "Emoji", Module::Emoji, Act::Go(View::Emoji)),
            ],
        });
        out
    }

    // ---------- doing things ----------

    fn run(&mut self, item: &Item, how: ActionId) {
        let act = item.act.clone();
        // actions that finish the job hand the keyboard back to the app behind
        let terminal = match (&act, how) {
            (Act::Go(_) | Act::CreateNote | Act::Suggest(_) | Act::Settings | Act::Update, _) => false,
            (_, ActionId::Delete | ActionId::ClearAll | ActionId::Edit | ActionId::Record) => false,
            (Act::Note(_), ActionId::Primary) => false,
            _ => true,
        };
        if !item.id.is_empty() && !matches!(how, ActionId::Delete | ActionId::ClearAll | ActionId::Edit | ActionId::Record) {
            self.data.visit(&item.id);
            self.dirty = true;
        }
        match (act, how) {
            (Act::Go(v), _) => {
                let carry = if v == View::Files || v == View::Emoji { self.query.clone() } else { String::new() };
                self.go(v);
                self.query = carry;
            }
            (Act::CreateNote, _) => self.create_note(),
            (Act::App(p), ActionId::Reveal) | (Act::File(p), ActionId::Reveal) => system::reveal(&p),
            (Act::App(p), ActionId::CopyPath) | (Act::File(p), ActionId::CopyPath) => {
                self.copy_and_close(&p.display().to_string(), "path")
            }
            (Act::App(p), _) => {
                system::open_path(&p);
                self.toast(format!("Opened {}", item.title), true);
            }
            (Act::File(p), ActionId::Secondary) => system::reveal(&p),
            (Act::File(p), _) => {
                system::open_path(&p);
                self.toast(format!("Opened {}", item.title), true);
            }
            (Act::Calc(v), _) => self.copy_and_close(&v, "answer"),
            (Act::Settings, _) => self.enter_panel(Panel::Settings(0)),
            (Act::Update, _) => self.install_update(),
            (Act::Suggest(s), _) => {
                self.query = s;
                self.sel = 0;
            }
            (Act::Win(i), ActionId::Record) => {
                if let Some((key, title)) = self.win_cmds.get(i).map(|c| (c.key, c.title)) {
                    let id = format!("window.{key}");
                    self.actions_open = false;
                    self.enter_panel(Panel::Settings(4));
                    self.settings_filter = title.to_string();
                    self.start_recording(&id);
                }
            }
            (Act::Win(i), _) => self.run_window(i),
            (Act::Quicklink(id, _), ActionId::Edit) => {
                let Some(l) = self.data.quicklinks.iter().find(|l| l.id == id).cloned() else { return };
                self.actions_open = false;
                self.go(View::CreateQuicklink);
                self.form.name = l.name;
                self.form.text = l.link;
                self.form.editing = Some(id);
            }
            (Act::Snippet(id), ActionId::Edit) => {
                let Some(s) = self.data.snippets.iter().find(|s| s.id == id).cloned() else { return };
                self.actions_open = false;
                self.go(View::CreateSnippet);
                self.form.name = s.name;
                self.form.text = s.text;
                self.form.keyword = s.keyword;
                self.form.editing = Some(id);
            }
            (Act::Quicklink(id, arg), ActionId::Delete) => {
                let _ = arg;
                self.data.quicklinks.retain(|l| l.id != id);
                self.dirty = true;
                self.toast("Quicklink deleted", true);
            }
            (Act::Quicklink(id, arg), how) => {
                let Some(l) = self.data.quicklinks.iter().find(|l| l.id == id).cloned() else { return };
                if how == ActionId::Secondary {
                    let url = match &arg {
                        Some(a) if !a.is_empty() => store::fill_quicklink(&l.link, a),
                        _ => l.link.clone(),
                    };
                    self.copy_and_close(&url, "link");
                    return;
                }
                let needs = store::quicklink_argument(&l.link);
                match (needs, arg) {
                    (Some(_), None) => {
                        self.arg.clear();
                        self.go(View::QuicklinkArg(id));
                    }
                    (_, a) => {
                        let target = store::fill_quicklink(&l.link, &a.unwrap_or_default());
                        system::open(&target);
                        self.toast(format!("Opened {}", l.name), true);
                        if matches!(self.view, View::QuicklinkArg(_)) {
                            self.back();
                        }
                    }
                }
            }
            (Act::Clip(i), ActionId::Delete) => {
                if i < self.data.clipboard.len() {
                    self.data.clipboard.remove(i);
                    self.dirty = true;
                    self.toast("Entry deleted", true);
                }
            }
            (Act::Clip(_), ActionId::ClearAll) => {
                self.data.clipboard.clear();
                self.dirty = true;
                self.toast("Clipboard history cleared", true);
            }
            (Act::Clip(i), how) => {
                let Some(text) = self.data.clipboard.get(i).map(|c| c.text.clone()) else { return };
                if (how == ActionId::Secondary) == self.data.prefs.paste_on_return {
                    self.copy_and_close(&text, "entry");
                } else {
                    self.paste(&text);
                }
            }
            (Act::Emoji(e), ActionId::Secondary) => self.copy_and_close(&e, "emoji"),
            (Act::Emoji(e), _) => self.paste(&e),
            (Act::Note(id), ActionId::Delete) => {
                self.data.notes.retain(|n| n.id != id);
                self.dirty = true;
                self.toast("Note deleted", true);
            }
            (Act::Note(id), ActionId::Secondary) => {
                if let Some(b) = self.data.notes.iter().find(|n| n.id == id).map(|n| n.body.clone()) {
                    self.copy_and_close(&b, "note");
                }
            }
            (Act::Note(id), _) => self.go(View::NoteEdit(id)),
            (Act::Snippet(id), ActionId::Delete) => {
                self.data.snippets.retain(|s| s.id != id);
                self.dirty = true;
                self.toast("Snippet deleted", true);
            }
            (Act::Snippet(id), how) => {
                let Some(s) = self.data.snippets.iter().find(|s| s.id == id).cloned() else { return };
                let (text, _) = store::expand_snippet(&s.text, &self.data.clipboard, &self.data.snippets, 0);
                if how == ActionId::Secondary {
                    self.copy_and_close(&text, "snippet");
                } else {
                    self.paste(&text);
                }
            }
        }
        if self.dirty {
            self.save();
        }
        if terminal && !matches!(self.view, View::QuicklinkArg(_) | View::NoteEdit(_)) && self.can_hide() {
            // the job is done: next time the line opens empty, at the top
            self.reset_to_root();
            self.hide_window();
        }
    }

    fn run_window(&mut self, i: usize) {
        let state = self.win_state.clone();
        let tx = self.tx.clone();
        let screens = platform::screen_areas();
        std::thread::spawn(move || {
            let cmds = winmgmt::commands();
            let Some(cmd) = cmds.get(i) else { return };
            let mut st = state.lock().unwrap();
            let _ = match winmgmt::execute(cmd, &mut st, &screens) {
                Ok(m) => tx.send(Msg::Toast(m, true)),
                Err(e) => tx.send(Msg::Toast(e, false)),
            };
        });
    }

    fn create_note(&mut self) {
        let t = store::now();
        let id = store::new_id();
        self.data.notes.push(store::Note { id: id.clone(), body: String::new(), created: t, modified: t });
        self.dirty = true;
        self.go(View::NoteEdit(id));
    }

    fn actions_for(&self, item: &Item) -> Vec<(&'static str, &'static str, ActionId)> {
        use ActionId::*;
        match &item.act {
            Act::App(_) => vec![("Open Application", "↵", Primary), ("Show in Finder", "⌘↵", Reveal), ("Copy Path", "⇧⌘C", CopyPath)],
            Act::File(_) => vec![("Open", "↵", Primary), ("Show in Finder", "⌘↵", Secondary), ("Copy Path", "⇧⌘C", CopyPath)],
            Act::Go(_) | Act::CreateNote => vec![("Open Command", "↵", Primary)],
            Act::Win(_) => vec![("Apply Layout", "↵", Primary), ("Record Shortcut", "⌘R", Record)],
            Act::Calc(_) => vec![("Copy Answer", "↵", Primary)],
            Act::Suggest(_) => vec![("Use Suggestion", "↵", Primary)],
            Act::Settings => vec![("Open Settings", "↵", Primary)],
            Act::Update => vec![("Install and Relaunch", "↵", Primary)],
            Act::Quicklink(..) => vec![("Open Quicklink", "↵", Primary), ("Copy Link", "⌘↵", Secondary), ("Edit Quicklink", "⌘E", Edit), ("Delete Quicklink", "⌃X", Delete)],
            Act::Clip(_) if !self.data.prefs.paste_on_return => vec![
                ("Copy to Clipboard", "↵", Primary),
                ("Paste to Active App", "⌘↵", Secondary),
                ("Delete Entry", "⌃X", Delete),
                ("Delete All Entries", "⌃⇧X", ClearAll),
            ],
            Act::Clip(_) => vec![
                ("Paste to Active App", "↵", Primary),
                ("Copy to Clipboard", "⌘↵", Secondary),
                ("Delete Entry", "⌃X", Delete),
                ("Delete All Entries", "⌃⇧X", ClearAll),
            ],
            Act::Emoji(_) => vec![("Paste Emoji", "↵", Primary), ("Copy Emoji", "⌘↵", Secondary)],
            Act::Note(_) => vec![("Open Note", "↵", Primary), ("Copy Note", "⌘↵", Secondary), ("Delete Note", "⌃X", Delete)],
            Act::Snippet(_) => vec![("Paste Snippet", "↵", Primary), ("Copy Snippet", "⌘↵", Secondary), ("Edit Snippet", "⌘E", Edit), ("Delete Snippet", "⌃X", Delete)],
        }
    }

    fn save_form(&mut self) {
        let fail = |app: &mut App, field: usize, msg: String| {
            app.form.error = msg;
            app.form.error_field = field;
        };
        let f = &self.form;
        match self.view {
            View::CreateSnippet => {
                let kw = f.keyword.trim().to_string();
                if f.name.trim().is_empty() {
                    return fail(self, 0, "Give the snippet a name".into());
                }
                if f.text.is_empty() {
                    return fail(self, 1, "The snippet is empty".into());
                }
                if f.text.chars().count() > 65_536 {
                    return fail(self, 1, "Snippet length limit exceeded".into());
                }
                if let Some(other) = self.data.snippets.iter().find(|s| !kw.is_empty() && s.keyword == kw && Some(&s.id) != f.editing.as_ref()) {
                    let msg = format!("“{kw}” already expands “{}”", other.name);
                    return fail(self, 2, msg);
                }
                let (name, text) = (f.name.trim().to_string(), f.text.clone());
                match f.editing.clone().and_then(|id| self.data.snippets.iter_mut().find(|s| s.id == id)) {
                    Some(s) => {
                        (s.name, s.text, s.keyword) = (name, text, kw);
                        self.toast("Snippet saved", true);
                    }
                    None => {
                        self.data.snippets.push(store::Snippet { id: store::new_id(), name, text, keyword: kw });
                        self.toast("Snippet created", true);
                    }
                }
            }
            View::CreateQuicklink => {
                if f.name.trim().is_empty() {
                    return fail(self, 0, "Give the quicklink a name".into());
                }
                if f.text.trim().is_empty() {
                    return fail(self, 1, "Add the link to open".into());
                }
                let (name, link) = (f.name.trim().to_string(), f.text.trim().to_string());
                match f.editing.clone().and_then(|id| self.data.quicklinks.iter_mut().find(|l| l.id == id)) {
                    Some(l) => {
                        (l.name, l.link) = (name, link);
                        self.toast("Quicklink saved", true);
                    }
                    None => {
                        self.data.quicklinks.push(store::Quicklink { id: store::new_id(), name, link });
                        self.toast("Quicklink created", true);
                    }
                }
            }
            _ => return,
        }
        self.save();
        self.back();
    }
}

fn file_item(name: &str, p: &std::path::Path, is_dir: bool) -> Item {
    Item {
        id: String::new(),
        title: name.into(),
        subtitle: system::home_relative(p.parent().unwrap_or(p)),
        accessory: String::new(),
        icon: if name.ends_with(".app") { Icon::App(name.trim_end_matches(".app").into()) } else { Icon::Row(if is_dir { RowIcon::Module(Module::Files) } else { RowIcon::Neutral("doc") }) },
        act: Act::File(p.to_path_buf()),
    }
}

fn quicklink_item(l: &store::Quicklink, arg: Option<String>) -> Item {
    Item {
        id: format!("quicklink.{}", l.id),
        title: l.name.clone(),
        subtitle: match &arg {
            Some(a) if !a.is_empty() => store::fill_quicklink(&l.link, a),
            _ => l.link.clone(),
        },
        accessory: "Quicklink".into(),
        icon: Icon::Row(RowIcon::Module(Module::Quicklinks)),
        act: Act::Quicklink(l.id.clone(), arg),
    }
}

/// The family a window command is listed under.
fn win_group(key: &str) -> &'static str {
    if key.ends_with("Half") {
        "Halves"
    } else if key.contains("Third") {
        "Thirds"
    } else if key.contains("Fourth") {
        "Fourths"
    } else if key.contains("Quarter") {
        "Quarters"
    } else if key.contains("Sixth") {
        "Sixths"
    } else if key.starts_with("move") || key.starts_with("nudge") || key.ends_with("Display") {
        "Move"
    } else {
        "Size"
    }
}

fn win_item(i: usize, c: &winmgmt::WinCmd) -> Item {
    Item {
        id: format!("window.{}", c.key),
        title: c.title.into(),
        subtitle: "Window Management".into(),
        accessory: "Command".into(),
        icon: Icon::Win(i),
        act: Act::Win(i),
    }
}

#[derive(PartialEq)]
enum ClipKind {
    Text,
    Link,
    Color(Color32),
}

fn clip_kind(t: &str) -> ClipKind {
    let s = t.trim();
    if (s.starts_with("http://") || s.starts_with("https://")) && !s.contains(char::is_whitespace) {
        return ClipKind::Link;
    }
    if let Some(h) = s.strip_prefix('#') {
        if (h.len() == 6 || h.len() == 3) && h.chars().all(|c| c.is_ascii_hexdigit()) {
            let full: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
            let v = u32::from_str_radix(&full, 16).unwrap_or(0);
            return ClipKind::Color(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
        }
    }
    ClipKind::Text
}

fn clip_item(i: usize, text: &str) -> Item {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let mut first: String = line.chars().take(120).collect();
    if line.chars().count() > 120 {
        first.push('…');
    }
    let icon = match clip_kind(text) {
        ClipKind::Link => Icon::Row(RowIcon::Neutral("link")),
        ClipKind::Color(c) => Icon::Row(RowIcon::Swatch(c)),
        ClipKind::Text => Icon::Row(RowIcon::Neutral(if text.trim().contains('\n') { "code" } else { "text" })),
    };
    Item { id: String::new(), title: first, subtitle: String::new(), accessory: String::new(), icon, act: Act::Clip(i) }
}

/// A section label with its count: "Today · 24".
fn counted(title: &str, n: usize) -> String {
    format!("{title} · {n}")
}

/// The first line of a note's body after its title, without markdown marks: the row's preview.
fn note_preview(body: &str) -> String {
    body.lines()
        .map(|l| l.trim().trim_start_matches('#').trim_start_matches(['-', '*']).trim().trim_start_matches("[ ]").trim_start_matches("[x]").trim())
        .filter(|l| !l.is_empty())
        .nth(1)
        .unwrap_or("")
        .to_string()
}

fn relative_time(ts: i64) -> String {
    let d = store::now() - ts;
    let local = |t: i64| chrono::DateTime::from_timestamp(t, 0).map(|t| t.with_timezone(&chrono::Local));
    if d < 60 {
        "Just now".into()
    } else if d < 3600 {
        format!("{} min", d / 60)
    } else if d < 86_400 {
        format!("{} h", d / 3600)
    } else {
        let (Some(then), Some(now)) = (local(ts), local(store::now())) else { return String::new() };
        let days = (now.date_naive() - then.date_naive()).num_days();
        if days == 1 {
            "Yesterday".into()
        } else if then.format("%Y").to_string() == now.format("%Y").to_string() {
            then.format("%b %-d").to_string()
        } else {
            then.format("%b %-d, %Y").to_string()
        }
    }
}


// ---------- the frame ----------

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save();
    }
}

impl App {
    /// One frame: input, then drawing. Everything eframe-specific stays in `update`.
    fn frame(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        self.image_budget.set(24);
        self.receive(ctx);
        if let Some(p) = self.pending_panel.take() {
            self.enter_panel(p);
        }
        if self.shot.is_none() {
            if !self.configured {
                self.configured = platform::configure_window();
                // configuring floats the window; on first launch onboarding is already open by then
                // and must stay a normal window, or System Settings opens behind it
                if self.configured && self.panel.is_some() {
                    platform::set_floating(false);
                    platform::set_panel_chrome(true);
                }
            }
            if ctx.input(|i| i.viewport().close_requested()) && self.panel.is_none() {
                self.quitting = true;
            }
            // clicking another app hides the launcher, like Spotlight
            let focused = ctx.input(|i| i.viewport().focused);
            if self.was_focused == Some(true) && focused == Some(false) && self.panel.is_none() {
                self.hide_window();
            }
            self.was_focused = focused;
        }
        if self.shot.is_some() {
            self.screenshot_step(ctx);
        } else if self.persist {
            self.maybe_check_updates();
        }

        let mut sections = self.sections();
        if self.view == View::Emoji {
            sections.clear();
        }
        let flat: Vec<Item> = sections.iter().flat_map(|s| s.items.iter().cloned()).collect();
        let emoji_list = if self.view == View::Emoji { self.emoji_list(ctx) } else { vec![] };
        let count = if self.view == View::Emoji { emoji_list.len() } else { flat.len() };
        if self.sel >= count {
            self.sel = count.saturating_sub(1);
        }
        let selected: Option<Item> = if self.view == View::Emoji {
            emoji_list.get(self.sel).map(|(e, n, _)| Item {
                id: format!("emoji.{e}"),
                title: n.to_string(),
                subtitle: String::new(),
                accessory: String::new(),
                icon: Icon::Row(RowIcon::Module(Module::Emoji)),
                act: Act::Emoji(e.to_string()),
            })
        } else {
            flat.get(self.sel).cloned()
        };
        if self.actions_open && selected.is_none() {
            self.actions_open = false;
        }

        if self.panel.is_some() {
            self.panel_frame(ctx);
        } else {
            self.keys(ctx, count, selected.as_ref());
            if self.panel.is_none() {
                self.fit_height(ctx, &sections, selected.as_ref());
            }
        }
        self.draw(ctx, &sections, &emoji_list, selected.as_ref());

        if self.dirty {
            self.save();
        }
        if self.toast.as_ref().map(|t| t.2.elapsed() < Duration::from_millis(2600)).unwrap_or(false) || !*self.files.done.read().unwrap() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn receive(&mut self, _ctx: &egui::Context) {
        let mut new_clips = vec![];
        if let Some(rx) = &self.clip_rx {
            while let Ok(t) = rx.try_recv() {
                new_clips.push(t);
            }
        }
        for t in new_clips {
            if self.data.add_clip(t) {
                self.dirty = true;
                if self.view == View::Clipboard {
                    self.sel = 0;
                }
            }
        }
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Toast(m, ok) => {
                    // an error from a background job (window move, paste) brings the launcher back to say so
                    if !ok && self.can_hide() && !platform::is_active() {
                        platform::show();
                        self.hidden_at = None;
                    }
                    self.toast(m, ok);
                }
                Msg::Checked(result, asked) => self.checked(result, asked),
                Msg::InstallFailed(e) => {
                    self.update = updater::UpdateState::Failed(e.clone());
                    self.toast(format!("Update failed. {e}"), false);
                }
                Msg::Installed => {
                    // the new version opens once this process is gone
                    self.quitting = true;
                    self.save();
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        while let Ok(sig) = self.signals.try_recv() {
            match sig {
                platform::Signal::Hidden => {
                    self.hidden_at = Some(Instant::now());
                    self.was_focused = None;
                }
                platform::Signal::Shown => {
                    // the setting may have changed while Wispbar was hidden
                    ui::motion::set_reduced(platform::reduce_motion());
                    // back after a while: start fresh at the top
                    if self.hidden_at.is_some_and(|t| t.elapsed() > Duration::from_secs(90)) {
                        self.reset_to_root();
                    }
                    self.hidden_at = None;
                    self.focus_search = true;
                }
                platform::Signal::TogglePressed => self.toggle_pressed(),
                platform::Signal::MenuOpen => {
                    if self.panel.is_some() {
                        self.leave_panel(true);
                    } else {
                        self.reset_to_root();
                        self.hidden_at = None;
                        self.focus_search = true;
                    }
                }
                platform::Signal::MenuSettings => {
                    self.hidden_at = None;
                    self.enter_panel(Panel::Settings(0));
                }
                platform::Signal::Quit => {
                    self.quitting = true;
                    self.save();
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                platform::Signal::Open(_) if self.panel.is_some() => {}
                platform::Signal::Open(module) => {
                    self.reset_to_root();
                    let v = module_view(module);
                    if let Some(v) = v {
                        self.go(v);
                    }
                    self.hidden_at = None;
                }
            }
        }
    }

    /// A system-drawn image (icon, emoji) as a texture, `pt` points square. Drawn once and cached;
    /// at most a couple of dozen new ones per frame so opening a long list never stalls.
    fn system_image(&self, key: String, pt: f32, draw: impl FnOnce(u32) -> Option<Vec<u8>>) -> Option<egui::TextureId> {
        if let Some(t) = self.images.borrow().get(&key) {
            return t.as_ref().map(|t| t.id());
        }
        if self.image_budget.get() == 0 {
            self.ctx.request_repaint();
            return None;
        }
        self.image_budget.set(self.image_budget.get() - 1);
        let px = (pt * self.ctx.pixels_per_point()).ceil().max(1.0) as u32;
        let tex = draw(px).map(|rgba| {
            let img = egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], &rgba);
            self.ctx.load_texture(key.clone(), img, egui::TextureOptions::LINEAR)
        });
        let id = tex.as_ref().map(|t| t.id());
        self.images.borrow_mut().insert(key, tex);
        id
    }

    /// The Finder icon for an app, folder or file. Documents share one icon per extension.
    fn file_icon(&self, path: &std::path::Path) -> Option<egui::TextureId> {
        let is_bundle = path.extension().is_some_and(|e| e == "app");
        let key = if is_bundle {
            format!("path:{}", path.display())
        } else if path.is_dir() {
            "dir".to_string()
        } else {
            format!("ext:{}", path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default())
        };
        self.system_image(key, ICON, |px| platform::file_icon(path, px))
    }

    /// A colour emoji drawn by the system, if this platform can.
    fn emoji_texture(&self, e: &str) -> Option<egui::TextureId> {
        if !platform::NATIVE_EMOJI {
            return None;
        }
        self.system_image(format!("emoji:{e}"), 32.0, |px| platform::emoji_image(e, px))
    }

    /// Hotkeys are registered, so hiding is safe: ⌘Space brings the launcher back.
    fn can_hide(&self) -> bool {
        self.shot.is_none() && self.hotkeys.is_some()
    }

    fn hide_window(&mut self) {
        if !self.can_hide() {
            return;
        }
        platform::hide();
        self.hidden_at = Some(Instant::now());
        self.actions_open = false;
        self.action_query.clear();
        self.was_focused = None;
    }

    fn reset_to_root(&mut self) {
        self.drop_empty_note();
        self.view = View::Root;
        self.stack.clear();
        self.query.clear();
        self.sel = 0;
        self.actions_open = false;
        self.action_query.clear();
        self.expanded = false;
        self.focus_search = true;
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        if self.frame >= 120 && !self.shot_sent {
            self.shot_sent = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let shots: Vec<Arc<egui::ColorImage>> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })
                .collect()
        });
        if let Some(img) = shots.first() {
            if let Some(path) = &self.shot {
                let [w, h] = img.size;
                let mut buf = Vec::with_capacity(w * h * 4);
                for p in &img.pixels {
                    buf.extend_from_slice(&p.to_srgba_unmultiplied());
                }
                if let Some(dir) = std::path::Path::new(path).parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Some(rgba) = image::RgbaImage::from_raw(w as u32, h as u32, buf) {
                    let _ = rgba.save(path);
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn emoji_list(&mut self, ctx: &egui::Context) -> Vec<(&'static str, &'static str, &'static str)> {
        if self.drawable_emoji.is_empty() {
            let font = FontId::proportional(30.0);
            self.drawable_emoji = if platform::NATIVE_EMOJI {
                emoji::EMOJI.to_vec()
            } else {
                ctx.fonts(|f| emoji::EMOJI.iter().copied().filter(|e| f.has_glyphs(&font, e.0)).collect())
            };
        }
        let q = self.query.trim().to_lowercase();
        let mut list: Vec<(&'static str, &'static str, &'static str)> = self
            .drawable_emoji
            .iter()
            .copied()
            .filter(|(_, n, _)| q.is_empty() || n.split_whitespace().any(|w| w.starts_with(&q)) || n.contains(&q))
            .collect();
        // used ones first by ranking, then the rest in catalogue order
        let score = |e: &str| self.data.score(&format!("emoji.{e}"));
        let mut used: Vec<_> = list.iter().copied().filter(|e| score(e.0) > 0.0).collect();
        used.sort_by(|a, b| score(b.0).partial_cmp(&score(a.0)).unwrap_or(std::cmp::Ordering::Equal));
        list.retain(|e| score(e.0) == 0.0);
        used.into_iter().map(|(e, n, _)| (e, n, "Frequently Used")).chain(list).collect()
    }

    fn keys(&mut self, ctx: &egui::Context, count: usize, selected: Option<&Item>) {
        let consume = |k: Key, m: Modifiers| ctx.input_mut(|i| i.consume_key(m, k));
        if consume(Key::Q, Modifiers::COMMAND) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if consume(Key::W, Modifiers::COMMAND) {
            if self.can_hide() {
                self.hide_window();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        if self.view.is_form() {
            if consume(Key::Escape, Modifiers::NONE) {
                self.back();
            } else if consume(Key::Enter, Modifiers::COMMAND) {
                self.save_form();
            }
            return;
        }
        if consume(Key::Comma, Modifiers::COMMAND) {
            self.enter_panel(Panel::Settings(0));
            return;
        }
        // ⌘N makes a new one in Notes, Snippets and Quicklinks
        if !self.actions_open && consume(Key::N, Modifiers::COMMAND) {
            match self.view {
                View::Notes => self.create_note(),
                View::Snippets => self.go(View::CreateSnippet),
                View::Quicklinks => self.go(View::CreateQuicklink),
                _ => {}
            }
            return;
        }
        // ⌥1–9 jumps to an emoji category
        if self.view == View::Emoji && !self.actions_open {
            let digits = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
            if let Some(n) = digits.iter().position(|k| consume(*k, Modifiers::ALT)) {
                // ⌥ digits also type a symbol; it isn't meant for the search line
                ctx.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Text(_))));
                let list = self.emoji_list(ctx);
                let starts: Vec<usize> = (0..list.len()).filter(|&i| i == 0 || list[i].2 != list[i - 1].2).collect();
                if let Some(&start) = starts.get(n) {
                    self.sel = start;
                    self.sel_moved = true;
                }
                return;
            }
        }
        if consume(Key::K, Modifiers::COMMAND) {
            self.actions_open = !self.actions_open && selected.is_some();
            self.action_sel = 0;
            self.action_query.clear();
            self.focus_search = true;
            return;
        }
        if self.actions_open {
            let Some(item) = selected else {
                self.actions_open = false;
                return;
            };
            let acts = self.filtered_actions(item);
            if self.action_sel >= acts.len() {
                self.action_sel = acts.len().saturating_sub(1);
            }
            if consume(Key::Escape, Modifiers::NONE) {
                self.actions_open = false;
                self.action_query.clear();
                self.focus_search = true;
            } else if nav_down(ctx) {
                self.action_sel = (self.action_sel + 1).min(acts.len().saturating_sub(1));
            } else if nav_up(ctx) {
                self.action_sel = self.action_sel.saturating_sub(1);
            } else if consume(Key::Enter, Modifiers::NONE) {
                if let Some(a) = acts.get(self.action_sel) {
                    self.actions_open = false;
                    self.action_query.clear();
                    let it = item.clone();
                    self.run(&it, a.2);
                }
            } else if let Some(how) = self.pressed_action(ctx, item) {
                // the shortcuts shown beside each action work here too
                self.actions_open = false;
                self.action_query.clear();
                let it = item.clone();
                self.run(&it, how);
            }
            return;
        }
        // ⇥ scopes the line: into the selected module, or the module whose alias was typed
        if consume(Key::Tab, Modifiers::NONE) {
            let q = self.query.trim().to_lowercase();
            let by_alias = self.commands().into_iter().find(|c| self.alias_for(&c.id).as_deref() == Some(q.as_str()) && matches!(c.act, Act::Go(_)));
            let target = match (selected.map(|s| &s.act), by_alias) {
                (_, Some(c)) => Some(c),
                (Some(Act::Go(_)), None) | (Some(Act::Suggest(_)), None) => selected.cloned(),
                _ => None,
            };
            if let Some(it) = target {
                let suggestion = matches!(it.act, Act::Suggest(_));
                self.run(&it, ActionId::Primary);
                if !suggestion {
                    self.query.clear();
                }
            }
            return;
        }
        // Space on an empty line opens the selected entry in place
        if self.query.is_empty() && View::expands(&self.view) && consume(Key::Space, Modifiers::NONE) {
            self.expanded = !self.expanded;
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Text(t) if t == " ")));
            self.sel_moved = true;
        }
        let cols = if self.view == View::Emoji { screens::EMOJI_COLS } else { 1 };
        let old = self.sel;
        if nav_down(ctx) && count > 0 {
            self.sel = (self.sel + cols).min(count - 1);
        }
        if nav_up(ctx) {
            self.sel = self.sel.saturating_sub(cols);
        }
        if cols > 1 {
            if (consume(Key::ArrowRight, Modifiers::NONE) || consume(Key::L, Modifiers::CTRL)) && count > 0 {
                self.sel = (self.sel + 1).min(count - 1);
            }
            if consume(Key::ArrowLeft, Modifiers::NONE) || consume(Key::H, Modifiers::CTRL) {
                self.sel = self.sel.saturating_sub(1);
            }
        }
        if self.sel != old {
            self.sel_moved = true;
        }
        if let Some(item) = selected {
            let it = item.clone();
            if consume(Key::Enter, Modifiers::COMMAND) {
                let how = self.actions_for(&it).iter().find(|a| a.2 == ActionId::Secondary || a.2 == ActionId::Reveal).map(|a| a.2);
                self.run(&it, how.unwrap_or(ActionId::Primary));
                return;
            }
            if consume(Key::Enter, Modifiers::NONE) {
                self.run(&it, ActionId::Primary);
                return;
            }
            if let Some(how) = self.pressed_action(ctx, &it) {
                self.run(&it, how);
                return;
            }
        }
        if consume(Key::Escape, Modifiers::NONE) {
            if !self.query.is_empty() && !matches!(self.view, View::QuicklinkArg(_)) {
                self.query.clear();
                self.sel = 0;
            } else if self.view != View::Root {
                self.back();
            } else {
                self.hide_window();
            }
        }
        // ⌫ on an empty line removes the scope token
        if self.view != View::Root && self.query.is_empty() && !matches!(self.view, View::QuicklinkArg(_)) {
            if ctx.input(|i| i.key_pressed(Key::Backspace)) {
                self.back();
            }
        }
    }
}

impl App {
    /// The action whose shortcut (as shown beside it, like "⌘E" or "⌃⇧X") was just pressed.
    /// Plain ↵ is left to the caller.
    fn pressed_action(&self, ctx: &egui::Context, it: &Item) -> Option<ActionId> {
        // longest first, so ⌃⇧X isn't taken for ⌃X
        let mut acts = self.actions_for(it);
        acts.sort_by_key(|a| std::cmp::Reverse(a.1.chars().count()));
        acts.into_iter().find(|a| a.1 != "↵" && shortcut_from_label(a.1).is_some_and(|(m, k)| consume_shortcut(ctx, m, k))).map(|a| a.2)
    }
}

/// "⇧⌘C" → (⇧⌘, C). None for labels that aren't a single key with modifiers.
fn shortcut_from_label(label: &str) -> Option<(Modifiers, Key)> {
    let mut m = Modifiers::NONE;
    let mut key = None;
    for c in label.chars() {
        match c {
            '⌘' => m = m | Modifiers::COMMAND,
            '⌃' => m = m | Modifiers::CTRL,
            '⌥' => m = m | Modifiers::ALT,
            '⇧' => m = m | Modifiers::SHIFT,
            '↵' => key = Some(Key::Enter),
            '⌫' => key = Some(Key::Backspace),
            c => key = Key::from_name(&c.to_uppercase().to_string()),
        }
    }
    key.map(|k| (m, k))
}

/// Like `consume_key`, but also catches ⌘C / ⌘X / ⌘V, which egui reports as clipboard events.
fn consume_shortcut(ctx: &egui::Context, m: Modifiers, k: Key) -> bool {
    ctx.input_mut(|i| {
        if i.consume_key(m, k) {
            return true;
        }
        if !m.command || !i.modifiers.matches_exact(m) {
            return false;
        }
        let before = i.events.len();
        i.events.retain(|e| {
            !matches!((e, k), (egui::Event::Copy, Key::C) | (egui::Event::Cut, Key::X) | (egui::Event::Paste(_), Key::V))
        });
        i.events.len() != before
    })
}

fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn human_size(b: u64) -> String {
    let units = ["bytes", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1000.0 && i < units.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} bytes")
    } else {
        format!("{v:.1} {}", units[i])
    }
}

// ---------- updates ----------
impl App {
    /// The "Update Wispbar" row, while a newer version is waiting.
    fn update_item(&self) -> Option<Item> {
        let updater::UpdateState::Available(r) = &self.update else { return None };
        Some(Item {
            id: "cmd.update".into(),
            title: format!("Update Wispbar to {}", r.version),
            subtitle: format!("You have {}", updater::CURRENT),
            accessory: String::new(),
            icon: Icon::Row(RowIcon::Neutral("download")),
            act: Act::Update,
        })
    }

    /// Checks shortly after launch, then every few hours, while the pref is on.
    fn maybe_check_updates(&mut self) {
        if !self.data.prefs.check_updates || matches!(self.update, updater::UpdateState::Checking | updater::UpdateState::Installing(_)) {
            return;
        }
        let due = match self.update_checked {
            None => true,
            Some(t) => t.elapsed() >= updater::CHECK_EVERY,
        };
        if due {
            self.check_updates(false);
        }
        self.ctx.request_repaint_after(Duration::from_secs(600));
    }

    /// `asked`: from Check Now, so "up to date" and errors are said out loud.
    fn check_updates(&mut self, asked: bool) {
        self.update_checked = Some(Instant::now());
        self.update = updater::UpdateState::Checking;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Checked(updater::check(), asked));
            ctx.request_repaint();
        });
    }

    fn checked(&mut self, result: Result<Option<updater::Release>, String>, asked: bool) {
        self.update = match result {
            Ok(Some(r)) => {
                if asked {
                    self.toast(format!("Wispbar {} is available", r.version), true);
                }
                updater::UpdateState::Available(r)
            }
            Ok(None) => {
                if asked {
                    self.toast(format!("Wispbar {} is the latest version", updater::CURRENT), true);
                }
                updater::UpdateState::UpToDate
            }
            Err(e) => {
                if asked {
                    self.toast(e.clone(), false);
                }
                updater::UpdateState::Failed(e)
            }
        };
    }

    fn install_update(&mut self) {
        let updater::UpdateState::Available(r) = self.update.clone() else { return };
        self.update = updater::UpdateState::Installing(r.version.clone());
        self.toast(format!("Installing Wispbar {}…", r.version), true);
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(match updater::install(&r) {
                Ok(()) => Msg::Installed,
                Err(e) => Msg::InstallFailed(e),
            });
            ctx.request_repaint();
        });
    }
}

impl App {
    /// Starts the file search scan once, when setup has asked for Files & Folders or is done.
    fn start_file_index(&mut self) {
        if !self.files_started {
            self.files_started = true;
            self.files = system::FileIndex::start();
            self.file_cache = (String::from("\u{0}"), vec![], 0);
        }
    }
}
