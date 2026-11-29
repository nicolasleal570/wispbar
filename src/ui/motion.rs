//! Short, quiet motion: fades and small slides of 90–180 ms that ease out. When macOS asks to
//! reduce motion, nothing moves or glides; fades stay, since they carry no movement.

use eframe::egui::{self, emath::easing, Id};
use std::sync::atomic::{AtomicBool, Ordering};

static REDUCE: AtomicBool = AtomicBool::new(false);

/// The selection highlight sliding to the next row.
pub const GLIDE: f32 = 0.09;
/// ⌘K actions and an entry expanding in place.
pub const PANEL: f32 = 0.12;
/// A Settings tab or onboarding step coming in.
pub const PAGE: f32 = 0.16;
/// A toast arriving, and how long it takes to leave.
pub const TOAST_IN: f32 = 0.18;
pub const TOAST_OUT: f32 = 0.30;
/// How long a toast stays up, leaving included.
pub const TOAST_LIFE: f32 = 2.6;

pub fn set_reduced(on: bool) {
    REDUCE.store(on, Ordering::Relaxed);
}

pub fn reduced() -> bool {
    REDUCE.load(Ordering::Relaxed)
}

/// 0 → 1 as `on` turns true (back to 0 when it turns false), eased out.
pub fn fade(ctx: &egui::Context, id: Id, on: bool, secs: f32) -> f32 {
    ctx.animate_bool_with_time_and_easing(id, on, secs, easing::cubic_out)
}

/// Eased progress, 0 → 1, of something that started at `start` (the context's clock).
pub fn since(ctx: &egui::Context, start: f64, secs: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let t = ((now - start) / secs as f64).clamp(0.0, 1.0) as f32;
    if t < 1.0 {
        ctx.request_repaint();
    }
    easing::cubic_out(t)
}

/// A value that glides to `target`; jumps there when motion is reduced.
pub fn glide(ctx: &egui::Context, id: Id, target: f32, secs: f32) -> f32 {
    ctx.animate_value_with_time(id, target, if reduced() { 0.0001 } else { secs })
}

/// How far something still has to travel: `px` at the start, 0 when done or when motion is reduced.
pub fn travel(t: f32, px: f32) -> f32 {
    if reduced() {
        0.0
    } else {
        (1.0 - t) * px
    }
}

/// Opacity of a toast `age` seconds old: fades in, holds, fades out by `TOAST_LIFE`.
pub fn toast_alpha(age: f32) -> f32 {
    if age < 0.0 || age >= TOAST_LIFE {
        return 0.0;
    }
    let fade_in = easing::cubic_out((age / TOAST_IN).min(1.0));
    let fade_out = ((TOAST_LIFE - age) / TOAST_OUT).min(1.0);
    fade_in * fade_out
}
