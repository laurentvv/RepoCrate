//! Left panel: file tree with tri-state selection and search.

use egui::{Align, Align2, CornerRadius, FontId, Layout, Sense, UiBuilder, vec2};
use repocrate::core::git::ChangeScope;
use repocrate::core::tokens;
use repocrate::core::tree::NodeKind;

use super::icons;
use super::widgets::{self, Check, badge, icon_button};
use crate::app::{Dialog, RepoCrateApp};

const ROW_H: f32 = 24.0;
const INDENT: f32 = 16.0;

enum RowAction {
    ToggleCheck(usize),
    ToggleExpand(usize),
    Preview(usize),
}

impl RepoCrateApp {
    pub fn sidebar_ui(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Files")
                    .font(super::theme::bold(15.0))
                    .color(p.text),
            );
            if !self.files.is_empty() {
                widgets::badge(
                    ui,
                    &self.files.len().to_string(),
                    p.text_secondary,
                    p.bg_tertiary,
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.add_enabled_ui(!self.files.is_empty(), |ui| {
                    if icon_button(ui, &p, icons::ARROWS_IN_SIMPLE, "Collapse all folders")
                        .clicked()
                    {
                        self.expand_all(false);
                    }
                    if icon_button(ui, &p, icons::ARROWS_OUT_SIMPLE, "Expand all folders").clicked()
                    {
                        self.expand_all(true);
                    }
                    if icon_button(ui, &p, icons::SELECTION_SLASH, "Deselect all files").clicked() {
                        self.select_visible(false);
                    }
                    if icon_button(ui, &p, icons::LIST_CHECKS, "Select all files").clicked() {
                        self.select_visible(true);
                    }
                });
                self.git_menu(ui);
            });
        });
        ui.add_space(6.0);
        let search = ui
            .horizontal(|ui| {
                let side = 28.0;
                let w = (ui.available_width() - side - ui.spacing().item_spacing.x).max(60.0);
                let search = ui
                    .allocate_ui(vec2(w, 0.0), |ui| {
                        ui.set_width(w);
                        widgets::search_field(
                            ui,
                            &p,
                            &mut self.search,
                            "Search files…  (Ctrl+F)",
                            "tree-search",
                        )
                    })
                    .inner;
                let on = self.s.search_content;
                if widgets::icon_button_sized(
                    ui,
                    &p,
                    icons::FILE_TEXT,
                    "Also search inside file contents (case-insensitive for ASCII)",
                    side,
                    16.0,
                    on,
                )
                .clicked()
                {
                    self.set_search_content(!on);
                }
                search
            })
            .inner;
        if self.focus_search {
            self.focus_search = false;
            search.request_focus();
        }
        ui.add_space(8.0);

        if self.root.is_none() {
            self.sidebar_empty(ui);
            return;
        }
        if self.files.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                let msg = if self.scan.is_some() {
                    "Building file tree…"
                } else {
                    "No files found in this folder."
                };
                ui.label(egui::RichText::new(msg).color(p.text_secondary));
            });
            return;
        }
        if self.rows.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new("No files match your search.").color(p.text_secondary),
                );
            });
            return;
        }

        let mut action = None;
        let rows = self.rows.clone();
        egui::ScrollArea::vertical()
            .id_salt("tree")
            .auto_shrink([false, false])
            .show_rows(ui, ROW_H, rows.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for &id in &rows[range] {
                    if let Some(a) = self.tree_row(ui, id) {
                        action = Some(a);
                    }
                }
            });
        match action {
            Some(RowAction::ToggleCheck(id)) => match self.tree.nodes[id].kind {
                NodeKind::File(fi) => self.toggle_file(fi),
                NodeKind::Dir { .. } => self.toggle_node(id),
            },
            Some(RowAction::ToggleExpand(id)) => self.toggle_collapsed(id),
            Some(RowAction::Preview(fi)) => {
                self.dialog = Some(Dialog::Preview(self.files[fi].rel.clone()))
            }
            None => {}
        }
    }

    /// Git button of the header: select the files a working tree changed.
    fn git_menu(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        let base = self.git_info.as_ref().and_then(|g| g.base.clone());
        let is_repo = self.git_info.is_some() && !self.files.is_empty();
        let mut scope = None;
        ui.add_enabled_ui(is_repo, |ui| {
            let tip = if is_repo {
                "Select changed files (git)"
            } else {
                ""
            };
            let btn = icon_button(ui, &p, icons::GIT_BRANCH, tip);
            if !is_repo {
                btn.on_disabled_hover_text("Not a git repository");
                return;
            }
            egui::Popup::menu(&btn).show(|ui| {
                if ui
                    .button(format!("{}  Uncommitted changes", icons::GIT_DIFF))
                    .clicked()
                {
                    scope = Some(ChangeScope::Uncommitted);
                }
                if let Some(base) = &base
                    && ui
                        .button(format!("{}  Changes vs {base}", icons::GIT_DIFF))
                        .clicked()
                {
                    scope = Some(ChangeScope::SinceBase(base.clone()));
                }
            });
        });
        if let Some(scope) = scope {
            self.select_git_changes(scope);
        }
    }

    fn sidebar_empty(&mut self, ui: &mut egui::Ui) {
        let p = self.palette;
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new(icons::FOLDER_OPEN)
                    .size(40.0)
                    .color(p.text_disabled),
            );
            ui.add_space(6.0);
            ui.label(egui::RichText::new("No folder open").color(p.text_secondary));
            ui.add_space(10.0);
            if widgets::secondary_button(ui, &p, Some(icons::FOLDER_PLUS), "Open folder").clicked()
            {
                self.pick_folder();
            }
        });
    }

    fn tree_row(&self, ui: &mut egui::Ui, id: usize) -> Option<RowAction> {
        let p = self.palette;
        let node = &self.tree.nodes[id];
        let width = ui.available_width();
        let (rect, row) = ui.allocate_exact_size(vec2(width, ROW_H), Sense::click());
        let (check, enabled) = match node.kind {
            NodeKind::File(fi) => {
                let st = if self.selected[fi] {
                    Check::On
                } else {
                    Check::Off
                };
                (st, self.selectable(fi) || self.selected[fi])
            }
            NodeKind::Dir { .. } => self.node_check(id),
        };
        if row.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(5), p.hover);
        } else if check == Check::On && !node.is_dir() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(5), p.selected);
        }

        let mut action = None;
        let inner = rect.shrink2(vec2(4.0, 0.0));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .id_salt(("tree-row", id))
                .layout(Layout::left_to_right(Align::Center)),
        );
        child.spacing_mut().item_spacing.x = 5.0;
        child.add_space((node.depth.saturating_sub(1)) as f32 * INDENT);

        // Chevron.
        let (chev_rect, chev) = child.allocate_exact_size(vec2(14.0, ROW_H), Sense::click());
        if node.is_dir() {
            let open = self.is_expanded(id) || !self.search.trim().is_empty();
            let icon = if open {
                icons::CARET_DOWN
            } else {
                icons::CARET_RIGHT
            };
            let col = if chev.hovered() {
                p.text
            } else {
                p.text_secondary
            };
            child.painter().text(
                chev_rect.center(),
                Align2::CENTER_CENTER,
                icon,
                FontId::proportional(12.0),
                col,
            );
            if chev.clicked() {
                action = Some(RowAction::ToggleExpand(id));
            }
        }

        if widgets::checkbox(&mut child, &p, check, enabled).clicked() {
            action = Some(RowAction::ToggleCheck(id));
        }

        let (icon, icon_col) = match node.kind {
            NodeKind::Dir { .. } => (
                if self.is_expanded(id) {
                    icons::FOLDER_OPEN
                } else {
                    icons::FOLDER
                },
                p.primary,
            ),
            NodeKind::File(fi) => {
                let f = &self.files[fi];
                if f.is_binary {
                    (icons::BINARY, p.text_secondary)
                } else if f.skipped.is_some() {
                    (icons::FILE_X, p.text_disabled)
                } else {
                    (file_icon(&f.name), p.text_secondary)
                }
            }
        };
        child.label(egui::RichText::new(icon).size(14.0).color(icon_col));

        // Right side (tokens + badges) laid out from the right edge.
        let name_col = if enabled { p.text } else { p.text_disabled };
        let right = child.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if node.tokens > 0 {
                ui.label(
                    egui::RichText::new(tokens::format_compact(node.tokens))
                        .size(11.0)
                        .color(p.text_secondary),
                )
                .on_hover_text(format!("~{} tokens", tokens::format_grouped(node.tokens)));
            }
            match node.kind {
                NodeKind::File(fi) => {
                    let f = &self.files[fi];
                    if let Some(reason) = &f.skipped {
                        badge(ui, "Skipped", p.error, p.error.gamma_multiply(0.15))
                            .on_hover_text(reason);
                    } else if f.is_binary {
                        badge(ui, "Binary", p.warning, p.warning.gamma_multiply(0.15));
                    }
                    if f.sensitive {
                        badge(ui, "Sensitive", p.error, p.error.gamma_multiply(0.15))
                            .on_hover_text(
                                "Looks like a secret (keys, .env, credentials): never selected \
                             automatically, copying it asks for confirmation",
                            );
                    }
                }
                NodeKind::Dir { has_binary, .. } if has_binary && !self.s.include_binary_paths => {
                    badge(ui, "Binary", p.text_secondary, p.bg_tertiary)
                        .on_hover_text("Has binary files");
                }
                _ => {}
            }
            // The name takes the remaining space, left-aligned.
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(
                    egui::Label::new(egui::RichText::new(&node.name).size(13.0).color(name_col))
                        .truncate()
                        .selectable(false),
                );
            });
        });
        let _ = right;

        if action.is_none() {
            if row.double_clicked() {
                if let NodeKind::File(fi) = node.kind
                    && !self.files[fi].is_binary
                {
                    action = Some(RowAction::Preview(fi));
                }
            } else if row.clicked() {
                action = Some(match node.kind {
                    NodeKind::Dir { .. } => RowAction::ToggleExpand(id),
                    NodeKind::File(_) if enabled => RowAction::ToggleCheck(id),
                    NodeKind::File(_) => return None,
                });
            }
        }
        if let NodeKind::File(fi) = node.kind {
            let f = &self.files[fi];
            row.on_hover_text_at_pointer(format!(
                "{}\n{} · ~{} tokens{}",
                f.rel,
                format_size(f.size),
                tokens::format_grouped(f.tokens),
                f.skipped
                    .as_ref()
                    .map(|r| format!("\n{r}"))
                    .unwrap_or_default()
            ));
        }
        action
    }
}

pub fn file_icon(name: &str) -> &'static str {
    let ext = name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "md" | "txt" | "rst" | "markdown" => icons::FILE_TEXT,
        "json" | "toml" | "yaml" | "yml" | "ini" | "cfg" | "conf" | "lock" => icons::SLIDERS,
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" | "ico" | "bmp" => icons::IMAGE,
        "rs" | "js" | "ts" | "tsx" | "jsx" | "py" | "go" | "java" | "c" | "cpp" | "h" | "hpp"
        | "cs" | "rb" | "php" | "swift" | "kt" | "lua" | "sh" | "ps1" | "html" | "css" | "scss"
        | "vue" | "svelte" | "sql" | "dart" | "zig" => icons::FILE_CODE,
        _ => icons::FILE,
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}
