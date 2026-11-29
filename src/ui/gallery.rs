//! `cargo run -- --gallery`: every Ledger component on one page, to compare with the canvas's
//! Components, Icons and Keycaps boards. Not part of the shipped launcher.

use super::components::*;
use super::glyph;
use super::theme::*;
use eframe::egui::{self, pos2, vec2, CornerRadius, Rect, Sense, Stroke, StrokeKind};

struct Gallery {
    query: String,
    name: String,
    link: String,
    keyword: String,
    body: String,
    hints: bool,
    login: bool,
    step: usize,
}

pub fn run() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Wispbar — Components").with_inner_size([1120.0, 860.0]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Wispbar gallery",
        opts,
        Box::new(|cc| {
            eprintln!("{}", install_fonts(&cc.egui_ctx));
            apply_visuals(&cc.egui_ctx);
            Ok(Box::new(Gallery {
                query: String::new(),
                name: "PR description".into(),
                link: "https://crates.io/search?q={query}".into(),
                keyword: "!pr".into(),
                body: "## Summary\n{cursor}\n\nBranch: {clipboard}\nDate: {date format=\"yyyy-MM-dd\"}".into(),
                hints: true,
                login: false,
                step: 1,
            }))
        }),
    )
}

fn label(ui: &mut egui::Ui, t: &str) {
    ui.add_space(14.0);
    ui.label(egui::RichText::new(t.to_uppercase()).font(mono(11.0)).color(TEXT3));
    ui.add_space(6.0);
}

fn framed(ui: &mut egui::Ui, w: f32, h: f32) -> Rect {
    let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    ui.painter().rect_filled(r, CornerRadius::same(9), BG);
    ui.painter().rect_stroke(r, CornerRadius::same(9), Stroke::new(1.0, LINE), StrokeKind::Inside);
    r
}

impl eframe::App for Gallery {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(40.0)).show(ctx, |ui| {
            ui.label(egui::RichText::new("Components").font(font(SIZE_TITLE, Weight::Semibold)).color(TEXT));
            ui.label(egui::RichText::new("The parts every screen is made of.").font(font(13.5, Weight::Regular)).color(TEXT2));
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(560.0);
                    label(ui, "Search line with scope token");
                    let r = framed(ui, 560.0, 56.0);
                    search_line(
                        ui,
                        egui::Id::new("gallery-search"),
                        r,
                        Some(Scope { module: Module::Clipboard, label: "Clipboard" }),
                        &mut self.query,
                        "Filter 128 entries",
                        Some(("Expand", &["space"])),
                    );

                    label(ui, "Rows — selected, default, destructive");
                    let r = framed(ui, 560.0, 132.0);
                    let rows: [(RowIcon, RowSpec); 3] = [
                        (
                            RowIcon::Module(Module::Clipboard),
                            RowSpec { title: "Clipboard History", subtitle: "Clipboard", alias: Some("cb"), hotkey: &["⌥", "⌘", "V"], ..Default::default() },
                        ),
                        (
                            RowIcon::Layout([0.0, 0.0, 0.5, 1.0]),
                            RowSpec { title: "Left Half", subtitle: "Window Management", hotkey: &["⌃", "⌥", "←"], ..Default::default() },
                        ),
                        (
                            RowIcon::Bare("trash"),
                            RowSpec { title: "Move to Trash", hotkey: &["⌃", "X"], destructive: true, ..Default::default() },
                        ),
                    ];
                    for (i, (icon, spec)) in rows.iter().enumerate() {
                        let rr = Rect::from_min_size(pos2(r.left(), r.top() + 6.0 + i as f32 * ROW_H), vec2(r.width(), ROW_H));
                        let hovered = ui.interact(rr, ui.id().with(("row", i)), Sense::click()).hovered();
                        paint_row(ui.painter(), rr, icon, spec, i == 0, hovered);
                    }

                    label(ui, "Ledger line");
                    let (r, _) = ui.allocate_exact_size(vec2(560.0, 72.0), Sense::hover());
                    paint_ledger_line(ui.painter(), r, "1440 px", "90 rem", "Input", "16 px per rem");

                    label(ui, "Footer with confirmation");
                    let r = framed(ui, 560.0, FOOTER_H);
                    paint_footer(ui.painter(), r, FooterLeft::Toast("Copied to clipboard"), &[("Paste", &["↵"]), ("Actions", &["⌘", "K"])]);

                    label(ui, "Keycaps — default, quiet, accent, pressed");
                    for tone in [KeyTone::Default, KeyTone::Quiet, KeyTone::Accent, KeyTone::Pressed] {
                        let (r, _) = ui.allocate_exact_size(vec2(560.0, 26.0), Sense::hover());
                        let p = ui.painter();
                        let mut x = r.left() + 2.0;
                        for keys in [&["⌘", "K"][..], &["↵"], &["⇧", "⌘", "C"], &["⌥", "⌃", "⇥", "⌫"], &["←", "→", "↑", "↓"], &["esc"], &["space"]] {
                            x += paint_combo(p, pos2(x, r.center().y), keys, tone) + 14.0;
                        }
                    }
                });
                ui.add_space(40.0);
                ui.vertical(|ui| {
                    ui.set_width(420.0);
                    label(ui, "Form lines — rest, focus, error");
                    form_line(ui, "name", &mut self.name, false, FieldState::Normal);
                    form_line(ui, "link", &mut self.link, true, FieldState::Normal);
                    form_line(ui, "keyword", &mut self.keyword, true, FieldState::Error("Already used"));

                    label(ui, "Body with placeholders");
                    egui::Frame::new().fill(RAISED).stroke(Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(8)).inner_margin(12.0).show(ui, |ui| {
                        placeholder_editor(ui, &mut self.body, 4);
                    });

                    label(ui, "Toggle · segmented");
                    ui.horizontal(|ui| {
                        toggle(ui, &mut self.hints);
                        ui.add_space(12.0);
                        toggle(ui, &mut self.login);
                        ui.add_space(20.0);
                        segmented(ui, &["16", "32", "64", "128"], &mut self.step);
                    });

                    label(ui, "Buttons");
                    ui.horizontal(|ui| {
                        primary_button(ui, "Continue", &["↵"]);
                        ui.add_space(6.0);
                        ghost_button(ui, "Skip for now", &["⌘", "S"]);
                    });

                    label(ui, "Module squares · 20, 22, 30");
                    for size in [20.0, 22.0, 30.0] {
                        let (r, _) = ui.allocate_exact_size(vec2(420.0, size + 6.0), Sense::hover());
                        for (i, m) in Module::ALL.iter().enumerate() {
                            let sq = Rect::from_min_size(pos2(r.left() + i as f32 * (size + 8.0), r.top()), vec2(size, size));
                            module_square(ui.painter(), sq, *m);
                        }
                    }

                    label(ui, "Action glyphs · 18");
                    let names: [&'static str; 16] = [
                        "search", "folder", "doc", "code", "text", "link", "image", "open", "finder", "copy", "apps", "eye", "pin", "trash", "shield", "keyboard",
                    ];
                    let (r, _) = ui.allocate_exact_size(vec2(420.0, 52.0), Sense::hover());
                    for (i, n) in names.iter().enumerate() {
                        let col = (i % 8) as f32;
                        let row = (i / 8) as f32;
                        let g = Rect::from_min_size(pos2(r.left() + col * 30.0, r.top() + row * 26.0), vec2(18.0, 18.0));
                        glyph::paint(ui.painter(), g, n, TEXT, glyph::STROKE_BARE);
                    }
                });
            });
        });
    }
}
