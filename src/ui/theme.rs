//! Ledger design tokens — the only place in Wispbar that holds colour values, type sizes and fixed dimensions.
//! Mirrors the "Ledger design system" boards (Foundations, Components, Icons). Dark only.

use eframe::egui::{self, Color32, FontFamily, FontId};
use std::sync::Arc;

// ---------- surfaces ----------
/// Window background.
pub const BG: Color32 = Color32::from_rgb(0x10, 0x11, 0x13);
/// Footer, onboarding rail, wells: one step below the window.
pub const SUNK: Color32 = Color32::from_rgb(0x0C, 0x0D, 0x0F);
/// Inline expansion, popovers: one step above the window.
pub const RAISED: Color32 = Color32::from_rgb(0x15, 0x16, 0x1A);
/// Selected row, current step, focused settings row.
pub const SELECT: Color32 = Color32::from_rgb(0x1D, 0x1F, 0x23);
/// 1 px rules between regions and rows.
pub const LINE: Color32 = Color32::from_rgb(0x1F, 0x21, 0x25);
/// Edges of controls: alias chips, inputs, quiet buttons.
pub const EDGE: Color32 = Color32::from_rgb(0x2B, 0x2E, 0x33);

// ---------- text (contrast measured on BG) ----------
pub const TEXT: Color32 = Color32::from_rgb(0xEC, 0xED, 0xEF); // 16.1:1
pub const TEXT2: Color32 = Color32::from_rgb(0xA3, 0xA8, 0xB0); // 7.9:1
pub const TEXT3: Color32 = Color32::from_rgb(0x86, 0x8B, 0x94); // 5.5:1
/// Decoration only (line numbers, dotted leaders) — never for words that must be read.
pub const DECOR: Color32 = Color32::from_rgb(0x5E, 0x63, 0x6B);
pub const LEADER: Color32 = Color32::from_rgb(0x4A, 0x4E, 0x55);

// ---------- accent and status ----------
/// Lime: one thing per screen — the caret, what Return will do, a recorded key, progress.
pub const ACCENT: Color32 = Color32::from_rgb(0xC5, 0xF0, 0x6A);
/// Text and glyphs drawn on ACCENT (15:1).
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x0B, 0x0C, 0x0D);
/// ACCENT at 16% — selected tiles, placeholder token edge.
pub const ACCENT_SOFT: Color32 = Color32::from_rgba_premultiplied(32, 39, 17, 41);
/// ACCENT at 9% — placeholder token fill.
pub const ACCENT_FAINT: Color32 = Color32::from_rgba_premultiplied(18, 22, 10, 23);
/// ACCENT at 50% — outlines around accent fills.
pub const ACCENT_LINE: Color32 = Color32::from_rgba_premultiplied(99, 120, 53, 128);
pub const ERROR: Color32 = Color32::from_rgb(0xFF, 0x6B, 0x6B); // 6.8:1, destructive only
pub const WARNING: Color32 = Color32::from_rgb(0xF0, 0xC4, 0x6A); // 11.5:1

// ---------- module colours (icon squares) ----------
pub const MOD_FILES: Color32 = Color32::from_rgb(0x3F, 0x7C, 0xF5);
pub const MOD_EMOJI: Color32 = Color32::from_rgb(0xDD, 0xB0, 0x2A);
pub const MOD_CLIPBOARD: Color32 = Color32::from_rgb(0xE0, 0x60, 0x3F);
pub const MOD_NOTES: Color32 = Color32::from_rgb(0xEE, 0x95, 0x36);
pub const MOD_SNIPPETS: Color32 = Color32::from_rgb(0x90, 0x61, 0xEE);
pub const MOD_QUICKLINKS: Color32 = Color32::from_rgb(0x2F, 0xAE, 0x76);
pub const MOD_WINDOWS: Color32 = Color32::from_rgb(0x2A, 0x9E, 0xC4);
pub const MOD_CALC: Color32 = Color32::from_rgb(0x6B, 0x71, 0x7C);
/// Neutral square behind file and app placeholders.
pub const MOD_NEUTRAL: Color32 = Color32::from_rgb(0x2B, 0x2E, 0x34);
/// Glyph drawn inside a module square.
pub const ON_MODULE: Color32 = Color32::WHITE;
/// Colours for letter placeholders of apps without an icon, in a stable order.
pub const APP_PALETTE: [Color32; 8] = [MOD_FILES, MOD_EMOJI, MOD_CLIPBOARD, MOD_NOTES, MOD_SNIPPETS, MOD_QUICKLINKS, MOD_WINDOWS, MOD_CALC];

// ---------- keycaps ----------
pub const KEY_FILL: Color32 = Color32::from_rgb(0x2C, 0x2E, 0x33);
pub const KEY_FILL_QUIET: Color32 = Color32::from_rgb(0x1F, 0x21, 0x25);
pub const KEY_GLYPH: Color32 = Color32::from_rgb(0xD6, 0xD9, 0xDF);
pub const KEY_GLYPH_QUIET: Color32 = Color32::from_rgb(0xA9, 0xAE, 0xB6);

// ---------- controls ----------
/// Toggle track when off, selected segment, secondary button fill.
pub const CONTROL_FILL: Color32 = Color32::from_rgb(0x2C, 0x2F, 0x35);
/// Toggle knob when off.
pub const KNOB_OFF: Color32 = Color32::from_rgb(0x9A, 0x9F, 0xA8);
/// Keycap while its shortcut fires.
pub const KEY_FILL_PRESSED: Color32 = Color32::from_rgb(0x23, 0x25, 0x29);
/// Window-layout diagram: the display behind the target rectangle.
pub const DIAGRAM_SCREEN: Color32 = Color32::from_rgb(0x2A, 0x2D, 0x33);

// ---------- dimensions (points) ----------
pub const WIN_W: f32 = 720.0;
/// Launcher height until phase 3 makes it follow its content.
pub const WIN_H: f32 = 475.0;
pub const WIN_RADIUS: u8 = 11;
pub const HEADER_H: f32 = 56.0;
pub const FOOTER_H: f32 = 40.0;
pub const ROW_H: f32 = 40.0;
pub const ROW_RADIUS: u8 = 7;
pub const ROW_INSET: f32 = 8.0;
pub const SECTION_H: f32 = 28.0;
pub const ICON: f32 = 20.0;
pub const ICON_RADIUS: u8 = 5;
pub const KEY_H: f32 = 20.0;
pub const KEY_RADIUS: u8 = 5;
pub const KEY_GAP: f32 = 3.0;

// ---------- spacing (4-pt grid) ----------
pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S6: f32 = 24.0;

// ---------- type sizes ----------
pub const SIZE_TITLE: f32 = 26.0;
pub const SIZE_SEARCH: f32 = 17.0;
pub const SIZE_ROW: f32 = 14.0;
pub const SIZE_SUB: f32 = 13.0;
pub const SIZE_FOOTER: f32 = 12.5;
pub const SIZE_SECTION: f32 = 11.5;
pub const SIZE_MONO: f32 = 13.0;
pub const SIZE_MONO_SMALL: f32 = 11.5;

// ---------- fonts ----------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
}

const FAMILY_MEDIUM: &str = "sf-medium";
const FAMILY_SEMIBOLD: &str = "sf-semibold";

/// System UI font at a size and weight.
pub fn font(size: f32, weight: Weight) -> FontId {
    let family = match weight {
        Weight::Regular => FontFamily::Proportional,
        Weight::Medium => FontFamily::Name(FAMILY_MEDIUM.into()),
        Weight::Semibold => FontFamily::Name(FAMILY_SEMIBOLD.into()),
    };
    FontId::new(size, family)
}

/// SF Mono (or the best available monospace) at a size.
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

fn home_path(rel: &str) -> String {
    dirs::home_dir().map(|h| h.join(rel).display().to_string()).unwrap_or_default()
}

fn first_readable(paths: &[String]) -> Option<(String, Vec<u8>)> {
    paths.iter().find_map(|p| std::fs::read(p).ok().map(|b| (p.clone(), b)))
}

/// Candidate files for a static SF Pro Text weight, as installed from Apple's developer fonts.
fn sf_static(weight: &str) -> Vec<String> {
    vec![
        format!("/Library/Fonts/SF-Pro-Text-{weight}.otf"),
        home_path(&format!("Library/Fonts/SF-Pro-Text-{weight}.otf")),
        format!("/Library/Fonts/SF-Pro-Display-{weight}.otf"),
        home_path(&format!("Library/Fonts/SF-Pro-Display-{weight}.otf")),
    ]
}

/// SF Pro's weight-axis values for the weights the design uses.
const WGHT_MEDIUM: f32 = 510.0;
const WGHT_SEMIBOLD: f32 = 590.0;

/// Makes a static font at one weight from a variable font (macOS's SFNS.ttf), in memory.
/// egui draws a variable font only at its default weight, so Medium and Semibold are cut from the
/// system font at start-up (about 20 ms each) instead of shipping font files with the app.
fn instance_weight(bytes: &[u8], wght: f32) -> Result<Vec<u8>, String> {
    use allsorts::binary::read::ReadScope;
    use allsorts::font_data::FontData;
    use allsorts::tables::variable_fonts::fvar::FvarTable;
    use allsorts::tables::{Fixed, FontTableProvider};
    use allsorts::tag;
    let font = ReadScope::new(bytes).read::<FontData<'_>>().map_err(|e| e.to_string())?;
    let provider = font.table_provider(0).map_err(|e| e.to_string())?;
    let fvar_data = provider.read_table_data(tag::FVAR).map_err(|e| e.to_string())?;
    let fvar = ReadScope::new(&fvar_data).read::<FvarTable<'_>>().map_err(|e| e.to_string())?;
    let coords: Vec<Fixed> = fvar
        .axes()
        .map(|a| {
            if a.axis_tag == tag::WGHT {
                Fixed::from(wght.clamp(f32::from(a.min_value), f32::from(a.max_value)))
            } else {
                a.default_value
            }
        })
        .collect();
    let (out, _) = allsorts::variations::instance(&provider, &coords).map_err(|e| format!("{e:?}"))?;
    // Make sure egui's rasteriser accepts the result before handing it over.
    ab_glyph::FontRef::try_from_slice(&out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Loads SF Pro, SF Mono and Apple Symbols and registers the Medium and Semibold families.
/// Medium and Semibold come from installed static SF Pro files when present, otherwise they are cut
/// from the system's variable font; if that fails they fall back to Regular. Returns one line saying
/// what was loaded — printed at start-up so the font test can be read from the terminal.
pub fn install_fonts(ctx: &egui::Context) -> String {
    let mut fonts = egui::FontDefinitions::default();
    let mut report = Vec::new();
    let add = |fonts: &mut egui::FontDefinitions, name: &str, bytes: Vec<u8>| {
        fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
    };

    let regular = first_readable(&[
        "/Library/Fonts/SF-Pro-Text-Regular.otf".into(),
        home_path("Library/Fonts/SF-Pro-Text-Regular.otf"),
        "/System/Library/Fonts/SFNS.ttf".into(),
        "/System/Library/Fonts/Helvetica.ttc".into(),
    ]);
    let regular_bytes = regular.as_ref().map(|(_, b)| b.clone());
    let regular_name = match regular {
        Some((path, bytes)) => {
            add(&mut fonts, "sf", bytes);
            report.push(format!("regular={path}"));
            Some("sf")
        }
        None => {
            report.push("regular=egui default".into());
            None
        }
    };
    if let Some(n) = regular_name {
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, n.into());
    }

    for (weight, family, wght) in [("Medium", FAMILY_MEDIUM, WGHT_MEDIUM), ("Semibold", FAMILY_SEMIBOLD, WGHT_SEMIBOLD)] {
        let mut chain: Vec<String> = Vec::new();
        let key = format!("sf-{}", weight.to_lowercase());
        let label = weight.to_lowercase();
        if let Some((path, bytes)) = first_readable(&sf_static(weight)) {
            add(&mut fonts, &key, bytes);
            chain.push(key);
            report.push(format!("{label}={path}"));
        } else {
            match regular_bytes.as_deref().map(|b| instance_weight(b, wght)) {
                Some(Ok(bytes)) => {
                    add(&mut fonts, &key, bytes);
                    chain.push(key);
                    report.push(format!("{label}=SFNS at wght {wght}"));
                }
                Some(Err(e)) => report.push(format!("{label}=falls back to regular ({e})")),
                None => report.push(format!("{label}=falls back to regular")),
            }
        }
        chain.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
        fonts.families.insert(FontFamily::Name(family.into()), chain);
    }

    if let Some((path, bytes)) = first_readable(&[
        "/Library/Fonts/SF-Mono-Regular.otf".into(),
        home_path("Library/Fonts/SF-Mono-Regular.otf"),
        "/System/Library/Fonts/SFNSMono.ttf".into(),
        "/System/Library/Fonts/Menlo.ttc".into(),
    ]) {
        add(&mut fonts, "sf-mono", bytes);
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "sf-mono".into());
        report.push(format!("mono={path}"));
    } else {
        report.push("mono=egui default".into());
    }

    // Symbols last in every chain: ⌘ ⌥ ⇧ ↵ and friends until keycaps are drawn as vectors (phase 2).
    if let Some((_, bytes)) = first_readable(&["/System/Library/Fonts/Apple Symbols.ttf".into()]) {
        add(&mut fonts, "symbols", bytes);
        for fam in fonts.families.values_mut() {
            fam.push("symbols".into());
        }
    }

    ctx.set_fonts(fonts);
    format!("wispbar fonts: {}", report.join(", "))
}

/// Applies the Ledger palette to egui's built-in widgets (text fields, scroll bars, selection).
pub fn apply_visuals(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = RAISED;
    style.visuals.extreme_bg_color = RAISED;
    style.visuals.faint_bg_color = SELECT;
    style.visuals.selection.bg_fill = ACCENT_SOFT;
    style.visuals.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    style.visuals.hyperlink_color = TEXT2;
    style.visuals.text_cursor.stroke = egui::Stroke::new(2.0, ACCENT);
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, LINE);
    style.visuals.widgets.inactive.bg_fill = SELECT;
    style.visuals.widgets.inactive.weak_bg_fill = SELECT;
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, EDGE);
    style.visuals.widgets.hovered.bg_fill = SELECT;
    style.visuals.widgets.hovered.weak_bg_fill = SELECT;
    style.visuals.widgets.active.bg_fill = SELECT;
    style.visuals.override_text_color = None;
    style.spacing.item_spacing = egui::vec2(S2, 6.0);
    ctx.set_style(style);
}
