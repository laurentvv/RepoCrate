//! egui front-end.

pub mod content;
pub mod dialogs;
pub mod header;
pub mod icons;
pub mod sidebar;
pub mod theme;
pub mod widgets;

use std::time::Duration;

use egui::{Align2, CornerRadius, FontId, Frame, Margin, Panel, Stroke};

use crate::app::RepoCrateApp;

impl RepoCrateApp {
    pub fn draw(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;

        Panel::top("header")
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(18, 10))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| self.header_ui(ui));

        Panel::bottom("status")
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(p.bg_secondary)
                    .inner_margin(Margin::symmetric(14, 4))
                    .stroke(Stroke::new(1.0, p.border)),
            )
            .show(ui, |ui| self.status_ui(ui));

        Panel::left("sidebar")
            .resizable(true)
            .default_size(320.0)
            .size_range(220.0..=560.0)
            .show_separator_line(true)
            .frame(Frame::new().fill(p.bg_secondary).inner_margin(Margin {
                left: 10,
                right: 6,
                top: 12,
                bottom: 8,
            }))
            .show(ui, |ui| self.sidebar_ui(ui));

        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.bg).inner_margin(Margin {
                left: 20,
                right: 20,
                top: 14,
                bottom: 14,
            }))
            .show(ui, |ui| self.content_ui(ui));

        self.dialogs_ui(ui.ctx());
        self.toast_ui(ui.ctx());
    }

    fn status_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let small = |t: String| egui::RichText::new(t).size(11.5).color(p.text_secondary);
            if let Some(scan) = &self.scan {
                ui.add(egui::Spinner::new().size(11.0).color(p.primary));
                ui.label(small(format!(
                    "Scanning… {} dirs, {} files  ·  Esc to cancel",
                    scan.progress.0, scan.progress.1
                )));
            } else if let Some(err) = &self.error {
                ui.label(
                    egui::RichText::new(format!("{}  Error: {err}", icons::WARNING))
                        .size(11.5)
                        .color(p.error),
                );
            } else if self.root.is_some() {
                ui.label(small(format!(
                    "{} {} files indexed",
                    icons::FILE_TEXT,
                    self.files.len()
                )));
                if let Some(ms) = self.last_scan_ms {
                    ui.label(small(format!("{} scanned in {ms} ms", icons::LIGHTNING)));
                }
                let mode = match self.s.ignore_mode {
                    repocrate::core::ignore_rules::IgnoreMode::Automatic => {
                        "Automatic (.gitignore)"
                    }
                    repocrate::core::ignore_rules::IgnoreMode::Global => "Global patterns",
                };
                ui.label(small(format!("{} Ignore: {mode}", icons::PROHIBIT)));
            } else {
                ui.label(small(
                    "Open a folder (Ctrl+O) or drop one on the window".into(),
                ));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(small(format!("RepoCrate {}", env!("CARGO_PKG_VERSION"))));
                let mut auto = self.s.auto_reload;
                let resp = ui
                    .add(egui::Checkbox::new(
                        &mut auto,
                        egui::RichText::new("Live reload")
                            .size(11.5)
                            .color(p.text_secondary),
                    ))
                    .on_hover_text("Rescan automatically when files change on disk");
                if resp.changed() {
                    self.set_auto_reload(auto);
                }
            });
        });
    }

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some(toast) = &self.toast else { return };
        let life = Duration::from_millis(2600);
        let age = toast.at.elapsed();
        if age > life {
            self.toast = None;
            return;
        }
        let p = self.palette;
        let fade = 1.0 - ((age.as_secs_f32() - 2.2) / 0.4).clamp(0.0, 1.0);
        let (icon, accent) = if toast.error {
            (icons::WARNING, p.error)
        } else {
            (icons::CHECK, p.success)
        };
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(Align2::CENTER_TOP, [0.0, 64.0])
            .order(egui::Order::Tooltip)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_opacity(fade);
                Frame::new()
                    .fill(if p.dark {
                        p.bg_tertiary
                    } else {
                        egui::Color32::from_rgb(28, 28, 30)
                    })
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(16, 10))
                    .shadow(ctx.global_style().visuals.popup_shadow)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(icon)
                                    .font(FontId::proportional(15.0))
                                    .color(accent),
                            );
                            ui.label(
                                egui::RichText::new(&toast.text)
                                    .color(egui::Color32::WHITE)
                                    .size(13.5),
                            );
                        });
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}
