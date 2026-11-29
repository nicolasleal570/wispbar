//! Ledger components — the parts every screen is made of (see the Components, Icons and Keycaps boards).
//! Screens never pick colours or sizes themselves: they call these functions, which read `theme`.

use super::glyph::{self, STROKE_BARE, STROKE_IN_SQUARE, STROKE_KEY};
use super::glyphs::key_glyph;
use super::theme::*;
use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, CornerRadius, FontId, Galley, Painter, Pos2, Rect, Response, RichText, Sense,
    Shape, Stroke, StrokeKind, TextEdit, Ui,
};
use std::sync::Arc;

// ---------- helpers ----------

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a()))
}

/// One line of text cut with "…" at `max_w`.
pub fn line(p: &Painter, text: &str, font: FontId, color: Color32, max_w: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(max_w.max(1.0));
    p.layout_job(job)
}

fn draw_left_center(p: &Painter, g: Arc<Galley>, x: f32, cy: f32, color: Color32) -> f32 {
    let w = g.size().x;
    p.galley(pos2(x, cy - g.size().y / 2.0), g, color);
    w
}

/// Dotted leader joining a label and its value — the ledger motif.
pub fn leader(p: &Painter, x0: f32, x1: f32, y: f32, color: Color32) {
    if x1 - x0 > 6.0 {
        p.extend(Shape::dotted_line(&[pos2(x0, y), pos2(x1, y)], color, 3.0, 0.75));
    }
}

// ---------- module icons ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Module {
    Files,
    Emoji,
    Clipboard,
    Notes,
    Snippets,
    Quicklinks,
    Windows,
    Calc,
}

impl Module {
    pub const ALL: [Module; 8] = [
        Module::Files,
        Module::Emoji,
        Module::Clipboard,
        Module::Notes,
        Module::Snippets,
        Module::Quicklinks,
        Module::Windows,
        Module::Calc,
    ];
    pub fn color(self) -> Color32 {
        match self {
            Module::Files => MOD_FILES,
            Module::Emoji => MOD_EMOJI,
            Module::Clipboard => MOD_CLIPBOARD,
            Module::Notes => MOD_NOTES,
            Module::Snippets => MOD_SNIPPETS,
            Module::Quicklinks => MOD_QUICKLINKS,
            Module::Windows => MOD_WINDOWS,
            Module::Calc => MOD_CALC,
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Module::Files => "files",
            Module::Emoji => "emoji",
            Module::Clipboard => "clipboard",
            Module::Notes => "notes",
            Module::Snippets => "snippets",
            Module::Quicklinks => "quicklinks",
            Module::Windows => "windows",
            Module::Calc => "calc",
        }
    }
}

fn square_radius(size: f32) -> u8 {
    (size * 0.25).round() as u8
}

/// A coloured square with a white glyph: any glyph on any fill.
pub fn glyph_square(p: &Painter, rect: Rect, glyph_name: &'static str, fill: Color32, ink: Color32) {
    p.rect_filled(rect, CornerRadius::same(square_radius(rect.width())), fill);
    glyph::paint(p, rect.shrink(rect.width() * 0.18), glyph_name, ink, STROKE_IN_SQUARE);
}

/// The module's coloured square.
pub fn module_square(p: &Painter, rect: Rect, m: Module) {
    glyph_square(p, rect, m.glyph(), m.color(), ON_MODULE);
}

/// Placeholder for an app without an icon: a neutral square with its first letter.
pub fn letter_square(p: &Painter, rect: Rect, letter: &str, fill: Color32) {
    p.rect_filled(rect, CornerRadius::same(square_radius(rect.width())), fill);
    p.text(rect.center(), Align2::CENTER_CENTER, letter, font(rect.width() * 0.5, Weight::Semibold), ON_MODULE);
}

/// Mini display with a target rectangle; `frac` = x, y, w, h in 0..1.
pub fn layout_diagram(p: &Painter, rect: Rect, frac: [f32; 4], fill: Color32) {
    p.rect_filled(rect, CornerRadius::same(3), DIAGRAM_SCREEN);
    let inner = rect.shrink(2.0);
    let r = Rect::from_min_size(
        pos2(inner.left() + frac[0] * inner.width(), inner.top() + frac[1] * inner.height()),
        vec2((frac[2] * inner.width() - 1.0).max(1.0), (frac[3] * inner.height() - 1.0).max(1.0)),
    );
    p.rect_filled(r, CornerRadius::same(1), fill);
}

// ---------- keycaps ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyTone {
    /// Footer and header hints.
    Default,
    /// Hotkeys inside list rows.
    Quiet,
    /// What Return does on the selected row.
    Accent,
    /// Keys inside an accent button.
    OnAccent,
    /// Brief flash when the shortcut fires.
    Pressed,
}

struct KeyStyle {
    fill: Color32,
    glyph: Color32,
    top: Color32,
    bottom: Color32,
    ring: Color32,
}

fn key_style(t: KeyTone) -> KeyStyle {
    match t {
        KeyTone::Default => KeyStyle {
            fill: KEY_FILL,
            glyph: KEY_GLYPH,
            top: Color32::from_white_alpha(23),
            bottom: Color32::from_black_alpha(115),
            ring: Color32::from_black_alpha(140),
        },
        KeyTone::Quiet => KeyStyle {
            fill: KEY_FILL_QUIET,
            glyph: KEY_GLYPH_QUIET,
            top: Color32::from_white_alpha(15),
            bottom: Color32::from_black_alpha(102),
            ring: Color32::from_black_alpha(115),
        },
        KeyTone::Accent => KeyStyle {
            fill: ACCENT,
            glyph: ON_ACCENT,
            top: Color32::from_white_alpha(89),
            bottom: Color32::from_black_alpha(64),
            ring: Color32::from_black_alpha(128),
        },
        KeyTone::OnAccent => KeyStyle {
            fill: Color32::from_black_alpha(41),
            glyph: ON_ACCENT,
            top: Color32::from_white_alpha(56),
            bottom: Color32::from_black_alpha(46),
            ring: Color32::from_black_alpha(31),
        },
        KeyTone::Pressed => KeyStyle {
            fill: KEY_FILL_PRESSED,
            glyph: KEY_GLYPH,
            top: Color32::from_black_alpha(89),
            bottom: Color32::from_white_alpha(10),
            ring: Color32::from_black_alpha(140),
        },
    }
}

fn key_font(key: &str) -> FontId {
    if key.chars().count() > 1 {
        font(10.5, Weight::Medium)
    } else {
        font(11.5, Weight::Medium)
    }
}

/// Width of one keycap.
pub fn key_width(p: &Painter, key: &str) -> f32 {
    if key_glyph(key).is_some() || key.chars().count() == 1 {
        KEY_H
    } else {
        let g = p.layout_no_wrap(key.to_owned(), key_font(key), Color32::WHITE);
        (g.size().x + 10.0).max(KEY_H)
    }
}

/// Paints one keycap with its left edge at `left_center`; returns its width.
pub fn paint_key(p: &Painter, left_center: Pos2, key: &str, tone: KeyTone) -> f32 {
    let w = key_width(p, key);
    let r = Rect::from_min_size(pos2(left_center.x, left_center.y - KEY_H / 2.0), vec2(w, KEY_H));
    let st = key_style(tone);
    p.rect_filled(r, CornerRadius::same(KEY_RADIUS), st.fill);
    p.line_segment([pos2(r.left() + 3.0, r.top() + 0.5), pos2(r.right() - 3.0, r.top() + 0.5)], Stroke::new(1.0, st.top));
    p.line_segment([pos2(r.left() + 3.0, r.bottom() - 0.5), pos2(r.right() - 3.0, r.bottom() - 0.5)], Stroke::new(1.0, st.bottom));
    p.rect_stroke(r, CornerRadius::same(KEY_RADIUS), Stroke::new(0.5, st.ring), StrokeKind::Outside);
    if let Some(g) = key_glyph(key) {
        glyph::paint(p, Rect::from_center_size(r.center(), vec2(12.0, 12.0)), g, st.glyph, STROKE_KEY);
    } else {
        p.text(r.center(), Align2::CENTER_CENTER, key, key_font(key), st.glyph);
    }
    w
}

/// Width of a shortcut drawn as separate keycaps.
pub fn combo_width(p: &Painter, keys: &[&str]) -> f32 {
    keys.iter().map(|k| key_width(p, k)).sum::<f32>() + KEY_GAP * keys.len().saturating_sub(1) as f32
}

/// Paints a shortcut (one cap per key, 3 pt apart); returns its width.
pub fn paint_combo(p: &Painter, left_center: Pos2, keys: &[&str], tone: KeyTone) -> f32 {
    let mut x = left_center.x;
    for (i, k) in keys.iter().enumerate() {
        if i > 0 {
            x += KEY_GAP;
        }
        x += paint_key(p, pos2(x, left_center.y), k, tone);
    }
    x - left_center.x
}

// ---------- small marks ----------

/// Mono alias such as "cb", in a hairline chip.
pub fn paint_alias(p: &Painter, left_center: Pos2, alias: &str) -> f32 {
    let g = p.layout_no_wrap(alias.to_owned(), mono(11.0), TEXT2);
    let r = Rect::from_min_size(pos2(left_center.x, left_center.y - 8.0), vec2(g.size().x + 10.0, 16.0));
    p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, EDGE), StrokeKind::Inside);
    p.galley(pos2(r.left() + 5.0, r.center().y - g.size().y / 2.0), g, TEXT2);
    r.width()
}

/// Lime circle with a check, for confirmations.
pub fn paint_check(p: &Painter, center: Pos2, d: f32) {
    p.circle_filled(center, d / 2.0, ACCENT);
    glyph::paint(p, Rect::from_center_size(center, vec2(d * 0.7, d * 0.7)), "check", ON_ACCENT, 3.0);
}

// ---------- rows ----------

#[derive(Clone, Debug)]
pub enum RowIcon {
    Module(Module),
    /// Neutral square with a glyph (files, clipboard types).
    Neutral(&'static str),
    /// Bare action glyph in secondary grey (red when destructive).
    Bare(&'static str),
    Letter(String),
    Swatch(Color32),
    Layout([f32; 4]),
    /// A real icon drawn by the system (apps, files), already uploaded as a texture.
    Image(egui::TextureId),
}

#[derive(Clone, Debug, Default)]
pub struct RowSpec<'a> {
    pub title: &'a str,
    pub subtitle: &'a str,
    pub alias: Option<&'a str>,
    pub hotkey: &'a [&'a str],
    pub accessory: &'a str,
    pub mono: bool,
    pub destructive: bool,
}

pub fn paint_row_icon(p: &Painter, rect: Rect, icon: &RowIcon, destructive: bool, selected: bool) {
    match icon {
        RowIcon::Module(m) => module_square(p, rect, *m),
        RowIcon::Neutral(g) => glyph_square(p, rect, g, MOD_NEUTRAL, KEY_GLYPH),
        RowIcon::Bare(g) => glyph::paint(p, rect.shrink(2.0), g, if destructive { ERROR } else { TEXT2 }, STROKE_BARE),
        RowIcon::Letter(l) => letter_square(p, rect, l, MOD_NEUTRAL),
        RowIcon::Swatch(c) => {
            p.rect_filled(rect, CornerRadius::same(ICON_RADIUS), *c);
        }
        RowIcon::Image(t) => {
            p.image(*t, rect.expand(1.0), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        }
        RowIcon::Layout(f) => layout_diagram(
            p,
            Rect::from_center_size(rect.center(), vec2(26.0, 18.0)),
            *f,
            if selected { ACCENT } else { TEXT },
        ),
    }
}

/// One 40 pt row. `rect` spans the list width; the row draws itself 8 pt in from each side.
pub fn paint_row(p: &Painter, rect: Rect, icon: &RowIcon, spec: &RowSpec, selected: bool, hovered: bool) {
    if selected {
        paint_row_highlight(p, rect);
    } else if hovered {
        paint_row_hover(p, rect);
    }
    paint_row_content(p, rect, icon, spec, selected);
}

/// The selected row's background, on its own so a list can slide it between rows.
pub fn paint_row_highlight(p: &Painter, rect: Rect) {
    p.rect_filled(rect.shrink2(vec2(ROW_INSET, 0.0)), CornerRadius::same(ROW_RADIUS), SELECT);
}

pub fn paint_row_hover(p: &Painter, rect: Rect) {
    p.rect_filled(rect.shrink2(vec2(ROW_INSET, 0.0)), CornerRadius::same(ROW_RADIUS), mix(BG, SELECT, 0.5));
}

/// A row's icon, text and keys, without its background.
pub fn paint_row_content(p: &Painter, rect: Rect, icon: &RowIcon, spec: &RowSpec, selected: bool) {
    let bg = rect.shrink2(vec2(ROW_INSET, 0.0));
    let cy = bg.center().y;
    let icon_rect = Rect::from_center_size(pos2(bg.left() + 8.0 + ICON / 2.0, cy), vec2(ICON, ICON));
    paint_row_icon(p, icon_rect, icon, spec.destructive, selected);

    // right side, laid out from the right edge inwards
    let mut right = bg.right() - 8.0;
    if selected {
        right -= key_width(p, "↵");
        paint_key(p, pos2(right, cy), "↵", KeyTone::Accent);
        right -= S2;
    }
    if !spec.hotkey.is_empty() {
        right -= combo_width(p, spec.hotkey);
        paint_combo(p, pos2(right, cy), spec.hotkey, KeyTone::Quiet);
        right -= S2;
    }
    if !spec.accessory.is_empty() {
        let g = line(p, spec.accessory, font(12.0, Weight::Regular), TEXT3, 160.0);
        right -= g.size().x;
        draw_left_center(p, g, right, cy, TEXT3);
        right -= S2;
    }

    // left side
    let mut x = icon_rect.right() + 10.0;
    let avail = (right - x).max(40.0);
    let title_font = if spec.mono { mono(SIZE_MONO) } else { font(SIZE_ROW, Weight::Regular) };
    let title_color = if spec.destructive { ERROR } else { TEXT };
    let alias_w = spec.alias.map(|a| p.layout_no_wrap(a.to_owned(), mono(11.0), TEXT2).size().x + 10.0 + S2).unwrap_or(0.0);
    let title = line(p, spec.title, title_font, title_color, (avail - alias_w) * if spec.subtitle.is_empty() { 1.0 } else { 0.62 });
    x += draw_left_center(p, title, x, cy, title_color);
    if !spec.subtitle.is_empty() {
        x += S2;
        let sub = line(p, spec.subtitle, font(SIZE_SUB, Weight::Regular), TEXT3, (right - x - alias_w).max(10.0));
        x += draw_left_center(p, sub, x, cy, TEXT3);
    }
    if let Some(a) = spec.alias {
        x += S2;
        paint_alias(p, pos2(x, cy), a);
    }
}

/// Section label ("Suggestions"), bottom-aligned in a 28 pt band.
pub fn paint_section(p: &Painter, rect: Rect, title: &str) {
    p.text(pos2(rect.left() + S4, rect.bottom() - 6.0), Align2::LEFT_BOTTOM, title, font(SIZE_SECTION, Weight::Medium), TEXT3);
}

/// Background for an entry expanded in place under its row.
pub fn paint_expansion(p: &Painter, rect: Rect) {
    let r = CornerRadius { nw: 0, ne: 0, sw: ROW_RADIUS, se: ROW_RADIUS };
    p.rect_filled(rect, r, RAISED);
    p.rect_stroke(rect, r, Stroke::new(1.0, LINE), StrokeKind::Inside);
}

/// Calculator answer: input, dotted leader, answer in lime, and the Return key.
pub fn paint_ledger_line(p: &Painter, rect: Rect, input: &str, answer: &str, caption_l: &str, caption_r: &str) {
    p.rect_filled(rect, CornerRadius::same(8), SELECT);
    let big = mono(22.0);
    let small = font(SIZE_SECTION, Weight::Regular);
    let left = rect.left() + S4;
    let base = rect.center().y + 9.0;
    p.text(pos2(left, rect.top() + 14.0), Align2::LEFT_TOP, caption_l, small.clone(), TEXT3);
    let gi = p.layout_no_wrap(input.to_owned(), big.clone(), TEXT);
    let wi = gi.size().x;
    p.galley(pos2(left, base - gi.size().y / 2.0), gi, TEXT);
    let key_x = rect.right() - S4 - key_width(p, "↵");
    paint_key(p, pos2(key_x, base), "↵", KeyTone::Accent);
    let ga = p.layout_no_wrap(answer.to_owned(), big, ACCENT);
    let ax = key_x - S3 - ga.size().x;
    p.galley(pos2(ax, base - ga.size().y / 2.0), ga, ACCENT);
    p.text(pos2(key_x - S3, rect.top() + 14.0), Align2::RIGHT_TOP, caption_r, small, TEXT3);
    leader(p, left + wi + S3, ax - S3, base + 2.0, LEADER);
}

// ---------- search line ----------

pub struct Scope<'a> {
    pub module: Module,
    pub label: &'a str,
}

/// The scope token ("[■ Clipboard]") with its left edge at `left_center`; returns its right edge.
pub fn paint_scope_token(p: &Painter, left_center: Pos2, s: &Scope) -> f32 {
    let cy = left_center.y;
    let g = p.layout_no_wrap(s.label.to_owned(), font(13.0, Weight::Regular), TEXT);
    let w = 4.0 + 18.0 + 6.0 + g.size().x + 8.0;
    let tok = Rect::from_min_size(pos2(left_center.x, cy - 13.0), vec2(w, 26.0));
    p.rect_filled(tok, CornerRadius::same(6), SELECT);
    p.rect_stroke(tok, CornerRadius::same(6), Stroke::new(1.0, EDGE), StrokeKind::Inside);
    module_square(p, Rect::from_center_size(pos2(tok.left() + 4.0 + 9.0, cy), vec2(18.0, 18.0)), s.module);
    p.galley(pos2(tok.left() + 28.0, cy - g.size().y / 2.0), g, TEXT);
    tok.right()
}

/// A search line with no field: the token names what the body is editing (forms, note editor).
pub fn paint_title_line(p: &Painter, rect: Rect, scope: &Scope, right_text: &str) {
    p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, LINE));
    paint_scope_token(p, pos2(rect.left() + S4, rect.center().y), scope);
    if !right_text.is_empty() {
        p.text(pos2(rect.right() - S4, rect.center().y), Align2::RIGHT_CENTER, right_text, font(12.0, Weight::Regular), TEXT3);
    }
}

/// The 56 pt search line: optional scope token, the query field, and a hint on the right.
/// Returns the text field's response.
pub fn search_line(
    ui: &mut Ui,
    id: egui::Id,
    rect: Rect,
    scope: Option<Scope>,
    query: &mut String,
    placeholder: &str,
    hint: Option<(&str, &[&str])>,
) -> Response {
    let p = ui.painter().clone();
    p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, LINE));
    let cy = rect.center().y;
    let mut x = rect.left() + S4;
    if let Some(s) = scope {
        x = paint_scope_token(&p, pos2(x, cy), &s) + 10.0;
    }
    let mut right = rect.right() - S4;
    if let Some((label, keys)) = hint {
        right -= combo_width(&p, keys);
        paint_combo(&p, pos2(right, cy), keys, KeyTone::Quiet);
        let g = p.layout_no_wrap(label.to_owned(), font(12.0, Weight::Regular), TEXT3);
        right -= 7.0 + g.size().x;
        draw_left_center(&p, g, right, cy, TEXT3);
        right -= S3;
    }
    let field = Rect::from_min_max(pos2(x, cy - 13.0), pos2(right, cy + 13.0));
    ui.put(
        field,
        TextEdit::singleline(query)
            .id(id)
            .frame(false)
            .font(font(SIZE_SEARCH, Weight::Regular))
            .text_color(TEXT)
            .hint_text(RichText::new(placeholder).color(TEXT3).font(font(SIZE_SEARCH, Weight::Regular)))
            .desired_width(field.width()),
    )
}

// ---------- footer ----------

pub enum FooterLeft<'a> {
    Text(&'a str),
    Toast(&'a str),
    Error(&'a str),
}

/// 40 pt footer: context or a confirmation on the left; "label keys" hints on the right.
pub fn paint_footer(p: &Painter, rect: Rect, left: FooterLeft, hints: &[(&str, &[&str])]) {
    paint_footer_faded(p, rect, left, hints, 1.0);
}

/// The footer with its left part (context, toast or error) at `left_alpha`, so a toast can fade.
pub fn paint_footer_faded(p: &Painter, rect: Rect, left: FooterLeft, hints: &[(&str, &[&str])], left_alpha: f32) {
    p.rect_filled(rect, CornerRadius { nw: 0, ne: 0, sw: WIN_RADIUS, se: WIN_RADIUS }, SUNK);
    p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, LINE));
    let cy = rect.center().y;
    let full = p;
    let mut faded = p.clone();
    faded.multiply_opacity(left_alpha);
    let p = &faded;
    match left {
        FooterLeft::Text(t) => {
            p.text(pos2(rect.left() + S4, cy), Align2::LEFT_CENTER, t, font(SIZE_FOOTER, Weight::Regular), TEXT3);
        }
        FooterLeft::Toast(t) => {
            paint_check(p, pos2(rect.left() + S4 + 8.0, cy), 16.0);
            p.text(pos2(rect.left() + S4 + 23.0, cy), Align2::LEFT_CENTER, t, font(SIZE_FOOTER, Weight::Regular), TEXT);
        }
        FooterLeft::Error(t) => {
            let c = pos2(rect.left() + S4 + 8.0, cy);
            p.circle_filled(c, 8.0, ERROR);
            p.text(c, Align2::CENTER_CENTER, "!", font(11.0, Weight::Semibold), ON_ACCENT);
            p.text(pos2(rect.left() + S4 + 23.0, cy), Align2::LEFT_CENTER, t, font(SIZE_FOOTER, Weight::Regular), TEXT);
        }
    }
    let p = full;
    let mut right = rect.right() - S3;
    for (i, (label, keys)) in hints.iter().enumerate().rev() {
        right -= combo_width(p, keys);
        paint_combo(p, pos2(right, cy), keys, KeyTone::Default);
        let color = if i == 0 { TEXT } else { TEXT2 };
        let g = p.layout_no_wrap((*label).to_owned(), font(SIZE_FOOTER, Weight::Regular), color);
        right -= 7.0 + g.size().x;
        draw_left_center(p, g, right, cy, color);
        if i > 0 {
            right -= S3;
            p.line_segment([pos2(right, cy - 7.0), pos2(right, cy + 7.0)], Stroke::new(1.0, EDGE));
            right -= S3;
        }
    }
}

// ---------- forms ----------

pub enum FieldState<'a> {
    Normal,
    Error(&'a str),
}

/// A ledger form line: mono label, borderless value, and a rule that turns lime on focus, red on error.
pub fn form_line(ui: &mut Ui, label: &str, value: &mut String, monospace: bool, state: FieldState) -> Response {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
    let p = ui.painter().clone();
    let cy = rect.center().y;
    p.text(pos2(rect.left(), cy), Align2::LEFT_CENTER, label, mono(SIZE_MONO_SMALL), TEXT3);
    let mut right = rect.right();
    if let FieldState::Error(msg) = state {
        let g = p.layout_no_wrap(msg.to_owned(), font(12.0, Weight::Regular), ERROR);
        right -= g.size().x;
        draw_left_center(&p, g, right, cy, ERROR);
        right -= S3;
    }
    let field = Rect::from_min_max(pos2(rect.left() + 90.0, cy - 11.0), pos2(right, cy + 11.0));
    let fnt = if monospace { mono(13.5) } else { font(SIZE_ROW, Weight::Regular) };
    let resp = ui.put(field, TextEdit::singleline(value).frame(false).font(fnt).text_color(TEXT).desired_width(field.width()));
    // `put` moves the layout cursor to the field's bottom; claim the rest of the 44 pt line
    let gap = rect.bottom() - ui.cursor().top();
    if gap > 0.0 {
        ui.add_space(gap);
    }
    let rule = match state {
        FieldState::Error(_) => ERROR,
        FieldState::Normal if resp.has_focus() => ACCENT,
        FieldState::Normal => LINE,
    };
    p.line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0, rule));
    resp
}

/// Layout for text containing `{placeholders}`: placeholders in lime on a faint lime ground.
pub fn placeholder_job(text: &str, fnt: FontId, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    let plain = TextFormat { font_id: fnt.clone(), color: TEXT, ..Default::default() };
    let token = TextFormat { font_id: fnt, color: ACCENT, background: ACCENT_FAINT, ..Default::default() };
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        match rest[start..].find('}') {
            Some(len) => {
                job.append(&rest[..start], 0.0, plain.clone());
                job.append(&rest[start..start + len + 1], 0.0, token.clone());
                rest = &rest[start + len + 1..];
            }
            None => break,
        }
    }
    job.append(rest, 0.0, plain);
    job
}

/// Multi-line editor for snippet and quicklink bodies, highlighting placeholders as you type.
pub fn placeholder_editor(ui: &mut Ui, text: &mut String, rows: usize) -> Response {
    let mut layouter = |ui: &Ui, s: &str, wrap: f32| ui.fonts(|f| f.layout_job(placeholder_job(s, mono(12.5), wrap)));
    ui.add(
        TextEdit::multiline(text)
            .frame(false)
            .desired_rows(rows)
            .desired_width(ui.available_width())
            .layouter(&mut layouter),
    )
}

// ---------- controls ----------

/// On/off switch, 32 × 18.
pub fn toggle(ui: &mut Ui, on: &mut bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click());
    if resp.clicked() || super::kbnav::take(super::kbnav::Nav::Activate) {
        *on = !*on;
        resp.mark_changed();
    }
    super::a11y::switch(&resp, &super::a11y::label_or("Switch"), *on);
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.12);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(9), mix(CONTROL_FILL, ACCENT, t));
    let x = egui::lerp(rect.left() + 9.0..=rect.right() - 9.0, t);
    p.circle_filled(pos2(x, rect.center().y), 7.0, mix(KNOB_OFF, ON_ACCENT, t));
    resp
}

/// Segmented choice ("16 · 32 · 64 · 128").
pub fn segmented(ui: &mut Ui, options: &[&str], selected: &mut usize) -> Response {
    let p = ui.painter().clone();
    let fnt = font(SIZE_FOOTER, Weight::Regular);
    let widths: Vec<f32> = options.iter().map(|o| p.layout_no_wrap((*o).to_owned(), fnt.clone(), TEXT).size().x + 20.0).collect();
    let total = widths.iter().sum::<f32>() + 4.0;
    let (rect, mut resp) = ui.allocate_exact_size(vec2(total, 28.0), Sense::click());
    // from the keyboard: ←→ step through the options, Space moves to the next one
    use super::kbnav::{take, Nav};
    let n = options.len().max(1);
    if take(Nav::Next) && *selected + 1 < n {
        *selected += 1;
        resp.mark_changed();
    } else if take(Nav::Prev) && *selected > 0 {
        *selected -= 1;
        resp.mark_changed();
    } else if take(Nav::Activate) {
        *selected = (*selected + 1) % n;
        resp.mark_changed();
    }
    p.rect_filled(rect, CornerRadius::same(8), SUNK);
    p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, LINE), StrokeKind::Inside);
    let mut x = rect.left() + 2.0;
    for (i, (o, w)) in options.iter().zip(&widths).enumerate() {
        let seg = Rect::from_min_size(pos2(x, rect.top() + 2.0), vec2(*w, 24.0));
        if resp.clicked() && resp.interact_pointer_pos().is_some_and(|pp| seg.contains(pp)) {
            *selected = i;
            resp.mark_changed();
        }
        let on = i == *selected;
        if on {
            p.rect_filled(seg, CornerRadius::same(6), CONTROL_FILL);
        }
        p.text(seg.center(), Align2::CENTER_CENTER, *o, fnt.clone(), if on { TEXT } else { TEXT2 });
        x += w;
    }
    super::a11y::choice(&resp, &super::a11y::label_or("Choice"), options.get(*selected).copied().unwrap_or(""));
    resp
}

/// Lime button with its shortcut inside — onboarding and Settings only.
pub fn primary_button(ui: &mut Ui, label: &str, keys: &[&str]) -> Response {
    primary_button_enabled(ui, label, keys, true)
}

/// The primary button, greyed out and unclickable until `enabled`.
pub fn primary_button_enabled(ui: &mut Ui, label: &str, keys: &[&str], enabled: bool) -> Response {
    let p = ui.painter().clone();
    if !enabled {
        let g = p.layout_no_wrap(label.to_owned(), font(13.5, Weight::Semibold), TEXT3);
        let w = 14.0 + g.size().x + 10.0 + combo_width(&p, keys) + 8.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
        p.rect_filled(rect, CornerRadius::same(8), CONTROL_FILL);
        let cy = rect.center().y;
        draw_left_center(&p, g, rect.left() + 14.0, cy, TEXT3);
        paint_combo(&p, pos2(rect.right() - 8.0 - combo_width(&p, keys), cy), keys, KeyTone::Quiet);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, false, label));
        return resp;
    }
    let g = p.layout_no_wrap(label.to_owned(), font(13.5, Weight::Semibold), ON_ACCENT);
    let w = 14.0 + g.size().x + 10.0 + combo_width(&p, keys) + 8.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 34.0), Sense::click());
    let fill = if resp.is_pointer_button_down_on() { mix(ACCENT, ON_ACCENT, 0.12) } else { ACCENT };
    p.rect_filled(rect, CornerRadius::same(8), fill);
    p.line_segment([pos2(rect.left() + 4.0, rect.top() + 0.5), pos2(rect.right() - 4.0, rect.top() + 0.5)], Stroke::new(1.0, Color32::from_white_alpha(77)));
    let cy = rect.center().y;
    draw_left_center(&p, g, rect.left() + 14.0, cy, ON_ACCENT);
    paint_combo(&p, pos2(rect.right() - 8.0 - combo_width(&p, keys), cy), keys, KeyTone::OnAccent);
    super::a11y::button(&resp, label);
    resp
}

/// Quiet text button with an optional shortcut.
pub fn ghost_button(ui: &mut Ui, label: &str, keys: &[&str]) -> Response {
    let p = ui.painter().clone();
    let g = p.layout_no_wrap(label.to_owned(), font(13.0, Weight::Regular), TEXT2);
    let kw = if keys.is_empty() { 0.0 } else { 8.0 + combo_width(&p, keys) };
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0 + g.size().x + kw, 34.0), Sense::click());
    if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(8), SELECT);
    }
    let cy = rect.center().y;
    let w = draw_left_center(&p, g, rect.left() + 10.0, cy, TEXT2);
    if !keys.is_empty() {
        paint_combo(&p, pos2(rect.left() + 10.0 + w + 8.0, cy), keys, KeyTone::Quiet);
    }
    super::a11y::button(&resp, label);
    resp
}
