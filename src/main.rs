mod calc;
mod emoji;
mod store;
mod system;
mod winmgmt;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Id, Key, Layout, Modifiers, Rect, Sense,
    Stroke, StrokeKind, TextEdit, UiBuilder,
};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use store::Data;

// ---------- look (dark theme) ----------
const WIN_W: f32 = 750.0;
const WIN_H: f32 = 475.0;
const HEADER_H: f32 = 52.0;
const FOOTER_H: f32 = 42.0;
const ROW_H: f32 = 40.0;
const RADIUS: u8 = 12;

const BG: Color32 = Color32::from_rgb(28, 28, 30);
const BG_FOOTER: Color32 = Color32::from_rgb(34, 34, 37);
const FG: Color32 = Color32::from_rgb(238, 238, 240);
const FG60: Color32 = Color32::from_rgb(152, 152, 158);
const FG40: Color32 = Color32::from_rgb(108, 108, 114);
const LINE: Color32 = Color32::from_rgb(48, 48, 52);
const SELECT: Color32 = Color32::from_rgb(52, 52, 56);
const ACCENT: Color32 = Color32::from_rgb(255, 99, 99);

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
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
            Ok(Box::new(app))
        }),
    )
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
    fn hint(&self) -> &'static str {
        match self {
            View::Root => "Search for apps and commands…",
            View::Files => "Search files by name…",
            View::Emoji => "Search emoji & symbols…",
            View::Clipboard => "Type to filter entries…",
            View::Notes => "Search notes…",
            View::Snippets => "Search snippets…",
            View::Quicklinks => "Search quicklinks…",
            View::Windows => "Search window commands…",
            _ => "",
        }
    }
    fn is_form(&self) -> bool {
        matches!(self, View::NoteEdit(_) | View::CreateSnippet | View::CreateQuicklink)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Glyph {
    Search,
    Folder,
    File,
    Calc,
    Emoji,
    Clipboard,
    Note,
    NotePlus,
    Snippet,
    SnippetPlus,
    Link,
    LinkPlus,
    Window,
    Text,
}

#[derive(Clone)]
enum Icon {
    App(String),
    Glyph(Glyph, Color32),
    Win(usize),
    Swatch(Color32),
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
}

fn glyph_item(id: &str, title: &str, subtitle: &str, g: Glyph, c: Color32, act: Act) -> Item {
    Item {
        id: id.into(),
        title: title.into(),
        subtitle: subtitle.into(),
        accessory: "Command".into(),
        icon: Icon::Glyph(g, c),
        act,
    }
}

const RED: Color32 = Color32::from_rgb(235, 87, 87);
const ORANGE: Color32 = Color32::from_rgb(242, 153, 74);
const YELLOW: Color32 = Color32::from_rgb(230, 190, 60);
const GREEN: Color32 = Color32::from_rgb(76, 175, 110);
const BLUE: Color32 = Color32::from_rgb(64, 140, 240);
const PURPLE: Color32 = Color32::from_rgb(150, 110, 230);
const GRAY: Color32 = Color32::from_rgb(120, 120, 128);

/// The core commands shown in the root search.
fn core_commands() -> Vec<Item> {
    vec![
        glyph_item("cmd.files", "Search Files", "File Search", Glyph::Search, BLUE, Act::Go(View::Files)),
        glyph_item("cmd.emoji", "Search Emoji & Symbols", "Emoji & Symbols", Glyph::Emoji, YELLOW, Act::Go(View::Emoji)),
        glyph_item("cmd.clipboard", "Clipboard History", "Clipboard History", Glyph::Clipboard, RED, Act::Go(View::Clipboard)),
        glyph_item("cmd.notes", "Search Notes", "Notes", Glyph::Note, ORANGE, Act::Go(View::Notes)),
        glyph_item("cmd.note.create", "Create Note", "Notes", Glyph::NotePlus, ORANGE, Act::CreateNote),
        glyph_item("cmd.snippets", "Search Snippets", "Snippets", Glyph::Snippet, PURPLE, Act::Go(View::Snippets)),
        glyph_item("cmd.snippet.create", "Create Snippet", "Snippets", Glyph::SnippetPlus, PURPLE, Act::Go(View::CreateSnippet)),
        glyph_item("cmd.quicklinks", "Search Quicklinks", "Quicklinks", Glyph::Link, GREEN, Act::Go(View::Quicklinks)),
        glyph_item("cmd.quicklink.create", "Create Quicklink", "Quicklinks", Glyph::LinkPlus, GREEN, Act::Go(View::CreateQuicklink)),
        glyph_item("cmd.windows", "Window Management", "Window Management", Glyph::Window, BLUE, Act::Go(View::Windows)),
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
}

struct Form {
    name: String,
    text: String,
    keyword: String,
    error: String,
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
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, shot: Option<String>) -> App {
        setup_fonts(&cc.egui_ctx);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.selection.bg_fill = Color32::from_rgb(70, 90, 140);
        style.visuals.extreme_bg_color = Color32::from_rgb(40, 40, 44);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(44, 44, 48);
        style.visuals.text_cursor.stroke = Stroke::new(2.0, FG);
        style.spacing.item_spacing = vec2(8.0, 6.0);
        cc.egui_ctx.set_style(style);

        let (tx, rx) = channel();
        let clip_rx = if shot.is_none() { Some(system::watch_clipboard(cc.egui_ctx.clone())) } else { None };
        App {
            data: Data::load(),
            view: View::Root,
            stack: vec![],
            query: String::new(),
            sel: 0,
            sel_moved: false,
            focus_search: true,
            actions_open: false,
            action_sel: 0,
            toast: None,
            apps: system::scan_apps(),
            files: system::FileIndex::start(),
            file_cache: (String::from("\u{0}"), vec![], 0),
            win_cmds: winmgmt::commands(),
            win_state: Arc::new(Mutex::new(winmgmt::State::default())),
            clip_rx,
            clipboard: arboard::Clipboard::new().ok(),
            tx,
            rx,
            form: Form { name: String::new(), text: String::new(), keyword: String::new(), error: String::new() },
            arg: String::new(),
            shot,
            frame: 0,
            shot_sent: false,
            dirty: false,
            drawable_emoji: vec![],
        }
    }

    fn save(&mut self) {
        if self.shot.is_none() {
            self.data.save();
        }
        self.dirty = false;
    }

    fn toast(&mut self, s: impl Into<String>, ok: bool) {
        self.toast = Some((s.into(), ok, Instant::now()));
    }

    fn go(&mut self, v: View) {
        if v == View::CreateSnippet || v == View::CreateQuicklink {
            self.form = Form { name: String::new(), text: String::new(), keyword: String::new(), error: String::new() };
        }
        if v == View::Files {
            // keep the typed text: searching files from the root carries it over
        } else {
            self.query.clear();
        }
        self.stack.push(self.view.clone());
        self.view = v;
        self.sel = 0;
        self.actions_open = false;
        self.focus_search = true;
    }

    fn back(&mut self) {
        if let Some(v) = self.stack.pop() {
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
                let items = self.file_cache.1.iter().map(|(n, p, d)| file_item(n, p, *d)).collect();
                vec![Section { title: if q.is_empty() { String::new() } else { "Files".into() }, items }]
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
                vec![Section { title: "Today".into(), items: t }, Section { title: "Earlier".into(), items: older }]
            }
            View::Notes => {
                let mut notes = self.data.notes.clone();
                notes.sort_by(|a, b| b.modified.cmp(&a.modified));
                let items = notes
                    .iter()
                    .filter(|n| q.is_empty() || n.body.to_lowercase().contains(&q))
                    .map(|n| Item {
                        id: n.id.clone(),
                        title: n.title(),
                        subtitle: String::new(),
                        accessory: relative_time(n.modified),
                        icon: Icon::Glyph(Glyph::Note, ORANGE),
                        act: Act::Note(n.id.clone()),
                    })
                    .collect();
                vec![Section { title: "Notes".into(), items }]
            }
            View::Snippets => {
                let items = self
                    .data
                    .snippets
                    .iter()
                    .filter(|s| q.is_empty() || match_tier(&s.name, &format!("{} {}", s.keyword, s.text), &q).is_some())
                    .map(|s| Item {
                        id: format!("snippet.{}", s.id),
                        title: s.name.clone(),
                        subtitle: String::new(),
                        accessory: s.keyword.clone(),
                        icon: Icon::Glyph(Glyph::Snippet, PURPLE),
                        act: Act::Snippet(s.id.clone()),
                    })
                    .collect();
                vec![Section { title: "Snippets".into(), items }]
            }
            View::Quicklinks => {
                let items = self
                    .data
                    .quicklinks
                    .iter()
                    .filter(|l| q.is_empty() || match_tier(&l.name, &l.link, &q).is_some())
                    .map(|l| quicklink_item(l, None))
                    .collect();
                vec![Section { title: "Quicklinks".into(), items }]
            }
            View::Windows => {
                let items = self
                    .win_cmds
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| q.is_empty() || match_tier(c.title, c.desc, &q).is_some())
                    .map(|(i, c)| win_item(i, c))
                    .collect();
                vec![Section { title: "Commands".into(), items }]
            }
            View::QuicklinkArg(id) => {
                let items = self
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
        let mut items = core_commands();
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
            if !visited.is_empty() {
                out.push(Section { title: "Suggestions".into(), items: visited.into_iter().take(5).map(|x| x.1).collect() });
            }
            out.push(Section { title: "Commands".into(), items: core_commands() });
            return out;
        }
        let mut out = vec![];
        if let Some(r) = calc::evaluate(q) {
            out.push(Section {
                title: "Calculator".into(),
                items: vec![Item {
                    id: "calc".into(),
                    title: r.input.clone(),
                    subtitle: r.output.clone(),
                    accessory: format!("{}|{}", r.in_label, r.out_label),
                    icon: Icon::Glyph(Glyph::Calc, GRAY),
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
                let tier = match_tier(&it.title, &it.subtitle, q)?;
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
            title: format!("Use \"{}\" with…", self.query.trim()),
            items: vec![
                glyph_item("fallback.files", "Search Files", "File Search", Glyph::Search, BLUE, Act::Go(View::Files)),
                glyph_item("fallback.emoji", "Search Emoji & Symbols", "Emoji & Symbols", Glyph::Emoji, YELLOW, Act::Go(View::Emoji)),
            ],
        });
        out
    }

    // ---------- doing things ----------

    fn run(&mut self, item: &Item, how: ActionId) {
        let act = item.act.clone();
        if !item.id.is_empty() && how != ActionId::Delete && how != ActionId::ClearAll {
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
            (Act::Win(i), _) => self.run_window(i),
            (Act::Quicklink(id, arg), ActionId::Delete) => {
                let _ = arg;
                self.data.quicklinks.retain(|l| l.id != id);
                self.dirty = true;
                self.toast("Quicklink deleted", true);
            }
            (Act::Quicklink(id, arg), how) => {
                let Some(l) = self.data.quicklinks.iter().find(|l| l.id == id).cloned() else { return };
                if how == ActionId::Secondary {
                    self.copy_and_close(&l.link, "link");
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
                if how == ActionId::Secondary {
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
    }

    fn run_window(&mut self, i: usize) {
        let state = self.win_state.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let cmds = winmgmt::commands();
            let Some(cmd) = cmds.get(i) else { return };
            let mut st = state.lock().unwrap();
            let _ = match winmgmt::execute(cmd, &mut st) {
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

    fn actions_for(item: &Item) -> Vec<(&'static str, &'static str, ActionId)> {
        use ActionId::*;
        match &item.act {
            Act::App(_) => vec![("Open Application", "↵", Primary), ("Show in Finder", "⌘↵", Reveal), ("Copy Path", "⇧⌘C", CopyPath)],
            Act::File(_) => vec![("Open", "↵", Primary), ("Show in Finder", "⌘↵", Secondary), ("Copy Path", "⇧⌘C", CopyPath)],
            Act::Go(_) | Act::CreateNote => vec![("Open Command", "↵", Primary)],
            Act::Win(_) => vec![("Run Command", "↵", Primary)],
            Act::Calc(_) => vec![("Copy Answer", "↵", Primary)],
            Act::Quicklink(..) => vec![("Open Quicklink", "↵", Primary), ("Copy Link", "⌘↵", Secondary), ("Delete Quicklink", "⌃X", Delete)],
            Act::Clip(_) => vec![
                ("Paste to Active App", "↵", Primary),
                ("Copy to Clipboard", "⌘↵", Secondary),
                ("Delete Entry", "⌃X", Delete),
                ("Delete All Entries", "⌃⇧X", ClearAll),
            ],
            Act::Emoji(_) => vec![("Paste Emoji", "↵", Primary), ("Copy Emoji", "⌘↵", Secondary)],
            Act::Note(_) => vec![("Open Note", "↵", Primary), ("Copy Note", "⌘↵", Secondary), ("Delete Note", "⌃X", Delete)],
            Act::Snippet(_) => vec![("Paste Snippet", "↵", Primary), ("Copy Snippet", "⌘↵", Secondary), ("Delete Snippet", "⌃X", Delete)],
        }
    }

    fn save_form(&mut self) {
        let f = &self.form;
        match self.view {
            View::CreateSnippet => {
                if f.name.trim().is_empty() || f.text.is_empty() {
                    self.form.error = "Name and snippet are required".into();
                    return;
                }
                if f.text.chars().count() > 65_536 {
                    self.form.error = "Snippet length limit exceeded".into();
                    return;
                }
                self.data.snippets.push(store::Snippet {
                    id: store::new_id(),
                    name: f.name.trim().into(),
                    text: f.text.clone(),
                    keyword: f.keyword.trim().into(),
                });
                self.toast("Snippet created", true);
            }
            View::CreateQuicklink => {
                if f.name.trim().is_empty() || f.text.trim().is_empty() {
                    self.form.error = "Name and link are required".into();
                    return;
                }
                self.data.quicklinks.push(store::Quicklink { id: store::new_id(), name: f.name.trim().into(), link: f.text.trim().into() });
                self.toast("Quicklink created", true);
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
        icon: if name.ends_with(".app") { Icon::App(name.trim_end_matches(".app").into()) } else { Icon::Glyph(if is_dir { Glyph::Folder } else { Glyph::File }, if is_dir { BLUE } else { GRAY }) },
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
        icon: Icon::Glyph(Glyph::Link, GREEN),
        act: Act::Quicklink(l.id.clone(), arg),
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
    let first: String = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(70).collect();
    let icon = match clip_kind(text) {
        ClipKind::Link => Icon::Glyph(Glyph::Link, GREEN),
        ClipKind::Color(c) => Icon::Swatch(c),
        ClipKind::Text => Icon::Glyph(Glyph::Text, GRAY),
    };
    Item { id: String::new(), title: first, subtitle: String::new(), accessory: String::new(), icon, act: Act::Clip(i) }
}

fn relative_time(ts: i64) -> String {
    let d = store::now() - ts;
    if d < 60 {
        "Just now".into()
    } else if d < 3600 {
        format!("{} min ago", d / 60)
    } else if d < 86_400 {
        format!("{} h ago", d / 3600)
    } else {
        chrono::DateTime::from_timestamp(ts, 0)
            .map(|t| t.with_timezone(&chrono::Local).format("%-d %b %Y").to_string())
            .unwrap_or_default()
    }
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // Prefer a system UI font and a symbol font for key caps when they exist.
    let candidates = [
        ("ui", "/System/Library/Fonts/Supplemental/Arial.ttf"),
        ("ui", "/Library/Fonts/Arial.ttf"),
        ("ui", "C:\\Windows\\Fonts\\segoeui.ttf"),
    ];
    for (name, path) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, name.into());
            break;
        }
    }
    for path in ["/System/Library/Fonts/Apple Symbols.ttf", "C:\\Windows\\Fonts\\seguisym.ttf"] {
        if let Ok(bytes) = std::fs::read(path) {
            fonts.font_data.insert("symbols".into(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts.families.get_mut(&FontFamily::Proportional).unwrap().push("symbols".into());
            fonts.families.get_mut(&FontFamily::Monospace).unwrap().push("symbols".into());
            break;
        }
    }
    ctx.set_fonts(fonts);
}

// ---------- drawing helpers ----------

fn app_color(name: &str) -> Color32 {
    let palette = [RED, ORANGE, YELLOW, GREEN, BLUE, PURPLE, Color32::from_rgb(60, 180, 190), Color32::from_rgb(220, 90, 160)];
    let h = name.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
    palette[(h % palette.len() as u32) as usize]
}

fn draw_glyph(p: &egui::Painter, r: Rect, g: Glyph, c: Color32) {
    let s = Stroke::new(1.5, Color32::WHITE);
    p.rect_filled(r, CornerRadius::same(5), c);
    let r = r.shrink(4.5);
    let w = Color32::WHITE;
    match g {
        Glyph::Search => {
            p.circle_stroke(r.center() - vec2(1.5, 1.5), r.width() * 0.32, s);
            p.line_segment([r.center() + vec2(2.0, 2.0), r.right_bottom()], s);
        }
        Glyph::Folder | Glyph::File => {
            if g == Glyph::Folder {
                p.rect_filled(Rect::from_min_max(r.left_top() + vec2(0.0, 2.0), r.right_bottom()), CornerRadius::same(2), w);
            } else {
                let page = r.shrink2(vec2(r.width() * 0.15, 0.0));
                p.rect_filled(page, CornerRadius::same(2), w);
                let fold = r.width() * 0.3;
                p.add(egui::Shape::convex_polygon(
                    vec![page.right_top() - vec2(fold, 0.0), page.right_top(), page.right_top() + vec2(0.0, fold)],
                    c,
                    Stroke::NONE,
                ));
            }
        }
        Glyph::Calc => {
            p.rect_stroke(r.shrink2(vec2(1.5, 0.0)), CornerRadius::same(2), s, StrokeKind::Inside);
            p.line_segment([r.left_top() + vec2(4.0, 4.0), r.right_top() + vec2(-4.0, 4.0)], s);
        }
        Glyph::Emoji => {
            p.circle_stroke(r.center(), r.width() * 0.48, s);
            p.circle_filled(r.center() + vec2(-2.5, -1.5), 1.1, w);
            p.circle_filled(r.center() + vec2(2.5, -1.5), 1.1, w);
            p.line_segment([r.center() + vec2(-2.5, 2.5), r.center() + vec2(2.5, 2.5)], s);
        }
        Glyph::Clipboard => {
            p.rect_stroke(r.shrink2(vec2(1.5, 0.0)), CornerRadius::same(2), s, StrokeKind::Inside);
            p.rect_filled(Rect::from_center_size(r.center_top(), vec2(5.0, 3.0)), CornerRadius::same(1), w);
        }
        Glyph::Note | Glyph::NotePlus | Glyph::Text => {
            for i in 0..3 {
                let y = r.top() + 2.0 + i as f32 * 3.5;
                p.line_segment([pos2(r.left() + 1.0, y), pos2(r.right() - 1.0 - i as f32 * 2.0, y)], s);
            }
            if g == Glyph::NotePlus {
                p.circle_filled(r.right_bottom() - vec2(1.0, 1.0), 3.0, w);
            }
        }
        Glyph::Snippet | Glyph::SnippetPlus => {
            p.line_segment([r.left_center() + vec2(4.0, -4.0), r.left_center()], s);
            p.line_segment([r.left_center(), r.left_center() + vec2(4.0, 4.0)], s);
            p.line_segment([r.right_center() + vec2(-4.0, -4.0), r.right_center()], s);
            p.line_segment([r.right_center(), r.right_center() + vec2(-4.0, 4.0)], s);
            if g == Glyph::SnippetPlus {
                p.circle_filled(r.center(), 2.0, w);
            }
        }
        Glyph::Link | Glyph::LinkPlus => {
            p.circle_stroke(r.center() + vec2(-2.0, 2.0), 3.0, s);
            p.circle_stroke(r.center() + vec2(2.0, -2.0), 3.0, s);
            if g == Glyph::LinkPlus {
                p.circle_filled(r.right_bottom(), 2.5, w);
            }
        }
        Glyph::Window => {
            p.rect_stroke(r, CornerRadius::same(2), s, StrokeKind::Inside);
            p.rect_filled(Rect::from_min_max(r.min, pos2(r.center().x, r.max.y)), CornerRadius::same(2), w);
        }
    }
}

/// A small screen with the window's target region, worked out with the real layout math.
fn draw_win_icon(p: &egui::Painter, r: Rect, cmd: &winmgmt::WinCmd, big: bool) {
    let frame = r;
    p.rect_filled(frame, CornerRadius::same(if big { 8 } else { 4 }), Color32::from_rgb(58, 58, 64));
    let inner = frame.shrink(if big { 6.0 } else { 2.5 });
    let screen = winmgmt::R::new(0.0, 0.0, 1000.0, 1000.0);
    let win = winmgmt::R::new(300.0, 300.0, 400.0, 400.0);
    let mut st = winmgmt::State::default();
    let settings = winmgmt::Settings { step: 120.0, ..winmgmt::SETTINGS };
    let screens = [screen, winmgmt::R::new(1000.0, 0.0, 1000.0, 1000.0)];
    let target = match cmd.kind {
        winmgmt::Kind::Restore => Some(winmgmt::R::new(150.0, 200.0, 500.0, 450.0)),
        _ => winmgmt::compute(cmd, "preview", win, &screens, &settings, &mut st),
    };
    let to_rect = |t: winmgmt::R| {
        let sx = inner.width() / 1000.0;
        let sy = inner.height() / 1000.0;
        Rect::from_min_size(
            pos2(inner.left() + (t.x as f32).clamp(0.0, 1000.0) * sx, inner.top() + t.y as f32 * sy),
            vec2((t.w as f32).min(1000.0) * sx, t.h as f32 * sy),
        )
        .intersect(inner)
    };
    let moves = matches!(cmd.kind, winmgmt::Kind::Smaller | winmgmt::Kind::Larger | winmgmt::Kind::Nudge(_) | winmgmt::Kind::Move(_) | winmgmt::Kind::Center | winmgmt::Kind::Restore | winmgmt::Kind::Display(_));
    if moves {
        p.rect_stroke(to_rect(win), CornerRadius::same(2), Stroke::new(1.0, Color32::from_gray(140)), StrokeKind::Inside);
    }
    if let Some(t) = target {
        let t = if matches!(cmd.kind, winmgmt::Kind::Display(_)) { winmgmt::R::new(t.x - 1000.0 + 500.0, t.y, t.w * 0.5, t.h) } else { t };
        p.rect_filled(to_rect(t), CornerRadius::same(2), Color32::WHITE);
    }
}

fn paint_icon(p: &egui::Painter, r: Rect, icon: &Icon, cmds: &[winmgmt::WinCmd]) {
    match icon {
        Icon::App(name) => {
            let c = app_color(name);
            p.rect_filled(r, CornerRadius::same(5), c);
            let letter: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            p.text(r.center(), Align2::CENTER_CENTER, letter, FontId::proportional(12.0), Color32::WHITE);
        }
        Icon::Glyph(g, c) => draw_glyph(p, r, *g, *c),
        Icon::Win(i) => {
            if let Some(c) = cmds.get(*i) {
                draw_win_icon(p, r, c, false);
            }
        }
        Icon::Swatch(c) => {
            p.rect_filled(r.shrink(1.0), CornerRadius::same(5), *c);
            p.rect_stroke(r.shrink(1.0), CornerRadius::same(5), Stroke::new(1.0, LINE), StrokeKind::Inside);
        }
    }
}

fn key_cap(ui: &mut egui::Ui, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.into(), FontId::proportional(12.0), FG60);
    let size = vec2(galley.size().x + 10.0, 20.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(4), Color32::from_rgb(52, 52, 56));
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, FG60);
}

// ---------- the frame ----------

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame += 1;
        self.receive(ctx);
        if self.shot.is_some() {
            self.screenshot_step(ctx);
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
                icon: Icon::Glyph(Glyph::Emoji, YELLOW),
                act: Act::Emoji(e.to_string()),
            })
        } else {
            flat.get(self.sel).cloned()
        };

        self.keys(ctx, count, selected.as_ref());

        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            let full = ui.max_rect();
            let painter = ui.painter().clone();
            painter.rect_filled(full, CornerRadius::same(RADIUS), BG);
            let header = Rect::from_min_size(full.min, vec2(full.width(), HEADER_H));
            let footer = Rect::from_min_max(pos2(full.left(), full.bottom() - FOOTER_H), full.max);
            let body = Rect::from_min_max(pos2(full.left(), header.bottom()), pos2(full.right(), footer.top()));
            painter.line_segment([header.left_bottom(), header.right_bottom()], Stroke::new(1.0, LINE));
            painter.rect_filled(footer, CornerRadius { nw: 0, ne: 0, sw: RADIUS, se: RADIUS }, BG_FOOTER);
            painter.line_segment([footer.left_top(), footer.right_top()], Stroke::new(1.0, LINE));

            // let the window be dragged from the footer
            let drag = ui.interact(footer, Id::new("drag_footer"), Sense::click_and_drag());
            if drag.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }

            ui.scope_builder(UiBuilder::new().max_rect(header.shrink2(vec2(16.0, 0.0))), |ui| self.draw_header(ui));
            ui.scope_builder(UiBuilder::new().max_rect(body), |ui| match self.view.clone() {
                View::Emoji => self.draw_emoji(ui, &emoji_list),
                View::NoteEdit(id) => self.draw_note_editor(ui, &id),
                View::CreateSnippet | View::CreateQuicklink => self.draw_form(ui),
                v => {
                    let detail = matches!(v, View::Clipboard | View::Files | View::Snippets | View::Notes);
                    self.draw_list(ui, &sections, detail, selected.as_ref());
                }
            });
            ui.scope_builder(UiBuilder::new().max_rect(footer.shrink2(vec2(12.0, 0.0))), |ui| self.draw_footer(ui, selected.as_ref()));

            if self.actions_open {
                if let Some(it) = &selected {
                    self.draw_actions(ctx, full, it);
                }
            }
        });

        if self.dirty {
            self.save();
        }
        if self.toast.as_ref().map(|t| t.2.elapsed() < Duration::from_millis(2600)).unwrap_or(false) || !*self.files.done.read().unwrap() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save();
    }
}

impl App {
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
        while let Ok(Msg::Toast(m, ok)) = self.rx.try_recv() {
            self.toast(m, ok);
        }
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
            self.drawable_emoji = ctx.fonts(|f| emoji::EMOJI.iter().copied().filter(|e| f.has_glyphs(&font, e.0)).collect());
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
        if consume(Key::Q, Modifiers::COMMAND) || consume(Key::W, Modifiers::COMMAND) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.view.is_form() {
            if consume(Key::Escape, Modifiers::NONE) {
                if let View::NoteEdit(id) = &self.view {
                    let id = id.clone();
                    // an empty new note isn't kept
                    self.data.notes.retain(|n| n.id != id || !n.body.trim().is_empty());
                    self.dirty = true;
                }
                self.back();
            } else if consume(Key::Enter, Modifiers::COMMAND) {
                self.save_form();
            }
            return;
        }
        if consume(Key::K, Modifiers::COMMAND) {
            self.actions_open = !self.actions_open && selected.is_some();
            self.action_sel = 0;
            return;
        }
        if self.actions_open {
            let Some(item) = selected else {
                self.actions_open = false;
                return;
            };
            let acts = App::actions_for(item);
            if consume(Key::Escape, Modifiers::NONE) {
                self.actions_open = false;
            } else if consume(Key::ArrowDown, Modifiers::NONE) {
                self.action_sel = (self.action_sel + 1).min(acts.len().saturating_sub(1));
            } else if consume(Key::ArrowUp, Modifiers::NONE) {
                self.action_sel = self.action_sel.saturating_sub(1);
            } else if consume(Key::Enter, Modifiers::NONE) {
                if let Some(a) = acts.get(self.action_sel) {
                    self.actions_open = false;
                    let it = item.clone();
                    self.run(&it, a.2);
                }
            }
            return;
        }
        let cols = if self.view == View::Emoji { 8 } else { 1 };
        let old = self.sel;
        if consume(Key::ArrowDown, Modifiers::NONE) && count > 0 {
            self.sel = (self.sel + cols).min(count - 1);
        }
        if consume(Key::ArrowUp, Modifiers::NONE) {
            self.sel = self.sel.saturating_sub(cols);
        }
        if cols > 1 {
            if consume(Key::ArrowRight, Modifiers::NONE) && count > 0 {
                self.sel = (self.sel + 1).min(count - 1);
            }
            if consume(Key::ArrowLeft, Modifiers::NONE) {
                self.sel = self.sel.saturating_sub(1);
            }
        }
        if self.sel != old {
            self.sel_moved = true;
        }
        if let Some(item) = selected {
            let it = item.clone();
            if consume(Key::Enter, Modifiers::COMMAND) {
                let has_secondary = App::actions_for(&it).iter().any(|a| a.2 == ActionId::Secondary || a.2 == ActionId::Reveal);
                let how = App::actions_for(&it).iter().find(|a| a.2 == ActionId::Secondary || a.2 == ActionId::Reveal).map(|a| a.2);
                self.run(&it, if has_secondary { how.unwrap() } else { ActionId::Primary });
                return;
            }
            if consume(Key::Enter, Modifiers::NONE) {
                self.run(&it, ActionId::Primary);
                return;
            }
            if consume(Key::X, Modifiers::CTRL | Modifiers::SHIFT) && matches!(it.act, Act::Clip(_)) {
                self.run(&it, ActionId::ClearAll);
                return;
            }
            if consume(Key::X, Modifiers::CTRL) && App::actions_for(&it).iter().any(|a| a.2 == ActionId::Delete) {
                self.run(&it, ActionId::Delete);
                return;
            }
            if consume(Key::C, Modifiers::COMMAND | Modifiers::SHIFT) {
                if let Act::App(p) | Act::File(p) = &it.act {
                    self.copy_and_close(&p.display().to_string(), "path");
                }
            }
        }
        if consume(Key::Escape, Modifiers::NONE) {
            if !self.query.is_empty() && !matches!(self.view, View::QuicklinkArg(_)) {
                self.query.clear();
                self.sel = 0;
            } else if self.view != View::Root {
                self.back();
            }
        }
        if self.view != View::Root && self.query.is_empty() && !matches!(self.view, View::QuicklinkArg(_)) {
            if ctx.input(|i| i.key_pressed(Key::Backspace)) {
                self.back();
            }
        }
    }

    fn draw_header(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            if self.view != View::Root {
                let (r, resp) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::click());
                ui.painter().rect_filled(r, CornerRadius::same(6), if resp.hovered() { SELECT } else { Color32::from_rgb(44, 44, 48) });
                ui.painter().text(r.center(), Align2::CENTER_CENTER, "←", FontId::proportional(15.0), FG);
                if resp.clicked() {
                    self.back();
                    return;
                }
                ui.add_space(4.0);
            }
            match self.view.clone() {
                View::NoteEdit(_) | View::CreateSnippet | View::CreateQuicklink => {
                    ui.label(egui::RichText::new(self.view.title()).size(16.0).color(FG));
                }
                View::QuicklinkArg(id) => {
                    let link = self.data.quicklinks.iter().find(|l| l.id == id).cloned();
                    if let Some(l) = link {
                        ui.label(egui::RichText::new(&l.name).size(16.0).color(FG));
                        ui.add_space(6.0);
                        let hint = store::quicklink_argument(&l.link).unwrap_or_default();
                        let resp = ui.add(
                            TextEdit::singleline(&mut self.arg)
                                .id(Id::new("arg"))
                                .hint_text(hint)
                                .font(FontId::proportional(15.0))
                                .desired_width(220.0),
                        );
                        if self.focus_search {
                            resp.request_focus();
                            self.focus_search = false;
                        }
                    }
                }
                _ => {
                    let before = self.query.clone();
                    let resp = ui.add(
                        TextEdit::singleline(&mut self.query)
                            .id(Id::new("search"))
                            .frame(false)
                            .hint_text(egui::RichText::new(self.view.hint()).color(FG40))
                            .font(FontId::proportional(18.0))
                            .text_color(FG)
                            .desired_width(ui.available_width() - if self.view == View::Root { 0.0 } else { 140.0 }),
                    );
                    if self.focus_search || (!resp.has_focus() && !self.actions_open) {
                        resp.request_focus();
                        self.focus_search = false;
                    }
                    if self.query != before {
                        self.sel = 0;
                    }
                    if self.view != View::Root {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(egui::RichText::new(self.view.title()).size(13.0).color(FG40));
                        });
                    }
                }
            }
        });
    }

    fn draw_footer(&mut self, ui: &mut egui::Ui, selected: Option<&Item>) {
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            let toast = self.toast.as_ref().filter(|t| t.2.elapsed() < Duration::from_millis(2600)).cloned();
            if let Some((msg, ok, _)) = toast {
                let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                ui.painter().circle_filled(r.center(), 6.0, if ok { GREEN } else { RED });
                ui.painter().text(r.center(), Align2::CENTER_CENTER, if ok { "✓" } else { "!" }, FontId::proportional(10.0), Color32::WHITE);
                ui.label(egui::RichText::new(msg).size(13.0).color(FG60));
            } else {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(r, CornerRadius::same(5), ACCENT);
                p.line_segment([r.left_bottom() + vec2(5.0, -5.0), r.right_top() + vec2(-5.0, 5.0)], Stroke::new(2.0, Color32::WHITE));
                let label = match (&self.view, selected) {
                    (View::Root, _) => "Wispbar".to_string(),
                    (View::Emoji, Some(it)) => title_case(&it.title),
                    (v, _) => v.title().to_string(),
                };
                ui.label(egui::RichText::new(label).size(13.0).color(FG60));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.view.is_form() {
                    if let View::NoteEdit(_) = self.view {
                        key_cap(ui, "esc");
                        ui.label(egui::RichText::new("Done").size(13.0).color(FG));
                    } else {
                        key_cap(ui, "↵");
                        key_cap(ui, "⌘");
                        ui.label(egui::RichText::new(format!("{}", self.view.title().replace("Create", "Save"))).size(13.0).color(FG));
                    }
                    return;
                }
                if let Some(item) = selected {
                    key_cap(ui, "K");
                    key_cap(ui, "⌘");
                    ui.label(egui::RichText::new("Actions").size(13.0).color(FG60));
                    let (r, _) = ui.allocate_exact_size(vec2(1.0, 16.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::ZERO, LINE);
                    key_cap(ui, "↵");
                    let primary = App::actions_for(item).first().map(|a| a.0).unwrap_or("Open");
                    ui.label(egui::RichText::new(primary).size(13.0).color(FG));
                }
            });
        });
    }

    fn draw_list(&mut self, ui: &mut egui::Ui, sections: &[Section], detail: bool, selected: Option<&Item>) {
        let full = ui.max_rect();
        let list_rect = if detail { Rect::from_min_max(full.min, pos2(full.left() + full.width() * 0.38, full.bottom())) } else { full };
        let mut clicked: Option<(usize, bool)> = None;
        ui.scope_builder(UiBuilder::new().max_rect(list_rect.shrink2(vec2(8.0, 0.0))), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add_space(6.0);
                let mut idx = 0;
                let total: usize = sections.iter().map(|s| s.items.len()).sum();
                if total == 0 {
                    ui.add_space(70.0);
                    ui.vertical_centered(|ui| {
                        let msg = match &self.view {
                            View::Files if self.query.trim().is_empty() => {
                                if *self.files.done.read().unwrap() {
                                    format!("Type to search {} files and folders", calc::fmt_num(self.files.count() as f64))
                                } else {
                                    format!("Indexing files… {}", calc::fmt_num(self.files.count() as f64))
                                }
                            }
                            View::Clipboard if self.data.clipboard.is_empty() => "Copy something to start your history".into(),
                            _ => "No Results".into(),
                        };
                        ui.label(egui::RichText::new(msg).size(14.0).color(FG60));
                    });
                }
                for s in sections {
                    if s.items.is_empty() {
                        continue;
                    }
                    if !s.title.is_empty() {
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(&s.title).size(12.0).color(FG60));
                        });
                        ui.add_space(2.0);
                    }
                    for it in &s.items {
                        let is_sel = idx == self.sel;
                        let calc = it.id == "calc";
                        let h = if calc { 96.0 } else { ROW_H };
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
                        if is_sel {
                            ui.painter().rect_filled(r, CornerRadius::same(8), SELECT);
                            if self.sel_moved {
                                resp.scroll_to_me(None);
                            }
                        } else if resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::same(8), Color32::from_rgb(38, 38, 41));
                        }
                        if calc {
                            paint_calc(ui.painter(), r, it);
                        } else {
                            self.paint_row(ui.painter(), r, it, detail);
                        }
                        if resp.clicked() {
                            clicked = Some((idx, resp.double_clicked() || !detail));
                        }
                        idx += 1;
                    }
                }
                ui.add_space(6.0);
            });
        });
        self.sel_moved = false;
        if let Some((i, run)) = clicked {
            self.sel = i;
            if run {
                let flat: Vec<&Item> = sections.iter().flat_map(|s| s.items.iter()).collect();
                if let Some(it) = flat.get(i) {
                    let it = (*it).clone();
                    self.run(&it, ActionId::Primary);
                }
            }
        }
        if detail {
            let d = Rect::from_min_max(pos2(list_rect.right(), full.top()), full.max);
            ui.painter().line_segment([d.left_top(), d.left_bottom()], Stroke::new(1.0, LINE));
            if let Some(it) = selected {
                ui.scope_builder(UiBuilder::new().max_rect(d.shrink2(vec2(18.0, 14.0))), |ui| self.draw_detail(ui, it));
            }
        }
    }

    fn paint_row(&self, p: &egui::Painter, r: Rect, it: &Item, compact: bool) {
        let icon = Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(20.0, 20.0));
        paint_icon(p, icon, &it.icon, &self.win_cmds);
        let mut x = icon.right() + 12.0;
        let right_limit = r.right() - 12.0;
        let acc_w = if it.accessory.is_empty() || compact && it.accessory.len() > 14 {
            0.0
        } else {
            let g = p.layout_no_wrap(it.accessory.clone(), FontId::proportional(13.0), FG40);
            let w = g.size().x;
            p.galley(pos2(right_limit - w, r.center().y - g.size().y / 2.0), g, FG40);
            w + 16.0
        };
        let max_title = (right_limit - acc_w - x).max(40.0);
        let title = p.layout(it.title.clone(), FontId::proportional(14.0), FG, f32::INFINITY);
        let title = if title.size().x > max_title {
            let mut s = it.title.clone();
            while s.chars().count() > 3 && p.layout_no_wrap(format!("{s}…"), FontId::proportional(14.0), FG).size().x > max_title {
                s.pop();
            }
            p.layout_no_wrap(format!("{s}…"), FontId::proportional(14.0), FG)
        } else {
            title
        };
        let tw = title.size().x;
        p.galley(pos2(x, r.center().y - title.size().y / 2.0), title, FG);
        x += tw + 10.0;
        if !it.subtitle.is_empty() && (!compact || matches!(it.act, Act::File(_))) {
            let room = right_limit - acc_w - x;
            if room > 40.0 {
                let mut s = it.subtitle.clone();
                let font = FontId::proportional(13.0);
                while s.chars().count() > 3 && p.layout_no_wrap(s.clone(), font.clone(), FG60).size().x > room {
                    s.pop();
                    if !s.ends_with('…') {
                        s.pop();
                        s.push('…');
                    }
                }
                let g = p.layout_no_wrap(s, font, FG60);
                p.galley(pos2(x, r.center().y - g.size().y / 2.0), g, FG60);
            }
        }
    }

    fn draw_detail(&mut self, ui: &mut egui::Ui, it: &Item) {
        let meta = |ui: &mut egui::Ui, k: &str, v: &str| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(k).size(13.0).color(FG60));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(egui::RichText::new(v).size(13.0).color(FG));
                });
            });
            let r = ui.available_rect_before_wrap();
            ui.painter().line_segment([pos2(r.left(), r.top()), pos2(r.right(), r.top())], Stroke::new(1.0, LINE));
            ui.add_space(2.0);
        };
        match &it.act {
            Act::Clip(i) => {
                let Some(c) = self.data.clipboard.get(*i).cloned() else { return };
                let kind = clip_kind(&c.text);
                let h = ui.available_height() - 120.0;
                egui::ScrollArea::vertical().max_height(h).id_salt("clip_detail").show(ui, |ui| {
                    if let ClipKind::Color(col) = kind {
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::same(10), col);
                    }
                    ui.label(egui::RichText::new(&c.text).family(FontFamily::Monospace).size(13.0).color(FG));
                });
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    let copied = chrono::DateTime::from_timestamp(c.copied_at, 0)
                        .map(|t| t.with_timezone(&chrono::Local).format("%-d %b %Y at %H:%M").to_string())
                        .unwrap_or_default();
                    meta(ui, "Copied", &copied);
                    meta(ui, "Words", &c.text.split_whitespace().count().to_string());
                    meta(ui, "Characters", &calc::fmt_num(c.text.chars().count() as f64));
                    let kind_name = match kind {
                        ClipKind::Link => "Link",
                        ClipKind::Color(_) => "Color",
                        ClipKind::Text => "Text",
                    };
                    meta(ui, "Content type", kind_name);
                    ui.label(egui::RichText::new("Information").size(12.0).color(FG60));
                });
            }
            Act::File(p) => {
                let md = std::fs::metadata(p).ok();
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                    paint_icon(ui.painter(), r, &it.icon, &self.win_cmds);
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new(&it.title).size(15.0).color(FG));
                });
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    if let Some(m) = &md {
                        if let Ok(t) = m.modified() {
                            let t: chrono::DateTime<chrono::Local> = t.into();
                            meta(ui, "Modified", &t.format("%-d %b %Y at %H:%M").to_string());
                        }
                        if m.is_file() {
                            meta(ui, "Size", &human_size(m.len()));
                        }
                    }
                    meta(ui, "Kind", if md.as_ref().map(|m| m.is_dir()).unwrap_or(false) { "Folder" } else { "File" });
                    meta(ui, "Where", &system::home_relative(p.parent().unwrap_or(p)));
                    ui.label(egui::RichText::new("Metadata").size(12.0).color(FG60));
                });
            }
            Act::Snippet(id) => {
                let Some(s) = self.data.snippets.iter().find(|s| &s.id == id).cloned() else { return };
                let (preview, _) = store::expand_snippet(&s.text, &self.data.clipboard, &self.data.snippets, 0);
                ui.label(egui::RichText::new(preview).family(FontFamily::Monospace).size(13.0).color(FG));
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    meta(ui, "Characters", &s.text.chars().count().to_string());
                    meta(ui, "Keyword", if s.keyword.is_empty() { "—" } else { &s.keyword });
                    meta(ui, "Name", &s.name);
                    ui.label(egui::RichText::new("Information").size(12.0).color(FG60));
                });
            }
            Act::Note(id) => {
                let Some(n) = self.data.notes.iter().find(|n| &n.id == id).cloned() else { return };
                egui::ScrollArea::vertical().id_salt("note_detail").show(ui, |ui| render_markdown(ui, &n.body));
            }
            _ => {}
        }
    }

    fn draw_emoji(&mut self, ui: &mut egui::Ui, list: &[(&'static str, &'static str, &'static str)]) {
        let full = ui.max_rect().shrink2(vec2(14.0, 6.0));
        let mut clicked = None;
        ui.scope_builder(UiBuilder::new().max_rect(full), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let cols = 8usize;
                let cell = (ui.available_width() - 4.0) / cols as f32;
                let mut i = 0;
                let mut start = 0;
                while start < list.len() {
                    let cat = list[start].2;
                    let end = list[start..].iter().position(|e| e.2 != cat).map(|p| start + p).unwrap_or(list.len());
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(cat).size(12.0).color(FG60));
                    for row in list[start..end].chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            for (e, _, _) in row {
                                let (r, resp) = ui.allocate_exact_size(vec2(cell, cell * 0.82), Sense::click());
                                let rr = r.shrink(3.0);
                                if i == self.sel {
                                    ui.painter().rect_filled(rr, CornerRadius::same(10), SELECT);
                                    ui.painter().rect_stroke(rr, CornerRadius::same(10), Stroke::new(1.5, FG60), StrokeKind::Inside);
                                    if self.sel_moved {
                                        resp.scroll_to_me(None);
                                    }
                                } else {
                                    ui.painter().rect_filled(rr, CornerRadius::same(10), Color32::from_rgb(36, 36, 39));
                                }
                                ui.painter().text(rr.center(), Align2::CENTER_CENTER, *e, FontId::proportional(30.0), FG);
                                if resp.clicked() {
                                    clicked = Some(i);
                                }
                                i += 1;
                            }
                        });
                    }
                    start = end;
                }
                if list.is_empty() {
                    ui.add_space(70.0);
                    ui.vertical_centered(|ui| ui.label(egui::RichText::new("No Emoji Found").size(14.0).color(FG60)));
                }
            });
        });
        self.sel_moved = false;
        if let Some(i) = clicked {
            self.sel = i;
        }
    }

    fn draw_note_editor(&mut self, ui: &mut egui::Ui, id: &str) {
        let Some(pos) = self.data.notes.iter().position(|n| n.id == id) else {
            self.back();
            return;
        };
        let r = ui.max_rect().shrink2(vec2(22.0, 14.0));
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let resp = ui.add(
                    TextEdit::multiline(&mut self.data.notes[pos].body)
                        .id(Id::new("note_body"))
                        .frame(false)
                        .font(FontId::proportional(15.0))
                        .text_color(FG)
                        .hint_text("Start writing…")
                        .desired_width(f32::INFINITY)
                        .desired_rows(14),
                );
                if self.focus_search {
                    resp.request_focus();
                    self.focus_search = false;
                }
                if resp.changed() {
                    self.data.notes[pos].modified = store::now();
                    self.dirty = true;
                }
            });
        });
    }

    fn draw_form(&mut self, ui: &mut egui::Ui) {
        let r = ui.max_rect().shrink2(vec2(40.0, 18.0));
        let is_snippet = self.view == View::CreateSnippet;
        let focus = std::mem::take(&mut self.focus_search);
        ui.scope_builder(UiBuilder::new().max_rect(r), |ui| {
            let label_w = 110.0;
            let row = |ui: &mut egui::Ui, label: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
                ui.horizontal_top(|ui| {
                    let (lr, _) = ui.allocate_exact_size(vec2(label_w, 24.0), Sense::hover());
                    ui.painter().text(lr.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, label, FontId::proportional(13.0), FG60);
                    add(ui);
                });
                ui.add_space(8.0);
            };
            let w = r.width() - label_w - 20.0;
            row(ui, "Name", &mut |ui| {
                let resp = ui.add(TextEdit::singleline(&mut self.form.name).desired_width(w).hint_text(if is_snippet { "Snippet name" } else { "Quicklink name" }));
                if focus {
                    resp.request_focus();
                }
            });
            if is_snippet {
                row(ui, "Snippet", &mut |ui| {
                    ui.add(TextEdit::multiline(&mut self.form.text).desired_width(w).desired_rows(6).font(FontId::monospace(13.0)));
                });
                row(ui, "Keyword", &mut |ui| {
                    ui.add(TextEdit::singleline(&mut self.form.keyword).desired_width(w).hint_text("Optional, e.g. !sig"));
                });
                ui.horizontal(|ui| {
                    ui.add_space(label_w);
                    ui.label(
                        egui::RichText::new("Placeholders: {clipboard} {cursor} {date} {time} {datetime} {uuid} {snippet name=\"…\"}")
                            .size(12.0)
                            .color(FG40),
                    );
                });
            } else {
                row(ui, "Link", &mut |ui| {
                    ui.add(TextEdit::singleline(&mut self.form.text).desired_width(w).hint_text("https://example.com/search?q={argument}"));
                });
                ui.horizontal(|ui| {
                    ui.add_space(label_w);
                    ui.label(
                        egui::RichText::new("Add {argument name=\"…\"} where typed text should go. Links, files and folders work.")
                            .size(12.0)
                            .color(FG40),
                    );
                });
            }
            if !self.form.error.is_empty() {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add_space(label_w);
                    ui.label(egui::RichText::new(&self.form.error).size(13.0).color(RED));
                });
            }
        });
    }

    fn draw_actions(&mut self, ctx: &egui::Context, full: Rect, item: &Item) {
        let acts = App::actions_for(item);
        let w = 300.0;
        let h = 44.0 + acts.len() as f32 * 34.0;
        let r = Rect::from_min_size(pos2(full.right() - w - 10.0, full.bottom() - FOOTER_H - h - 6.0), vec2(w, h));
        let mut run = None;
        egui::Area::new(Id::new("actions")).fixed_pos(r.min).order(egui::Order::Foreground).show(ctx, |ui| {
            let p = ui.painter();
            p.rect_filled(r.expand(1.0), CornerRadius::same(12), LINE);
            p.rect_filled(r, CornerRadius::same(11), Color32::from_rgb(36, 36, 39));
            ui.scope_builder(UiBuilder::new().max_rect(r.shrink(6.0)), |ui| {
                ui.label(egui::RichText::new(&item.title).size(12.0).color(FG60));
                ui.add_space(2.0);
                for (i, (label, key, id)) in acts.iter().enumerate() {
                    let (rr, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                    if i == self.action_sel {
                        ui.painter().rect_filled(rr, CornerRadius::same(6), SELECT);
                    }
                    let col = if *id == ActionId::Delete || *id == ActionId::ClearAll { RED } else { FG };
                    ui.painter().text(rr.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, *label, FontId::proportional(13.0), col);
                    ui.painter().text(rr.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, *key, FontId::proportional(12.0), FG60);
                    if resp.clicked() {
                        run = Some(*id);
                    }
                }
            });
        });
        if let Some(id) = run {
            self.actions_open = false;
            let it = item.clone();
            self.run(&it, id);
        }
    }
}

fn paint_calc(p: &egui::Painter, r: Rect, it: &Item) {
    let half = r.width() / 2.0;
    let (l_label, r_label) = it.accessory.split_once('|').unwrap_or(("", ""));
    let fit = |s: &str, max: f32| -> (String, f32) {
        let mut size = 26.0;
        while size > 13.0 && p.layout_no_wrap(s.into(), FontId::proportional(size), FG).size().x > max {
            size -= 1.0;
        }
        (s.into(), size)
    };
    for (i, (text, label)) in [(it.title.as_str(), l_label), (it.subtitle.as_str(), r_label)].iter().enumerate() {
        let cx = r.left() + half * (i as f32 + 0.5);
        let (t, size) = fit(text, half - 40.0);
        p.text(pos2(cx, r.top() + 38.0), Align2::CENTER_CENTER, t, FontId::proportional(size), FG);
        let mut lab: String = label.to_string();
        if lab.chars().count() > 44 {
            lab = lab.chars().take(42).collect::<String>() + "…";
        }
        let lr = Rect::from_center_size(pos2(cx, r.top() + 74.0), vec2((lab.len() as f32 * 6.5 + 18.0).min(half - 20.0), 20.0));
        p.rect_filled(lr, CornerRadius::same(10), Color32::from_rgb(60, 60, 66));
        p.text(lr.center(), Align2::CENTER_CENTER, lab, FontId::proportional(11.5), FG60);
    }
    let c = r.center() - vec2(0.0, 10.0);
    p.circle_filled(c, 13.0, Color32::from_rgb(60, 60, 66));
    p.text(c, Align2::CENTER_CENTER, "→", FontId::proportional(14.0), FG);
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

/// Very small markdown view: headings, bullets, tasks and plain lines.
fn render_markdown(ui: &mut egui::Ui, body: &str) {
    for line in body.lines() {
        let t = line.trim_end();
        if let Some(h) = t.strip_prefix("# ") {
            ui.label(egui::RichText::new(h).size(20.0).strong().color(FG));
        } else if let Some(h) = t.strip_prefix("## ") {
            ui.label(egui::RichText::new(h).size(17.0).strong().color(FG));
        } else if let Some(x) = t.strip_prefix("- [x] ").or_else(|| t.strip_prefix("- [X] ")) {
            ui.label(egui::RichText::new(format!("☑ {x}")).size(14.0).color(FG60).strikethrough());
        } else if let Some(x) = t.strip_prefix("- [ ] ") {
            ui.label(egui::RichText::new(format!("☐ {x}")).size(14.0).color(FG));
        } else if let Some(x) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            ui.label(egui::RichText::new(format!("•  {x}")).size(14.0).color(FG));
        } else if t.is_empty() {
            ui.add_space(6.0);
        } else {
            ui.label(egui::RichText::new(t).size(14.0).color(FG));
        }
    }
}
