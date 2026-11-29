//! Draws the vector glyphs in `glyphs.rs`. Each glyph is rasterised once per pixel size with resvg,
//! white on transparent, kept as an egui texture and tinted when painted. This is the "tessellate once
//! and cache" rule from the Icons board, done with textures so arcs and curves stay exact.

use super::glyphs::GLYPHS;
use eframe::egui::{self, pos2, Color32, Rect, TextureHandle, TextureOptions};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Default stroke weights from the Icons board.
pub const STROKE_BARE: f32 = 1.75;
pub const STROKE_IN_SQUARE: f32 = 2.1;
pub const STROKE_KEY: f32 = 2.3;

#[derive(Clone, Default)]
struct Cache(Arc<Mutex<HashMap<(&'static str, u32, u32), Option<TextureHandle>>>>);

fn svg_for(name: &str, stroke: f32) -> Option<String> {
    let inner = GLYPHS.iter().find(|(n, _)| *n == name)?.1;
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{inner}</svg>"#
    ))
}

fn rasterise(name: &str, px: u32, stroke: f32) -> Option<egui::ColorImage> {
    let svg = svg_for(name, stroke)?;
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(px, px)?;
    let scale = px as f32 / 24.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data()))
}

fn texture(ctx: &egui::Context, name: &'static str, px: u32, stroke: f32) -> Option<TextureHandle> {
    let cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(egui::Id::new("wispbar-glyph-cache")).clone());
    let key = (name, px, (stroke * 100.0) as u32);
    let mut map = cache.0.lock().ok()?;
    map.entry(key)
        .or_insert_with(|| rasterise(name, px, stroke).map(|img| ctx.load_texture(format!("glyph-{name}-{px}"), img, TextureOptions::LINEAR)))
        .clone()
}

/// Paints glyph `name` filling `rect` (square), in `color`. Unknown names draw nothing.
pub fn paint(painter: &egui::Painter, rect: Rect, name: &'static str, color: Color32, stroke: f32) {
    let ppp = painter.ctx().pixels_per_point();
    let px = (rect.width() * ppp).round().max(1.0) as u32;
    if let Some(tex) = texture(painter.ctx(), name, px, stroke) {
        painter.image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), color);
    }
}
