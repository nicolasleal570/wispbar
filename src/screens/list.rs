//! The list: section labels, Ledger rows, the calculator's ledger line, and the selected entry
//! expanded in place under its row (Space) — this replaces the old 38% detail pane.

use crate::ui::components::*;
use crate::ui::motion;
use crate::ui::theme::*;
use crate::{clip_kind, human_size, relative_time, winmgmt, Act, App, ClipKind, Icon, Item, Section, View};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CornerRadius, Id, Rect, Sense, Stroke, StrokeKind, UiBuilder};
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};

const CALC_H: f32 = 84.0;
const META_H: f32 = 41.0;
const EXP_PAD: f32 = 12.0;
const MAX_LINES: usize = 8;

/// What an expanded entry shows.
enum Expansion {
    /// (line number for the first visual row of a source line, text)
    Clip { lines: Vec<(Option<usize>, String)>, color: Option<(Color32, String)>, meta: String },
    File { meta: String, path: String },
    Snippet { lines: Vec<String>, meta: String },
    Note { lines: Vec<String>, meta: String },
    Window { index: usize },
    Nothing,
}

fn first_lines(text: &str) -> Vec<String> {
    let mut v: Vec<String> = text.lines().take(MAX_LINES).map(|l| l.replace('\t', "    ")).collect();
    while v.last().is_some_and(|l| l.trim().is_empty()) {
        v.pop();
    }
    if v.is_empty() {
        v.push(String::new());
    }
    v
}

/// Clipboard text broken into rows that fit the expansion; long lines wrap instead of being cut.
fn wrap_clip(ctx: &egui::Context, text: &str, numbered: bool) -> Vec<(Option<usize>, String)> {
    let width = WIN_W - 46.0 - ROW_INSET - 2.0 * EXP_PAD - if numbered { 26.0 } else { 0.0 } - 2.0;
    let mut out = vec![];
    for (n, l) in text.lines().enumerate() {
        let l = l.replace('\t', "    ");
        if l.is_empty() {
            out.push((Some(n + 1), String::new()));
            continue;
        }
        // let the font decide where each visual row ends
        let mut job = LayoutJob::simple(l.clone(), mono(12.5), TEXT, width);
        job.wrap.break_anywhere = true;
        let g = ctx.fonts(|f| f.layout_job(job));
        for (k, row) in g.rows.iter().enumerate() {
            let t: String = row.glyphs.iter().map(|gl| gl.chr).collect();
            if !t.is_empty() || k == 0 {
                out.push((if k == 0 { Some(n + 1) } else { None }, t));
            }
        }
        if out.len() >= MAX_LINES {
            break;
        }
    }
    let more = out.len() > MAX_LINES || text.lines().count() > out.iter().filter(|l| l.0.is_some()).count();
    out.truncate(MAX_LINES);
    while out.last().is_some_and(|l| l.1.trim().is_empty()) && out.len() > 1 {
        out.pop();
    }
    if more {
        if let Some(last) = out.last_mut() {
            last.1.push_str(" …");
        }
    }
    if out.is_empty() {
        out.push((Some(1), String::new()));
    }
    out
}

/// A plain-words name for a file's type.
fn kind_name(p: &std::path::Path, is_dir: bool) -> String {
    if is_dir {
        return "Folder".into();
    }
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" => "PNG image",
        "jpg" | "jpeg" => "JPEG image",
        "gif" => "GIF image",
        "webp" => "WebP image",
        "heic" => "HEIC image",
        "svg" => "SVG image",
        "pdf" => "PDF document",
        "md" | "markdown" => "Markdown",
        "txt" => "Plain text",
        "rs" => "Rust source",
        "swift" => "Swift source",
        "js" | "mjs" => "JavaScript",
        "ts" | "tsx" => "TypeScript",
        "json" => "JSON",
        "toml" => "TOML",
        "yaml" | "yml" => "YAML",
        "html" => "HTML",
        "css" => "CSS",
        "py" => "Python",
        "go" => "Go source",
        "zip" => "ZIP archive",
        "dmg" => "Disk image",
        "mp4" | "mov" => "Video",
        "mp3" | "wav" | "m4a" => "Audio",
        "fig" => "Figma file",
        "docx" | "doc" => "Word document",
        "xlsx" | "xls" => "Excel workbook",
        "pptx" | "ppt" => "PowerPoint deck",
        "" => "File",
        _ => return format!("{} file", ext.to_uppercase()),
    }
    .into()
}

/// Target rectangle of a window command as fractions of the screen, using the real layout maths.
pub(crate) fn win_frac(cmd: &winmgmt::WinCmd) -> [f32; 4] {
    let screen = winmgmt::R::new(0.0, 0.0, 1000.0, 1000.0);
    let win = winmgmt::R::new(300.0, 300.0, 400.0, 400.0);
    let mut st = winmgmt::State::default();
    let settings = winmgmt::Settings { step: 120.0, ..winmgmt::SETTINGS };
    let screens = [screen, winmgmt::R::new(1000.0, 0.0, 1000.0, 1000.0)];
    let t = match cmd.kind {
        winmgmt::Kind::Restore => Some(winmgmt::R::new(150.0, 200.0, 500.0, 450.0)),
        winmgmt::Kind::Display(_) => Some(winmgmt::R::new(250.0, 250.0, 500.0, 500.0)),
        _ => winmgmt::compute(cmd, "preview", win, &screens, &settings, &mut st),
    };
    match t {
        Some(t) => {
            let x = (t.x as f32 / 1000.0).clamp(0.0, 1.0);
            let y = (t.y as f32 / 1000.0).clamp(0.0, 1.0);
            [x, y, (t.w as f32 / 1000.0).min(1.0 - x), (t.h as f32 / 1000.0).min(1.0 - y)]
        }
        None => [0.2, 0.2, 0.6, 0.6],
    }
}

fn domain(link: &str) -> String {
    let s = link.split("://").nth(1).unwrap_or(link);
    s.split('/').next().unwrap_or(s).trim_start_matches("www.").to_string()
}

impl App {
    fn expansion(&self, it: &Item) -> Expansion {
        match &it.act {
            Act::Clip(i) => {
                let Some(c) = self.data.clipboard.get(*i) else { return Expansion::Nothing };
                let lines_total = c.text.lines().count().max(1);
                let kind = clip_kind(&c.text);
                let (kind_name, color) = match kind {
                    ClipKind::Link => ("Link", None),
                    ClipKind::Color(col) => ("Colour", Some((col, c.text.trim().to_string()))),
                    ClipKind::Text => (if lines_total > 1 { "Text" } else { "Text" }, None),
                };
                let mut meta = vec![kind_name.to_string()];
                if lines_total > 1 {
                    meta.push(format!("{lines_total} lines"));
                }
                meta.push(format!("{} characters", crate::calc::fmt_num(c.text.chars().count() as f64)));
                meta.push(format!("Copied {}", relative_time(c.copied_at).to_lowercase()));
                let lines = if color.is_some() { vec![] } else { wrap_clip(&self.ctx, &c.text, lines_total > 1) };
                Expansion::Clip { lines, color, meta: meta.join(" · ") }
            }
            Act::File(p) => {
                let md = std::fs::metadata(p).ok();
                let mut meta = vec![kind_name(p, md.as_ref().is_some_and(|m| m.is_dir()))];
                if let Ok((w, h)) = image::image_dimensions(p) {
                    meta.push(format!("{w} × {h}"));
                }
                if let Some(m) = &md {
                    if m.is_file() {
                        meta.push(human_size(m.len()));
                    }
                    if let Ok(t) = m.modified() {
                        let t: chrono::DateTime<chrono::Local> = t.into();
                        meta.push(format!("Modified {}", t.format("%-d %b %Y at %H:%M")));
                    }
                }
                Expansion::File { meta: meta.join(" · "), path: crate::system::home_relative(p) }
            }
            Act::Snippet(id) => {
                let Some(s) = self.data.snippets.iter().find(|s| &s.id == id) else { return Expansion::Nothing };
                let n = s.text.matches('{').count();
                let mut meta = vec![format!("{} lines", s.text.lines().count().max(1))];
                if n > 0 {
                    meta.push(format!("{n} placeholder{}", if n == 1 { "" } else { "s" }));
                }
                meta.push(format!("{} characters", s.text.chars().count()));
                Expansion::Snippet { lines: first_lines(&s.text), meta: meta.join(" · ") }
            }
            Act::Note(id) => {
                let Some(n) = self.data.notes.iter().find(|n| &n.id == id) else { return Expansion::Nothing };
                let words = n.body.split_whitespace().count();
                Expansion::Note { lines: first_lines(&n.body), meta: format!("{words} words · Edited {}", relative_time(n.modified).to_lowercase()) }
            }
            Act::Win(i) => Expansion::Window { index: *i },
            _ => Expansion::Nothing,
        }
    }

    fn expansion_height(&self, it: &Item) -> f32 {
        match self.expansion(it) {
            Expansion::Clip { lines, color, .. } => EXP_PAD + lines.len() as f32 * 20.0 + if color.is_some() { 32.0 } else { 0.0 } + META_H,
            Expansion::File { .. } => EXP_PAD * 2.0 + 44.0,
            Expansion::Snippet { lines, .. } => EXP_PAD + lines.len() as f32 * 19.0 + META_H,
            Expansion::Note { lines, .. } => EXP_PAD + lines.len() as f32 * 22.0 + META_H,
            Expansion::Window { .. } => 118.0,
            Expansion::Nothing => 0.0,
        }
    }

    fn row_h(it: &Item) -> f32 {
        if it.id == "calc" {
            CALC_H
        } else {
            ROW_H
        }
    }

    pub(crate) fn list_height(&self, sections: &[Section]) -> f32 {
        let total: usize = sections.iter().map(|s| s.items.len()).sum();
        if total == 0 {
            return 200.0;
        }
        let mut h = 4.0 + 8.0;
        let mut idx = 0;
        for s in sections.iter().filter(|s| !s.items.is_empty()) {
            if !s.title.is_empty() {
                h += SECTION_H;
            }
            for it in &s.items {
                h += Self::row_h(it);
                if idx == self.sel && self.expanded {
                    let e = self.expansion_height(it);
                    if e > 0.0 {
                        h += e + 6.0;
                    }
                }
                idx += 1;
            }
        }
        h
    }

    /// Icon, text and right-hand details of a row.
    pub(crate) fn row_parts(&self, it: &Item) -> (RowIcon, String, Option<String>, String, bool) {
        let icon = match (&it.icon, &it.act) {
            (_, Act::App(path)) | (_, Act::File(path)) if self.file_icon(path).is_some() => RowIcon::Image(self.file_icon(path).unwrap()),
            (Icon::Row(r), _) => r.clone(),
            (Icon::App(name), _) => RowIcon::Letter(name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default()),
            (Icon::Win(i), _) => self.win_cmds.get(*i).map(|c| RowIcon::Layout(win_frac(c))).unwrap_or(RowIcon::Module(Module::Windows)),
        };
        let (subtitle, alias, accessory, mono) = match &it.act {
            Act::Clip(i) => {
                let t = self.data.clipboard.get(*i).map(|c| relative_time(c.copied_at)).unwrap_or_default();
                (String::new(), None, t, !matches!(it.icon, Icon::Row(RowIcon::Neutral("link"))))
            }
            Act::Snippet(_) => (String::new(), (!it.accessory.is_empty()).then(|| it.accessory.clone()), String::new(), false),
            Act::Note(_) => (String::new(), None, it.accessory.clone(), false),
            Act::Quicklink(_, arg) => (if arg.as_deref().is_some_and(|a| !a.is_empty()) { it.subtitle.clone() } else { domain(&it.subtitle) }, None, String::new(), false),
            Act::Win(_) if self.view == View::Windows => (String::new(), None, String::new(), false),
            _ => (it.subtitle.clone(), if self.data.prefs.show_aliases { self.alias_for(&it.id) } else { None }, String::new(), false),
        };
        (icon, subtitle, alias, accessory, mono)
    }

    pub(crate) fn draw_list(&mut self, ui: &mut egui::Ui, body: Rect, sections: &[Section], _selected: Option<&Item>) {
        let total: usize = sections.iter().map(|s| s.items.len()).sum();
        if total == 0 {
            self.draw_empty(ui, body);
            return;
        }
        let mut clicked: Option<(usize, bool)> = None;
        // the highlight glides between rows when the selection moves, but snaps when the list itself changes
        let list_key = format!("{:?}\u{0}{}", self.view, self.query);
        let snap = std::mem::replace(&mut self.glide_key, list_key) != self.glide_key;
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let w = ui.available_width();
                ui.add_space(4.0);
                let origin = ui.min_rect().top();
                let highlight = ui.painter().add(egui::Shape::Noop);
                let mut sel_rect: Option<Rect> = None;
                let mut idx = 0;
                for s in sections.iter().filter(|s| !s.items.is_empty()) {
                    if !s.title.is_empty() {
                        let (r, _) = ui.allocate_exact_size(vec2(w, SECTION_H), Sense::hover());
                        paint_section(ui.painter(), r, &s.title);
                    }
                    for it in &s.items {
                        let is_sel = idx == self.sel;
                        let (r, resp) = ui.allocate_exact_size(vec2(w, Self::row_h(it)), Sense::click());
                        if it.id == "calc" {
                            let (l, rr) = it.accessory.split_once('|').unwrap_or(("", ""));
                            paint_ledger_line(ui.painter(), r.shrink2(vec2(S4, 6.0)), &it.title, &it.subtitle, l, rr);
                        } else {
                            if is_sel {
                                sel_rect = Some(r);
                            } else if resp.hovered() {
                                paint_row_hover(ui.painter(), r);
                            }
                            let (icon, subtitle, alias, accessory, mono) = self.row_parts(it);
                            // a command's own system-wide shortcut shows on its row
                            let hk: Vec<String> = self.data.hotkeys.get(&it.id).map(|s| super::hotkeys::spec_keys(s)).unwrap_or_default();
                            let hk_refs: Vec<&str> = hk.iter().map(String::as_str).collect();
                            let spec = RowSpec {
                                title: &it.title,
                                subtitle: &subtitle,
                                alias: alias.as_deref(),
                                hotkey: &hk_refs,
                                accessory: &accessory,
                                mono,
                                destructive: false,
                            };
                            paint_row_content(ui.painter(), r, &icon, &spec, is_sel);
                        }
                        let spoken = [it.title.as_str(), it.subtitle.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
                        crate::ui::a11y::option(&resp, &spoken, is_sel);
                        if is_sel {
                            self.a11y_active = Some(resp.id);
                        }
                        if is_sel && self.sel_moved {
                            resp.scroll_to_me(None);
                        }
                        if resp.clicked() {
                            clicked = Some((idx, resp.double_clicked() || !View::expands(&self.view)));
                        }
                        if is_sel && self.expanded {
                            let h = self.expansion_height(it);
                            if h > 0.0 {
                                let (er, _) = ui.allocate_exact_size(vec2(w, h + 6.0), Sense::hover());
                                let inner = Rect::from_min_max(pos2(er.left() + 46.0, er.top()), pos2(er.right() - ROW_INSET, er.bottom() - 6.0));
                                // the entry opens with a short fade and a 4 pt drop
                                let t = motion::fade(ui.ctx(), Id::new("expansion"), true, motion::PANEL);
                                let mut p = ui.painter().clone();
                                p.multiply_opacity(t);
                                self.paint_expansion_content(&p, inner.translate(vec2(0.0, -motion::travel(t, 4.0))), it);
                            }
                        }
                        idx += 1;
                    }
                }
                if let Some(r) = sel_rect {
                    let ctx = ui.ctx().clone();
                    let secs = if snap { 0.0001 } else { motion::GLIDE };
                    let y = motion::glide(&ctx, Id::new("sel-glide-y"), r.top() - origin, secs);
                    let h = motion::glide(&ctx, Id::new("sel-glide-h"), r.height(), secs);
                    let at = Rect::from_min_size(pos2(r.left(), origin + y), vec2(r.width(), h));
                    ui.painter().set(highlight, egui::Shape::rect_filled(at.shrink2(vec2(ROW_INSET, 0.0)), CornerRadius::same(ROW_RADIUS), SELECT));
                }
                ui.add_space(8.0);
            });
        });
        self.sel_moved = false;
        if let Some((i, run)) = clicked {
            self.sel = i;
            if run {
                let flat: Vec<&Item> = sections.iter().flat_map(|s| s.items.iter()).collect();
                if let Some(it) = flat.get(i) {
                    let it = (*it).clone();
                    self.run(&it, crate::ActionId::Primary);
                }
            }
        }
    }

    fn paint_meta(p: &egui::Painter, r: Rect, top: f32, meta: &str) {
        let y = top + 10.0;
        p.line_segment([pos2(r.left() + EXP_PAD, y), pos2(r.right() - EXP_PAD, y)], Stroke::new(1.0, LINE));
        let g = line(p, meta, font(12.0, Weight::Regular), TEXT3, r.width() - 2.0 * EXP_PAD);
        p.galley(pos2(r.left() + EXP_PAD, y + 10.0 + 8.0 - g.size().y / 2.0), g, TEXT3);
    }

    fn paint_expansion_content(&self, p: &egui::Painter, r: Rect, it: &Item) {
        paint_expansion(p, r);
        let x = r.left() + EXP_PAD;
        let mut y = r.top() + EXP_PAD;
        let width = r.width() - 2.0 * EXP_PAD;
        match self.expansion(it) {
            Expansion::Clip { lines, color, meta } => {
                if let Some((col, hex)) = color {
                    let sw = Rect::from_min_size(pos2(x, y), vec2(56.0, 24.0));
                    p.rect_filled(sw, CornerRadius::same(5), col);
                    p.text(pos2(sw.right() + 10.0, sw.center().y), Align2::LEFT_CENTER, hex, mono(13.0), TEXT);
                    y += 32.0;
                }
                let numbered = lines.iter().filter(|l| l.0.is_some()).count() > 1;
                for (n, l) in lines.iter() {
                    let cy = y + 10.0;
                    let mut lx = x;
                    if numbered {
                        if let Some(n) = n {
                            p.text(pos2(lx + 14.0, cy), Align2::RIGHT_CENTER, n.to_string(), mono(12.0), DECOR);
                        }
                        lx += 26.0;
                    }
                    let g = line(p, l, mono(12.5), TEXT, x + width - lx);
                    p.galley(pos2(lx, cy - g.size().y / 2.0), g, TEXT);
                    y += 20.0;
                }
                Self::paint_meta(p, r, y, &meta);
            }
            Expansion::File { meta, path } => {
                let g = line(p, &meta, font(13.0, Weight::Regular), TEXT, width);
                p.galley(pos2(x, y + 11.0 - g.size().y / 2.0), g, TEXT);
                let g = line(p, &path, mono(12.0), TEXT2, width);
                p.galley(pos2(x, y + 33.0 - g.size().y / 2.0), g, TEXT2);
            }
            Expansion::Snippet { lines, meta } => {
                for l in &lines {
                    let mut job = placeholder_job(l, mono(12.5), width);
                    job.wrap = TextWrapping { max_width: width, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
                    let g = p.layout_job(job);
                    p.galley(pos2(x, y + 9.5 - g.size().y / 2.0), g, TEXT);
                    y += 19.0;
                }
                Self::paint_meta(p, r, y, &meta);
            }
            Expansion::Note { lines, meta } => {
                for l in &lines {
                    let t = l.trim_end();
                    let (text, fnt, color, strike, mark): (&str, _, _, bool, Option<bool>) = if let Some(h) = t.strip_prefix("# ") {
                        (h, font(15.0, Weight::Semibold), TEXT, false, None)
                    } else if let Some(h) = t.strip_prefix("## ") {
                        (h, font(13.5, Weight::Semibold), TEXT2, false, None)
                    } else if let Some(h) = t.strip_prefix("- [x] ").or_else(|| t.strip_prefix("- [X] ")) {
                        (h, font(13.0, Weight::Regular), TEXT3, true, Some(true))
                    } else if let Some(h) = t.strip_prefix("- [ ] ") {
                        (h, font(13.0, Weight::Regular), TEXT, false, Some(false))
                    } else {
                        (t, font(13.0, Weight::Regular), TEXT, false, None)
                    };
                    let cy = y + 11.0;
                    let mut lx = x;
                    if let Some(done) = mark {
                        let b = Rect::from_center_size(pos2(lx + 7.0, cy), vec2(14.0, 14.0));
                        if done {
                            p.rect_filled(b, CornerRadius::same(4), ACCENT);
                            crate::ui::glyph::paint(p, b.shrink(2.0), "check", ON_ACCENT, 3.0);
                        } else {
                            p.rect_stroke(b, CornerRadius::same(4), Stroke::new(1.5, LEADER), StrokeKind::Inside);
                        }
                        lx += 23.0;
                    }
                    let mut job = LayoutJob::single_section(
                        text.to_string(),
                        TextFormat {
                            font_id: fnt,
                            color,
                            strikethrough: if strike { Stroke::new(1.0, TEXT3) } else { Stroke::NONE },
                            ..Default::default()
                        },
                    );
                    job.wrap = TextWrapping::truncate_at_width(x + width - lx);
                    let g = p.layout_job(job);
                    p.galley(pos2(lx, cy - g.size().y / 2.0), g, color);
                    y += 22.0;
                }
                Self::paint_meta(p, r, y, &meta);
            }
            Expansion::Window { index } => {
                let Some(cmd) = self.win_cmds.get(index) else { return };
                let screen = Rect::from_min_size(pos2(x, r.top() + 12.0), vec2(150.0, 94.0));
                p.rect_filled(screen, CornerRadius::same(6), SUNK);
                p.rect_stroke(screen, CornerRadius::same(6), Stroke::new(1.0, EDGE), StrokeKind::Inside);
                let inner = screen.shrink(4.0);
                let f = win_frac(cmd);
                let t = Rect::from_min_size(
                    pos2(inner.left() + f[0] * inner.width(), inner.top() + f[1] * inner.height()),
                    vec2(f[2] * inner.width(), f[3] * inner.height()),
                );
                p.rect_filled(t, CornerRadius::same(3), ACCENT_SOFT);
                p.rect_stroke(t, CornerRadius::same(3), Stroke::new(1.5, ACCENT), StrokeKind::Inside);
                let tx = screen.right() + 16.0;
                let tw = r.right() - EXP_PAD - tx;
                let g = line(p, &format!("Front window → {}", cmd.title), font(13.5, Weight::Medium), TEXT, tw);
                p.galley(pos2(tx, screen.top() + 16.0 - g.size().y / 2.0), g, TEXT);
                let g = line(p, cmd.desc, font(12.5, Weight::Regular), TEXT2, tw);
                p.galley(pos2(tx, screen.top() + 40.0 - g.size().y / 2.0), g, TEXT2);
                if cmd.key.ends_with("Half") {
                    let g = line(p, "Repeat to cycle  ½ → ⅔ → ⅓", font(12.5, Weight::Regular), TEXT3, tw);
                    p.galley(pos2(tx, screen.top() + 62.0 - g.size().y / 2.0), g, TEXT3);
                }
            }
            Expansion::Nothing => {}
        }
    }

    fn draw_empty(&self, ui: &mut egui::Ui, body: Rect) {
        let p = ui.painter();
        let (title, sub) = match &self.view {
            View::Clipboard if self.data.clipboard.is_empty() => (
                "Nothing copied yet".to_string(),
                "Copy anything in any app and it shows up here, newest first.".to_string(),
            ),
            View::Files if self.query.trim().is_empty() => ("Search your files".to_string(), "Type part of a name. Desktop, Documents and Downloads are searched.".to_string()),
            View::Notes if self.data.notes.is_empty() => ("No notes yet".to_string(), "Use Create Note from the line to start one.".to_string()),
            View::Snippets if self.data.snippets.is_empty() => ("No snippets yet".to_string(), "Use Create Snippet from the line to add one.".to_string()),
            _ => (format!("No matches for “{}”", self.query.trim()), "Try fewer letters, or press esc to clear the line.".to_string()),
        };
        let c = body.center() - vec2(0.0, 18.0);
        if let Some(m) = super::view_module(&self.view) {
            module_square(p, Rect::from_center_size(c - vec2(0.0, 30.0), vec2(36.0, 36.0)), m);
        }
        p.text(c + vec2(0.0, 6.0), Align2::CENTER_CENTER, title, font(15.0, Weight::Regular), TEXT);
        let g = line(p, &sub, font(13.0, Weight::Regular), TEXT3, body.width() - 80.0);
        p.galley(pos2(c.x - g.size().x / 2.0, c.y + 30.0 - g.size().y / 2.0), g, TEXT3);
    }
}
