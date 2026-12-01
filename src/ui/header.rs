//! Top bar: logo, current folder, global actions.

use egui::{Align, CornerRadius, FontId, Layout, Sense, Stroke, vec2};

use super::icons;
use super::theme;
use super::widgets::icon_button;
use crate::app::{Dialog, RepoCrateApp};
use crate::settings::ThemeChoice;

impl RepoCrateApp {
    pub fn header_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;

            // Logo + name.
            let (rect, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(8), p.primary);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                icons::STACK,
                FontId::proportional(18.0),
                egui::Color32::WHITE,
            );
            ui.label(
                egui::RichText::new("RepoCrate")
                    .font(theme::bold(19.0))
                    .color(p.text),
            );
            ui.add_space(14.0);

            // Folder chip.
            let folder_text = self
                .s
                .folder
                .clone()
                .unwrap_or_else(|| "No folder selected".into());
            let workspace = self
                .s
                .current_workspace
                .as_ref()
                .and_then(|id| self.s.workspaces.iter().find(|w| &w.id == id))
                .map(|w| w.name.clone());
            let chip = egui::Frame::new()
                .fill(p.bg_secondary)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(theme::RADIUS_LG))
                .inner_margin(egui::Margin::symmetric(10, 5))
                .show(ui, |ui| {
                    ui.set_max_width((ui.available_width() - 360.0).max(160.0));
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(icons::FOLDER_OPEN)
                                .color(p.primary)
                                .size(16.0),
                        );
                        if let Some(ws) = &workspace {
                            ui.label(egui::RichText::new(ws).strong().color(p.text));
                            ui.label(egui::RichText::new("·").color(p.text_secondary));
                        }
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&folder_text)
                                    .monospace()
                                    .size(12.5)
                                    .color(if self.root.is_some() {
                                        p.text
                                    } else {
                                        p.text_secondary
                                    }),
                            )
                            .truncate(),
                        );
                    });
                });
            let chip_resp = chip
                .response
                .interact(Sense::click())
                .on_hover_text("Select a folder to import (Ctrl+O)");
            if chip_resp.clicked() {
                self.pick_folder();
            }
            if chip_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }

            // Recent folders menu.
            let recent = self.s.recent_folders.clone();
            ui.add_enabled_ui(!recent.is_empty(), |ui| {
                ui.menu_button(
                    egui::RichText::new(icons::CARET_DOWN).color(p.text_secondary),
                    |ui| {
                        ui.label(
                            egui::RichText::new("Recent folders")
                                .small()
                                .color(p.text_secondary),
                        );
                        for f in recent {
                            if ui.button(format!("{}  {f}", icons::FOLDER)).clicked() {
                                self.s.current_workspace = None;
                                self.open_folder(f.into());
                                ui.close();
                            }
                        }
                    },
                )
                .response
                .on_hover_text("Recent folders");
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (icon, tip, next) = match (self.s.theme, p.dark) {
                    (ThemeChoice::System, true) | (ThemeChoice::Dark, _) => {
                        (icons::SUN, "Switch to light mode", ThemeChoice::Light)
                    }
                    _ => (icons::MOON, "Switch to dark mode", ThemeChoice::Dark),
                };
                if icon_button(ui, &p, icon, tip).clicked() {
                    self.set_theme(next);
                }
                if icon_button(ui, &p, icons::CLOCK_COUNTER_CLOCKWISE, "Copy history").clicked() {
                    self.dialog = Some(Dialog::History);
                }
                if icon_button(ui, &p, icons::PROHIBIT, "View ignore filters").clicked() {
                    self.ignore_draft = Some((self.s.ignore_mode, self.s.custom_ignores.clone()));
                    self.dialog = Some(Dialog::IgnorePatterns);
                }
                ui.add_enabled_ui(self.root.is_some(), |ui| {
                    if icon_button(ui, &p, icons::ARROWS_CLOCKWISE, "Refresh file list (F5)")
                        .clicked()
                    {
                        self.refresh();
                    }
                    if icon_button(ui, &p, icons::SELECTION_SLASH, "Clear all selected files")
                        .clicked()
                    {
                        self.select_visible(false);
                    }
                });
                ui.add_space(6.0);
                let ws_label = workspace.clone().unwrap_or_else(|| "Workspaces".into());
                if super::widgets::secondary_button(ui, &p, Some(icons::BRIEFCASE), &ws_label)
                    .clicked()
                {
                    self.dialog = Some(Dialog::Workspaces);
                }
                if super::widgets::secondary_button(ui, &p, Some(icons::FOLDER_PLUS), "Open folder")
                    .clicked()
                {
                    self.pick_folder();
                }
            });
        });
    }
}
