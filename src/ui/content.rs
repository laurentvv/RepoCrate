//! Main area: selected-file cards, instructions, model gauge and the copy bar.

use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Sense, Stroke, vec2,
};
use repocrate::core::format::{OutputStyle, SortOrder};
use repocrate::core::models::{self, Usage};
use repocrate::core::tokens;

use super::icons;
use super::sidebar::{file_icon, format_size};
use super::theme;
use super::widgets::{self, icon_button_sized};
use crate::app::{Dialog, RepoCrateApp};

/// Shown wherever a token count is displayed.
const ESTIMATE_NOTE: &str = "Estimate with tiktoken o200k_base (OpenAI tokenizer).
Claude and Gemini use their own tokenizers: expect a different count
(recent Claude models count roughly 30% more).";

const CARD_W: f32 = 250.0;
const CARD_H: f32 = 78.0;
const GAP: f32 = 10.0;

enum CardAction {
    Remove(usize),
    Preview(usize),
    Copy(usize),
}

impl RepoCrateApp {
    pub fn content_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;

        egui::Panel::bottom("compose")
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(p.bg).inner_margin(Margin {
                left: 0,
                right: 0,
                top: 12,
                bottom: 0,
            }))
            .show(ui, |ui| self.compose_ui(ui));

        // Header row.
        let n_sel = self.selected_count();
        let (total, exact) = self.total_tokens();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Selected Files")
                    .font(theme::bold(20.0))
                    .color(p.text),
            );
            ui.add_space(4.0);
            let mut stats = format!(
                "{} files  ·  ≈{} tokens",
                n_sel,
                tokens::format_grouped(total)
            );
            if self.s.compress
                && exact
                && let Some(saved) = self.total.saved.filter(|&s| s > 0)
            {
                stats.push_str(&format!(
                    "  ·  −{} compacted",
                    tokens::format_grouped(saved)
                ));
            }
            let note = if exact {
                ESTIMATE_NOTE.to_string()
            } else {
                format!(
                    "{ESTIMATE_NOTE}
Recounting the full payload…"
                )
            };
            widgets::badge(ui, &stats, p.primary, p.primary_soft).on_hover_text(note);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::ComboBox::from_id_salt("sort")
                    .selected_text(format!(
                        "{}  {}",
                        icons::SORT_DESCENDING,
                        self.s.sort.label()
                    ))
                    .width(190.0)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show_ui(ui, |ui| {
                        for order in SortOrder::ALL {
                            if ui
                                .selectable_value(&mut self.s.sort, order, order.label())
                                .clicked()
                            {
                                self.mark_output_changed();
                                ui.close();
                            }
                        }
                    });
                ui.add_sized(
                    vec2(180.0, 26.0),
                    egui::TextEdit::singleline(&mut self.card_filter)
                        .hint_text(format!("{}  Filter selection", icons::FUNNEL)),
                );
            });
        });
        ui.add_space(10.0);

        if let Some(scan) = &self.scan
            && !scan.refresh
        {
            let (d, f) = scan.progress;
            ui.add_space(60.0);
            ui.vertical_centered(|ui| {
                ui.add(egui::Spinner::new().size(28.0).color(p.primary));
                ui.add_space(10.0);
                ui.label(
                    egui::RichText::new(if f == 0 {
                        "Scanning directory structure…".to_string()
                    } else {
                        format!("Processing files ({d} dirs, {f} files)…")
                    })
                    .color(p.text),
                );
                ui.label(
                    egui::RichText::new("Press Esc to cancel")
                        .small()
                        .color(p.text_secondary),
                );
                ui.add_space(8.0);
                if widgets::secondary_button(ui, &p, Some(icons::X), "Cancel").clicked() {
                    self.cancel_scan();
                }
            });
            return;
        }

        if n_sel == 0 {
            ui.add_space(70.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new(icons::STACK)
                        .size(46.0)
                        .color(p.text_disabled),
                );
                ui.add_space(8.0);
                let msg = if self.root.is_some() {
                    "No files selected. Select files from the sidebar."
                } else {
                    "Select a folder to view files"
                };
                ui.label(egui::RichText::new(msg).size(14.0).color(p.text_secondary));
                if self.root.is_none() {
                    ui.add_space(12.0);
                    if widgets::primary_button(
                        ui,
                        &p,
                        &format!("{}  Open a folder", icons::FOLDER_PLUS),
                        true,
                        None,
                    )
                    .clicked()
                    {
                        self.pick_folder();
                    }
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new("or drag & drop it onto the window")
                            .small()
                            .color(p.text_secondary),
                    );
                }
            });
            return;
        }

        // Cards.
        let filter = self.card_filter.trim().to_lowercase();
        let mut refs: Vec<&repocrate::core::scan::FileEntry> = self
            .files
            .iter()
            .zip(&self.selected)
            .filter(|&(f, &sel)| {
                sel && (filter.is_empty() || f.rel.to_lowercase().contains(&filter))
            })
            .map(|(f, _)| f)
            .collect();
        self.s.sort.sort(&mut refs);
        let list: Vec<usize> = refs.iter().map(|f| self.index[&f.rel]).collect();
        let sum: usize = self.selected_file_tokens().max(1);
        let avail = ui.available_width();
        let cols = ((avail + GAP) / (CARD_W + GAP)).floor().max(1.0) as usize;
        let card_w = (avail - GAP * (cols as f32 - 1.0)) / cols as f32;
        let n_rows = list.len().div_ceil(cols);
        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt("cards")
            .auto_shrink([false, false])
            .show_rows(ui, CARD_H, n_rows, |ui, range| {
                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                for r in range {
                    ui.horizontal(|ui| {
                        for &fi in list.iter().skip(r * cols).take(cols) {
                            if let Some(a) = self.card(ui, fi, card_w, sum) {
                                action = Some(a);
                            }
                        }
                    });
                }
            });
        match action {
            Some(CardAction::Remove(fi)) => self.set_file(fi, false),
            Some(CardAction::Preview(fi)) => {
                self.dialog = Some(Dialog::Preview(self.files[fi].rel.clone()))
            }
            Some(CardAction::Copy(fi)) => {
                let f = &self.files[fi];
                let text = f.content.to_string();
                let name = f.name.clone();
                self.copy_text(text, &name);
            }
            None => {}
        }
    }

    fn card(&self, ui: &mut egui::Ui, fi: usize, w: f32, sum: usize) -> Option<CardAction> {
        let p = self.palette;
        let f = &self.files[fi];
        let (rect, resp) = ui.allocate_exact_size(vec2(w, CARD_H), Sense::click());
        let hovered = resp.hovered() || ui.rect_contains_pointer(rect);
        let fill = if p.dark { p.bg_secondary } else { p.bg };
        let stroke = Stroke::new(
            1.0,
            if hovered {
                p.primary.gamma_multiply(0.6)
            } else {
                p.border
            },
        );
        if hovered && !p.dark {
            ui.painter().rect_filled(
                rect.translate(vec2(0.0, 2.0)),
                CornerRadius::same(10),
                Color32::from_black_alpha(10),
            );
        }
        ui.painter().rect(
            rect,
            CornerRadius::same(10),
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );

        let mut action = None;
        let inner = rect.shrink2(vec2(12.0, 10.0));
        // Icon tile.
        let tile = egui::Rect::from_min_size(inner.min, vec2(34.0, 34.0));
        let (tile_bg, tile_fg) = if f.sensitive {
            (p.error.gamma_multiply(0.15), p.error)
        } else if f.is_binary {
            (p.warning.gamma_multiply(0.15), p.warning)
        } else {
            (p.primary_soft, p.primary)
        };
        ui.painter()
            .rect_filled(tile, CornerRadius::same(8), tile_bg);
        let icon = if f.sensitive {
            icons::WARNING
        } else if f.is_binary {
            icons::BINARY
        } else {
            file_icon(&f.name)
        };
        ui.painter().text(
            tile.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(18.0),
            tile_fg,
        );

        // Name + folder.
        let text_left = tile.right() + 10.0;
        let actions_w = if f.is_binary { 26.0 } else { 78.0 };
        let text_w = (inner.right() - text_left - actions_w).max(40.0);
        let name = truncate_galley(ui, &f.name, theme::bold(13.5), p.text, text_w);
        ui.painter()
            .galley(egui::pos2(text_left, inner.top() - 1.0), name, p.text);
        let dir = f.rel.rsplit_once('/').map(|(d, _)| d).unwrap_or(".");
        let dir = truncate_galley(ui, dir, FontId::monospace(11.0), p.text_secondary, text_w);
        ui.painter().galley(
            egui::pos2(text_left, inner.top() + 18.0),
            dir,
            p.text_secondary,
        );

        // Bottom line: tokens + share bar.
        let info = if f.is_binary {
            format!("Binary · {}", format_size(f.size))
        } else {
            format!("~{} tokens", tokens::format_grouped(f.tokens))
        };
        let share = f.tokens as f32 / sum as f32;
        ui.painter().text(
            egui::pos2(inner.left(), inner.bottom()),
            Align2::LEFT_BOTTOM,
            &info,
            FontId::proportional(12.0),
            p.text_secondary,
        );
        if !f.is_binary {
            let pct = format!("{:.1}%", share * 100.0);
            ui.painter().text(
                egui::pos2(inner.right(), inner.bottom()),
                Align2::RIGHT_BOTTOM,
                &pct,
                FontId::proportional(11.5),
                p.text_secondary,
            );
            let bar_left = inner.left() + 118.0;
            let bar_right = inner.right() - 44.0;
            if bar_right > bar_left + 20.0 {
                let y = inner.bottom() - 6.5;
                let track = egui::Rect::from_min_max(
                    egui::pos2(bar_left, y - 2.0),
                    egui::pos2(bar_right, y + 2.0),
                );
                ui.painter()
                    .rect_filled(track, CornerRadius::same(2), p.bg_tertiary);
                let mut fillr = track;
                fillr.set_width((track.width() * share).max(2.0));
                ui.painter().rect_filled(
                    fillr,
                    CornerRadius::same(2),
                    p.primary.gamma_multiply(0.85),
                );
            }
        }

        // Action buttons (top-right).
        let mut x = inner.right();
        let mut btn = |ui: &mut egui::Ui, icon: &str, tip: &str| {
            let r = egui::Rect::from_min_size(
                egui::pos2(x - 24.0, inner.top() - 3.0),
                vec2(24.0, 24.0),
            );
            x -= 26.0;
            // Explicit salt: sibling children would otherwise share an id and swallow clicks.
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(r)
                    .id_salt(("card-btn", fi, icon)),
            );
            icon_button_sized(&mut child, &p, icon, tip, 24.0, 14.0, false).clicked()
        };
        if btn(ui, icons::X, "Remove from selection") {
            action = Some(CardAction::Remove(fi));
        }
        if !f.is_binary {
            if btn(ui, icons::COPY, "Copy to clipboard") {
                action = Some(CardAction::Copy(fi));
            }
            if btn(ui, icons::EYE, "Preview file") {
                action = Some(CardAction::Preview(fi));
            }
        }
        if action.is_none() && resp.double_clicked() && !f.is_binary {
            action = Some(CardAction::Preview(fi));
        }
        resp.on_hover_text_at_pointer(&f.rel);
        action
    }

    fn compose_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        let card = Frame::new()
            .fill(p.bg_secondary)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(14));
        card.show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Task type + model row.
            ui.horizontal(|ui| {
                widgets::caption(ui, &p, "User instructions");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new(icons::GEAR).frame(false))
                        .on_hover_text("Manage custom task types")
                        .clicked()
                    {
                        self.task_draft = crate::app::empty_task();
                        self.task_editing = None;
                        self.task_error = None;
                        self.dialog = Some(Dialog::CustomTasks);
                    }
                    self.task_combo(ui);
                    ui.label(egui::RichText::new("Task type").color(p.text_secondary));
                });
            });
            ui.add_space(4.0);
            let h = self.s.instructions_height.clamp(60.0, 400.0);
            let resp = egui::ScrollArea::vertical()
                .id_salt("instr")
                .max_height(h)
                .show(ui, |ui| {
                    ui.add_sized(
                        vec2(ui.available_width(), h),
                        egui::TextEdit::multiline(&mut self.s.instructions)
                            .hint_text(
                                "Enter your instructions here… (appended as <user_instructions>)",
                            )
                            .margin(Margin::same(8))
                            .desired_width(f32::INFINITY),
                    )
                });
            if resp.inner.changed() {
                self.mark_output_changed();
            }
            // Resize grip.
            let (grip, g) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::drag());
            let gc = if g.hovered() || g.dragged() {
                p.primary
            } else {
                p.border
            };
            ui.painter().line_segment(
                [
                    grip.center() - vec2(18.0, 0.0),
                    grip.center() + vec2(18.0, 0.0),
                ],
                Stroke::new(3.0, gc),
            );
            if g.dragged() {
                self.s.instructions_height = (h + g.drag_delta().y).clamp(60.0, 400.0);
            }
            g.on_hover_cursor(egui::CursorIcon::ResizeVertical);

            ui.add_space(6.0);
            self.model_gauge(ui);
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);

            // Copy bar: options, then the copy button (on its own row when space is short).
            // The threshold leaves room for the options row plus the three buttons.
            let wide = ui.available_width() >= 1092.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;
                let mut tree = self.s.include_tree;
                if widgets::toggle(
                    ui,
                    &p,
                    &mut tree,
                    "Include file tree",
                    "Include the <file_map> tree in the copied content",
                ) {
                    self.s.include_tree = tree;
                    self.mark_output_changed();
                }
                let mut bin = self.s.include_binary_paths;
                if widgets::toggle(
                    ui,
                    &p,
                    &mut bin,
                    "Include binary as paths",
                    "List binary files by path in the copied content",
                ) {
                    self.set_include_binary(bin);
                }
                let mut compress = self.s.compress;
                if widgets::toggle(
                    ui,
                    &p,
                    &mut compress,
                    "Compact code",
                    "Lossy: drops full-line comments and blank lines in code, and trailing \
                     spaces everywhere. Fewer tokens; files on disk are untouched.",
                ) {
                    self.s.compress = compress;
                    self.mark_output_changed();
                }
                let mut style = self.s.output_style;
                egui::ComboBox::from_id_salt("output-style")
                    .selected_text(format!("{}  {}", icons::CODE, style.label()))
                    .width(170.0)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show_ui(ui, |ui| {
                        for s in OutputStyle::ALL {
                            if ui
                                .selectable_value(&mut style, s, s.label())
                                .on_hover_text(s.description())
                                .clicked()
                            {
                                ui.close();
                            }
                        }
                    })
                    .response
                    .on_hover_text(format!("Output format: {}", style.description()));
                if style != self.s.output_style {
                    self.s.output_style = style;
                    self.mark_output_changed();
                }
                if wide {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.copy_buttons(ui)
                    });
                }
            });
            if !wide {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        self.copy_buttons(ui)
                    });
                });
            }
        });
    }

    fn copy_buttons(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        let n = self.selected_count();
        let just_copied = self
            .copied_at
            .is_some_and(|t| t.elapsed().as_secs_f32() < 2.0);
        if just_copied {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        // The options row above uses a wider spacing; the buttons stay on the narrow one
        // so wide and narrow layouts look the same.
        ui.spacing_mut().item_spacing.x = 8.0;
        let label = if just_copied {
            format!("{}  Copied!", icons::CHECK)
        } else {
            format!("{}  Copy all selected ({n} files)", icons::COPY)
        };
        if widgets::primary_button(ui, &p, &label, n > 0, Some(260.0))
            .on_hover_text("Ctrl+Shift+C")
            .clicked()
        {
            self.copy_all();
        }
        if ui
            .add_enabled_ui(n > 0, |ui| {
                widgets::icon_button_sized(
                    ui,
                    &p,
                    icons::FLOPPY_DISK,
                    "Export to a file — Ctrl+Shift+S",
                    34.0,
                    17.0,
                    false,
                )
            })
            .inner
            .clicked()
        {
            self.export_all();
        }
        if widgets::icon_button_sized(
            ui,
            &p,
            icons::CLOCK_COUNTER_CLOCKWISE,
            "Copy history",
            34.0,
            17.0,
            false,
        )
        .clicked()
        {
            self.dialog = Some(Dialog::History);
        }
    }

    fn task_combo(&mut self, ui: &mut egui::Ui) {
        let tasks = self.all_tasks();
        let current = tasks
            .iter()
            .find(|t| t.id == self.s.task_type)
            .map(|t| t.label.clone())
            .unwrap_or_else(|| "None".into());
        let n_default = repocrate::core::tasks::defaults().len();
        let mut chosen = None;
        egui::ComboBox::from_id_salt("task")
            .selected_text(current)
            .width(150.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                ui.label(
                    egui::RichText::new("Default types")
                        .small()
                        .color(self.palette.text_secondary),
                );
                for (i, t) in tasks.iter().enumerate() {
                    if i == n_default {
                        ui.separator();
                        ui.label(
                            egui::RichText::new("Custom types")
                                .small()
                                .color(self.palette.text_secondary),
                        );
                    }
                    let r = ui.selectable_label(self.s.task_type == t.id, &t.label);
                    let r = if t.description.is_empty() {
                        r
                    } else {
                        r.on_hover_text(&t.description)
                    };
                    if r.clicked() {
                        chosen = Some(t.clone());
                        ui.close();
                    }
                }
            });
        if let Some(t) = chosen {
            self.select_task(&t);
        }
    }

    fn model_gauge(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        let (total, exact) = self.total_tokens();
        let mut fit = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(icons::CPU).color(p.text_secondary));
            let current = self.current_model().cloned();
            let label = match &current {
                Some(m) => format!("{}  ({})", m.name, models::format_context(m.context_length)),
                None if self.models_loading => "Loading models…".into(),
                None => "Select a model".into(),
            };
            let mut picked = None;
            let mut refresh = false;
            egui::ComboBox::from_id_salt("model")
                .selected_text(label)
                .width(300.0)
                .height(420.0)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show_ui(ui, |ui| {
                    let search = ui.add(
                        egui::TextEdit::singleline(&mut self.model_search)
                            .hint_text("Search models…")
                            .desired_width(f32::INFINITY),
                    );
                    if !search.has_focus() && !ui.ctx().memory(|m| m.focused().is_some()) {
                        search.request_focus();
                    }
                    let q = self.model_search.to_lowercase();
                    let mut any = false;
                    for m in &self.models {
                        if !q.is_empty()
                            && !m.name.to_lowercase().contains(&q)
                            && !m.id.to_lowercase().contains(&q)
                        {
                            continue;
                        }
                        any = true;
                        let sel = self.s.model.as_deref() == Some(m.id.as_str());
                        if ui
                            .selectable_label(
                                sel,
                                format!(
                                    "{}  ·  {}",
                                    m.name,
                                    models::format_context(m.context_length)
                                ),
                            )
                            .on_hover_text(&m.id)
                            .clicked()
                        {
                            picked = Some(m.id.clone());
                            ui.close();
                        }
                    }
                    if !any {
                        ui.label(
                            egui::RichText::new("No matching models found").color(p.text_secondary),
                        );
                    }
                    ui.separator();
                    if ui
                        .button(if self.models_loading {
                            "Refreshing…"
                        } else {
                            "Refresh models"
                        })
                        .clicked()
                    {
                        refresh = true;
                    }
                });
            if let Some(id) = picked {
                self.s.model = Some(id);
            }
            if refresh {
                self.load_models(true);
            }
            if let Some(err) = &self.models_error {
                ui.label(egui::RichText::new(icons::WARNING).color(p.warning))
                    .on_hover_text(err);
            }

            // Gauge.
            let ctx_len = current.as_ref().map(|m| m.context_length).unwrap_or(0);
            let (pct, level) = models::usage(total, ctx_len);
            let color = match level {
                Usage::Normal => p.success,
                Usage::Medium => p.warning,
                Usage::High => Color32::from_rgb(0xe6, 0x7e, 0x22),
                Usage::Critical => p.error,
            };
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Only once the exact count is in: fitting on the estimate would keep too much.
                if exact
                    && ctx_len > 0
                    && total > ctx_len
                    && ui
                        .add(egui::Button::new(egui::RichText::new("Fit").size(12.0)).small())
                        .on_hover_text(
                            "Deselect the largest files until the payload fits in the model's context",
                        )
                        .clicked()
                {
                    fit = true;
                }
                let text = if ctx_len == 0 {
                    format!("≈{} tokens", tokens::format_grouped(total))
                } else if total > ctx_len {
                    format!(
                        "Exceeds limit by ≈{} tokens",
                        tokens::format_grouped(total - ctx_len)
                    )
                } else {
                    format!(
                        "≈{} / {} tokens  ({pct:.0}%)",
                        tokens::format_grouped(total),
                        tokens::format_grouped(ctx_len)
                    )
                };
                ui.label(
                    egui::RichText::new(text)
                        .size(12.0)
                        .color(if level == Usage::Critical {
                            p.error
                        } else {
                            p.text_secondary
                        }),
                )
                .on_hover_text(ESTIMATE_NOTE);
                let w = ui.available_width().clamp(60.0, 360.0);
                let (r, _) = ui.allocate_exact_size(vec2(w, 8.0), Sense::hover());
                ui.painter()
                    .rect_filled(r, CornerRadius::same(4), p.bg_tertiary);
                if ctx_len > 0 {
                    let mut fr = r;
                    fr.set_width(r.width() * (pct / 100.0).clamp(0.0, 1.0));
                    ui.painter().rect_filled(fr, CornerRadius::same(4), color);
                }
            });
        });
        if fit {
            self.fit_to_context();
        }
    }
}

/// One line of text cut at `width` with an ellipsis.
fn truncate_galley(
    ui: &egui::Ui,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.to_string(),
        egui::TextFormat::simple(font, color),
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}
