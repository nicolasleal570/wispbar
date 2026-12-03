//! Quicklink argument: the value is typed in the line; a ledger line shows the exact address that
//! will open before it does.

use crate::ui::components::*;
use crate::ui::theme::*;
use crate::{store, ActionId, App, Icon, Item};
use eframe::egui::{self, pos2, vec2, CornerRadius, Rect, Sense, UiBuilder};

impl App {
    pub(crate) fn quicklink_arg_height(&self) -> f32 {
        8.0 + SECTION_H + 64.0 + SECTION_H + ROW_H + 10.0
    }

    pub(crate) fn draw_quicklink_arg(&mut self, ui: &mut egui::Ui, body: Rect, id: &str) {
        let Some(link) = self.data.quicklinks.iter().find(|l| l.id == id).cloned() else { return };
        let arg = self.arg.trim().to_string();
        // The preview is built by the same function that opens the link, so it cannot drift from what
        // Enter does. The old hand-built version dropped everything after the placeholder and encoded
        // values that `fill_quicklink` leaves alone for files and folders.
        let filled = store::fill_quicklink(&link.link, &arg);
        // The scheme is noise on a ledger line.
        let preview = filled.split("://").nth(1).unwrap_or(&filled).to_string();
        let mut copy = false;
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let w = ui.available_width();
            ui.add_space(4.0);
            let (r, _) = ui.allocate_exact_size(vec2(w, SECTION_H), Sense::hover());
            paint_section(ui.painter(), r, "Will open");
            let (r, _) = ui.allocate_exact_size(vec2(w, 64.0), Sense::hover());
            let line_r = r.shrink2(vec2(S4, 6.0));
            let p = ui.painter();
            p.rect_filled(line_r, CornerRadius::same(8), SELECT);
            let cy = line_r.center().y;
            let key_x = line_r.right() - S4 - key_width(p, "↵");
            paint_key(p, pos2(key_x, cy), "↵", KeyTone::Accent);
            let color = if arg.is_empty() { TEXT3 } else { TEXT2 };
            let gl = line(p, &preview, mono(13.0), color, (key_x - S3 - line_r.left() - S4).max(60.0));
            p.galley(pos2(line_r.left() + S4, cy - gl.size().y / 2.0), gl, color);

            let (r, _) = ui.allocate_exact_size(vec2(w, SECTION_H), Sense::hover());
            paint_section(ui.painter(), r, "Or");
            let (r, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
            paint_row(
                ui.painter(),
                r,
                &RowIcon::Bare("copy"),
                &RowSpec { title: "Copy address", hotkey: &["⌘", "↵"], ..Default::default() },
                false,
                resp.hovered(),
            );
            copy = resp.clicked();
        });
        if copy {
            let it = Item {
                id: format!("quicklink.{}", link.id),
                title: link.name.clone(),
                subtitle: String::new(),
                accessory: String::new(),
                icon: Icon::Row(RowIcon::Module(Module::Quicklinks)),
                act: crate::Act::Quicklink(link.id.clone(), Some(self.arg.clone())),
            };
            self.run(&it, ActionId::Secondary);
        }
    }
}
