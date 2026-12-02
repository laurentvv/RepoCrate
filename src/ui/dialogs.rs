//! Modal dialogs.

use egui::{Align, CornerRadius, Frame, Id, Layout, Margin, Modal, RichText, Stroke, vec2};
use repocrate::core::ignore_rules::{self, IgnoreMode};
use repocrate::core::{language, tasks, tokens};

use super::icons;
use super::theme;
use super::widgets::{self, icon_button};
use crate::app::{Dialog, PendingAction, RepoCrateApp};
use crate::settings::{self, Workspace};

impl RepoCrateApp {
    pub fn dialogs_ui(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        let p = self.palette;
        let frame = Frame::new()
            .fill(p.bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(18))
            .shadow(ctx.global_style().visuals.window_shadow);
        let screen = ctx.content_rect();
        let backdrop = egui::Color32::from_black_alpha(if p.dark { 150 } else { 90 });
        let modal = Modal::new(Id::unique(("dialog", dialog_key(&dialog))))
            .frame(frame)
            .backdrop_color(backdrop);

        let mut close = false;
        let resp = modal.show(ctx, |ui| {
            let (w, h) = match dialog {
                Dialog::Preview(_) | Dialog::HistoryDetail(_) => {
                    (screen.width() * 0.78, screen.height() * 0.78)
                }
                Dialog::ConfirmUseFolder { .. } => (440.0, 0.0),
                Dialog::ConfirmSensitive(_) => (520.0, 0.0),
                _ => (screen.width().min(640.0) - 40.0, screen.height() * 0.7),
            };
            ui.set_width(w.max(320.0));
            match &dialog {
                Dialog::Preview(rel) => self.preview_dialog(ui, rel, h, &mut close),
                Dialog::IgnorePatterns => self.ignore_dialog(ui, h, &mut close),
                Dialog::Workspaces => self.workspaces_dialog(ui, h, &mut close),
                Dialog::History => self.history_dialog(ui, h, &mut close),
                Dialog::HistoryDetail(i) => self.history_detail_dialog(ui, *i, h, &mut close),
                Dialog::CustomTasks => self.tasks_dialog(ui, h, &mut close),
                Dialog::ConfirmUseFolder { workspace } => {
                    self.confirm_folder_dialog(ui, workspace, &mut close)
                }
                Dialog::ConfirmSensitive(action) => {
                    self.confirm_sensitive_dialog(ui, *action, &mut close)
                }
            }
        });
        if resp.should_close() || close {
            if self.dialog == Some(dialog) {
                self.dialog = None;
            }
            self.gitignores = None;
            // A late answer for a closed dialog is discarded.
            self.gitignores_rx = None;
        }
    }

    fn dialog_title(&self, ui: &mut egui::Ui, icon: &str, title: &str, close: &mut bool) {
        let p = self.palette;
        ui.horizontal(|ui| {
            ui.label(RichText::new(icon).size(18.0).color(p.primary));
            ui.label(RichText::new(title).font(theme::bold(17.0)).color(p.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, &p, icons::X, "Close").clicked() {
                    *close = true;
                }
            });
        });
        ui.add_space(8.0);
    }

    // ------------------------------------------------------------ preview

    fn preview_dialog(&mut self, ui: &mut egui::Ui, rel: &str, h: f32, close: &mut bool) {
        let p = self.palette;
        let Some(&fi) = self.index.get(rel) else {
            self.dialog_title(ui, icons::FILE_X, "File not available", close);
            ui.label(
                RichText::new(format!("{rel} is no longer in the scanned folder."))
                    .color(p.text_secondary),
            );
            return;
        };
        let f = self.files[fi].clone();
        self.dialog_title(ui, super::sidebar::file_icon(&f.name), &f.name, close);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&f.rel)
                    .monospace()
                    .size(12.0)
                    .color(p.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::secondary_button(ui, &p, Some(icons::COPY), "Copy").clicked() {
                    self.copy_text(f.content.to_string(), &f.name);
                }
                let selected = self.selected[fi];
                let (icon, label) = if selected {
                    (icons::X, "Remove from selection")
                } else {
                    (icons::PLUS, "Add to selection")
                };
                if ui
                    .add_enabled_ui(self.selectable(fi) || selected, |ui| {
                        widgets::secondary_button(ui, &p, Some(icon), label)
                    })
                    .inner
                    .clicked()
                {
                    self.toggle_file(fi);
                }
                ui.label(
                    RichText::new(format!("~{} tokens", tokens::format_grouped(f.tokens)))
                        .color(p.text_secondary),
                );
            });
        });
        ui.add_space(8.0);
        let lang = highlight_token(&f.rel);
        let code_theme = egui_extras::syntax_highlighting::CodeTheme::from_style(ui.style());
        Frame::new()
            .fill(p.bg_secondary)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                egui::ScrollArea::both()
                    .max_height(h - 90.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // Large files are shown truncated and without highlighting, so a
                        // multi-megabyte file cannot freeze the interface.
                        const MAX_HIGHLIGHT: usize = 400_000;
                        if f.content.len() > MAX_HIGHLIGHT {
                            let mut cut = MAX_HIGHLIGHT;
                            while !f.content.is_char_boundary(cut) {
                                cut -= 1;
                            }
                            ui.label(
                                RichText::new(format!(
                                    "{}  Preview truncated to the first {} KB of {} KB. \
                                     The full file is still copied.",
                                    icons::INFO,
                                    MAX_HIGHLIGHT / 1000,
                                    f.content.len() / 1000
                                ))
                                .color(p.warning),
                            );
                            ui.add(
                                egui::Label::new(RichText::new(&f.content[..cut]).monospace())
                                    .selectable(true),
                            );
                        } else {
                            egui_extras::syntax_highlighting::code_view_ui(
                                ui,
                                &code_theme,
                                &f.content,
                                &lang,
                            );
                        }
                    });
            });
    }

    // ------------------------------------------------------------ ignore patterns

    /// Collect the `.gitignore` files on a background thread: the walk can take seconds on a
    /// large repository. The result is picked up here, frame after frame.
    fn load_gitignores(&mut self) {
        if self.gitignores_rx.is_none() {
            let Some(root) = self.root.clone() else {
                self.gitignores = Some(Vec::new());
                return;
            };
            let (tx, rx) = crossbeam_channel::bounded(1);
            let ctx = self.ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(ignore_rules::collect_gitignores(&root));
                ctx.request_repaint();
            });
            self.gitignores_rx = Some(rx);
        }
        if let Some(files) = self
            .gitignores_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            self.gitignores_rx = None;
            self.gitignores = Some(files);
        }
    }

    fn ignore_dialog(&mut self, ui: &mut egui::Ui, h: f32, close: &mut bool) {
        let p = self.palette;
        self.dialog_title(ui, icons::PROHIBIT, "Applied Ignore Patterns", close);
        let (mut mode, mut custom) = self
            .ignore_draft
            .clone()
            .unwrap_or((self.s.ignore_mode, self.s.custom_ignores.clone()));

        ui.horizontal(|ui| {
            for (m, label) in [
                (IgnoreMode::Automatic, "Automatic"),
                (IgnoreMode::Global, "Global"),
            ] {
                let active = mode == m;
                let btn = egui::Button::new(RichText::new(label).color(if active {
                    p.cta_text
                } else {
                    p.text
                }))
                .fill(if active { p.primary } else { p.bg_tertiary })
                .corner_radius(CornerRadius::same(theme::RADIUS_MD))
                .min_size(vec2(110.0, 30.0));
                if ui.add(btn).clicked() {
                    mode = m;
                }
            }
        });
        ui.add_space(4.0);
        let explain = match mode {
            IgnoreMode::Automatic => {
                "Uses the project's own .gitignore files (nested ones included) to decide what to ignore. Most accurate for large repositories and monorepos."
            }
            IgnoreMode::Global => {
                "Uses a static global pattern list plus your custom patterns. .gitignore files are not read."
            }
        };
        ui.label(RichText::new(explain).size(12.5).color(p.text_secondary));
        ui.add_space(8.0);
        widgets::search_field(
            ui,
            &p,
            &mut self.ignore_search,
            "Search patterns…",
            "ignore-search",
        );
        ui.add_space(6.0);
        let q = self.ignore_search.to_lowercase();

        if mode == IgnoreMode::Automatic && self.gitignores.is_none() {
            self.load_gitignores();
        }

        egui::ScrollArea::vertical()
            .max_height(h - 220.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                let section = |ui: &mut egui::Ui, title: &str, subtitle: &str, pats: &[String]| {
                    let shown: Vec<&String> = pats
                        .iter()
                        .filter(|s| q.is_empty() || s.to_lowercase().contains(&q))
                        .collect();
                    egui::CollapsingHeader::new(
                        RichText::new(format!("{title}  ·  {} pattern(s)", shown.len())).strong(),
                    )
                    .id_salt(title)
                    .default_open(true)
                    .show(ui, |ui| {
                        ui.label(RichText::new(subtitle).small().color(p.text_secondary));
                        ui.horizontal_wrapped(|ui| {
                            for s in shown {
                                widgets::badge(ui, s, p.text, p.bg_tertiary);
                            }
                        });
                    });
                };
                let defaults: Vec<String> = ignore_rules::DEFAULT_PATTERNS
                    .iter()
                    .map(|s| s.to_string())
                    .collect();
                section(ui, "Default exclusions", "Always applied", &defaults);
                match mode {
                    IgnoreMode::Automatic => match &self.gitignores {
                        None => {
                            ui.horizontal(|ui| {
                                ui.add(egui::Spinner::new().color(p.primary));
                                ui.label(
                                    RichText::new("Reading .gitignore files…")
                                        .color(p.text_secondary),
                                );
                            });
                        }
                        Some(files) if !files.is_empty() => {
                            for g in files {
                                section(
                                    ui,
                                    &format!("Repository rules ({})", g.dir),
                                    &format!("From {}/.gitignore", g.dir.trim_end_matches('/')),
                                    &g.patterns,
                                );
                            }
                        }
                        _ if self.root.is_none() => {
                            ui.label(
                                RichText::new("Select a folder to view ignore patterns.")
                                    .color(p.text_secondary),
                            );
                        }
                        _ => {
                            ui.label(
                                RichText::new("No .gitignore found in this folder.")
                                    .color(p.text_secondary),
                            );
                        }
                    },
                    IgnoreMode::Global => {
                        let global: Vec<String> = ignore_rules::GLOBAL_PATTERNS
                            .iter()
                            .map(|s| s.to_string())
                            .collect();
                        section(ui, "Global exclusions", "Built-in list", &global);
                        ui.add_space(6.0);
                        ui.label(RichText::new("Custom global ignores").strong());
                        let mut remove = None;
                        for (i, c) in custom.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(c).monospace());
                                if widgets::icon_button_sized(
                                    ui,
                                    &p,
                                    icons::X,
                                    "Remove pattern",
                                    20.0,
                                    12.0,
                                    false,
                                )
                                .clicked()
                                {
                                    remove = Some(i);
                                }
                            });
                        }
                        if let Some(i) = remove {
                            custom.remove(i);
                        }
                        ui.horizontal(|ui| {
                            let r = ui.add(
                                egui::TextEdit::singleline(&mut self.new_ignore_pattern)
                                    .hint_text("Enter additional ignore pattern")
                                    .desired_width(260.0),
                            );
                            let enter =
                                r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                            if (widgets::secondary_button(ui, &p, Some(icons::PLUS), "Add pattern")
                                .clicked()
                                || enter)
                                && !self.new_ignore_pattern.trim().is_empty()
                            {
                                let pat = self.new_ignore_pattern.trim().to_string();
                                if !custom.contains(&pat) {
                                    custom.push(pat);
                                }
                                self.new_ignore_pattern.clear();
                            }
                        });
                    }
                }
            });
        self.ignore_draft = Some((mode, custom.clone()));

        ui.add_space(10.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::primary_button(ui, &p, "Save & apply", true, Some(140.0)).clicked() {
                self.apply_ignore_settings(mode, custom);
                self.ignore_draft = None;
                *close = true;
            }
            if widgets::secondary_button(ui, &p, None, "Cancel").clicked() {
                self.ignore_draft = None;
                *close = true;
            }
        });
    }

    // ------------------------------------------------------------ workspaces

    fn workspaces_dialog(&mut self, ui: &mut egui::Ui, h: f32, close: &mut bool) {
        let p = self.palette;
        self.dialog_title(ui, icons::BRIEFCASE, "Workspace Manager", close);
        ui.horizontal(|ui| {
            let r = ui.add(
                egui::TextEdit::singleline(&mut self.new_workspace_name)
                    .hint_text("New workspace name")
                    .desired_width(ui.available_width() - 110.0),
            );
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (widgets::secondary_button(ui, &p, Some(icons::PLUS), "Create").clicked() || enter)
                && !self.new_workspace_name.trim().is_empty()
            {
                let now = settings::now_secs();
                let id = format!("workspace-{now}-{}", self.s.workspaces.len());
                self.s.workspaces.push(Workspace {
                    id: id.clone(),
                    name: self.new_workspace_name.trim().to_string(),
                    folder: None,
                    created_at: now,
                    last_used: now,
                });
                self.new_workspace_name.clear();
                if self.root.is_some() {
                    self.dialog = Some(Dialog::ConfirmUseFolder { workspace: id });
                } else {
                    self.pick_folder_for_workspace(&id);
                }
            }
        });
        ui.add_space(8.0);
        if self.s.workspaces.is_empty() {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("No workspaces yet. Create one to get started.")
                        .color(p.text_secondary),
                )
            });
            ui.add_space(20.0);
            return;
        }
        let mut open = None;
        let mut delete = None;
        let mut assign = None;
        let mut clear = None;
        egui::ScrollArea::vertical()
            .max_height(h - 120.0)
            .show(ui, |ui| {
                for w in &self.s.workspaces {
                    let current = self.s.current_workspace.as_ref() == Some(&w.id);
                    let resp = Frame::new()
                        .fill(if current {
                            p.primary_soft
                        } else {
                            p.bg_secondary
                        })
                        .stroke(Stroke::new(1.0, if current { p.primary } else { p.border }))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&w.name).strong().color(p.text));
                                    ui.label(
                                        RichText::new(
                                            w.folder.as_deref().unwrap_or("No folder assigned"),
                                        )
                                        .monospace()
                                        .size(11.5)
                                        .color(p.text_secondary),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if icon_button(ui, &p, icons::TRASH, "Delete this workspace")
                                        .clicked()
                                    {
                                        delete = Some(w.id.clone());
                                    }
                                    if w.folder.is_some()
                                        && icon_button(ui, &p, icons::X, "Clear folder assignment")
                                            .clicked()
                                    {
                                        clear = Some(w.id.clone());
                                    }
                                    if icon_button(
                                        ui,
                                        &p,
                                        icons::FOLDER_OPEN,
                                        "Set current folder for this workspace",
                                    )
                                    .clicked()
                                    {
                                        assign = Some(w.id.clone());
                                    }
                                });
                            });
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        open = Some(w.id.clone());
                    }
                    ui.add_space(4.0);
                }
            });
        if let Some(id) = delete {
            self.s.workspaces.retain(|w| w.id != id);
            if self.s.current_workspace.as_ref() == Some(&id) {
                self.s.current_workspace = None;
            }
        }
        if let Some(id) = clear
            && let Some(w) = self.s.workspaces.iter_mut().find(|w| w.id == id)
        {
            w.folder = None;
        }
        if let Some(id) = assign {
            match self.s.folder.clone() {
                Some(folder) => {
                    if let Some(w) = self.s.workspaces.iter_mut().find(|w| w.id == id) {
                        w.folder = Some(folder);
                    }
                    self.s.current_workspace = Some(id);
                }
                None => self.notify("Please select a folder first", true),
            }
        }
        if let Some(id) = open {
            let folder = self
                .s
                .workspaces
                .iter()
                .find(|w| w.id == id)
                .and_then(|w| w.folder.clone());
            match folder {
                Some(folder) => {
                    if let Some(w) = self.s.workspaces.iter_mut().find(|w| w.id == id) {
                        w.last_used = settings::now_secs();
                    }
                    self.open_folder(folder.into());
                    self.s.current_workspace = Some(id);
                    *close = true;
                }
                None => self.pick_folder_for_workspace(&id),
            }
        }
    }

    fn pick_folder_for_workspace(&mut self, id: &str) {
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Select a folder for this workspace")
            .pick_folder()
        {
            let key = folder.to_string_lossy().into_owned();
            if let Some(w) = self.s.workspaces.iter_mut().find(|w| w.id == id) {
                w.folder = Some(key);
            }
            self.open_folder(folder);
            self.s.current_workspace = Some(id.to_string());
        }
    }

    fn confirm_folder_dialog(&mut self, ui: &mut egui::Ui, id: &str, close: &mut bool) {
        let p = self.palette;
        self.dialog_title(ui, icons::FOLDER_OPEN, "Use Current Folder?", close);
        ui.label("Do you want to use the current folder for this workspace?");
        ui.label(
            RichText::new(self.s.folder.clone().unwrap_or_default())
                .monospace()
                .color(p.primary),
        );
        ui.add_space(14.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::primary_button(ui, &p, "Yes, use this folder", true, None).clicked() {
                let folder = self.s.folder.clone();
                if let Some(w) = self.s.workspaces.iter_mut().find(|w| w.id == id) {
                    w.folder = folder;
                }
                self.s.current_workspace = Some(id.to_string());
                self.dialog = Some(Dialog::Workspaces);
            }
            if widgets::secondary_button(ui, &p, None, "No, choose another folder").clicked() {
                self.pick_folder_for_workspace(id);
                self.dialog = Some(Dialog::Workspaces);
            }
        });
    }

    // ------------------------------------------------------------ sensitive copy

    fn confirm_sensitive_dialog(
        &mut self,
        ui: &mut egui::Ui,
        action: PendingAction,
        close: &mut bool,
    ) {
        let p = self.palette;
        let exporting = action == PendingAction::Export;
        let destination = if exporting {
            "written to the exported file"
        } else {
            "pasted into the prompt"
        };
        let sensitive = self.selected_sensitive();
        if sensitive.is_empty() {
            *close = true;
            return;
        }
        self.dialog_title(ui, icons::WARNING, "Sensitive files selected", close);
        ui.label(format!(
            "{} selected file(s) look like secrets (keys, .env, credentials). Their content would be {destination}.",
            sensitive.len()
        ));
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .max_height(160.0)
            .show(ui, |ui| {
                for &i in &sensitive {
                    ui.label(RichText::new(&self.files[i].rel).monospace().color(p.error));
                }
            });
        ui.add_space(12.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let anyway = if exporting {
                "Export anyway"
            } else {
                "Copy anyway"
            };
            if widgets::secondary_button(ui, &p, Some(icons::WARNING), anyway).clicked() {
                *close = true;
                if exporting {
                    self.export_all_confirmed();
                } else {
                    self.copy_all_confirmed();
                }
            }
            let deselect = if exporting {
                "Deselect them and export"
            } else {
                "Deselect them and copy"
            };
            if widgets::primary_button(ui, &p, deselect, true, None).clicked() {
                for i in sensitive {
                    self.selected[i] = false;
                }
                self.mark_selection_changed();
                *close = true;
                if exporting {
                    self.export_all_confirmed();
                } else {
                    self.copy_all_confirmed();
                }
            }
            if widgets::secondary_button(ui, &p, None, "Cancel").clicked() {
                *close = true;
            }
        });
    }

    // ------------------------------------------------------------ history

    fn history_dialog(&mut self, ui: &mut egui::Ui, h: f32, close: &mut bool) {
        let p = self.palette;
        self.dialog_title(ui, icons::CLOCK_COUNTER_CLOCKWISE, "Copy History", close);
        let mut keep = self.s.keep_history;
        if widgets::toggle(
            ui,
            &p,
            &mut keep,
            "Keep copy history",
            "Copied payloads are stored in plain text in the settings file (last 20, up to 1 MB each). \
             Turning this off erases them.",
        ) {
            self.s.set_keep_history(keep);
        }
        ui.add_space(6.0);
        if self.s.history.is_empty() {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| {
                let msg = if self.s.keep_history {
                    "No copy history available"
                } else {
                    "Copy history is off: nothing is stored"
                };
                ui.label(RichText::new(msg).color(p.text_secondary))
            });
            ui.add_space(20.0);
            return;
        }
        let mut copy = None;
        let mut open = None;
        egui::ScrollArea::vertical()
            .max_height(h - 110.0)
            .show(ui, |ui| {
                for (i, e) in self.s.history.iter().enumerate() {
                    let resp = Frame::new()
                        .fill(p.bg_secondary)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(settings::format_timestamp(e.timestamp)).strong(),
                                );
                                widgets::badge(ui, &e.label, p.primary, p.primary_soft);
                                widgets::badge(
                                    ui,
                                    &format!("~{} tokens", tokens::format_compact(e.tokens)),
                                    p.text_secondary,
                                    p.bg_tertiary,
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let enabled = !e.content_dropped;
                                    if ui
                                        .add_enabled_ui(enabled, |ui| {
                                            icon_button(ui, &p, icons::COPY, "Copy to clipboard")
                                        })
                                        .inner
                                        .clicked()
                                    {
                                        copy = Some(i);
                                    }
                                });
                            });
                            if let Some(folder) = &e.folder {
                                ui.label(
                                    RichText::new(folder)
                                        .monospace()
                                        .size(11.5)
                                        .color(p.text_secondary),
                                );
                            }
                            let preview: String = if e.content_dropped {
                                "Too large to keep (over 1 MB): only these details were saved."
                                    .to_string()
                            } else {
                                e.content
                                    .lines()
                                    .filter(|l| !l.starts_with('<'))
                                    .take(2)
                                    .collect::<Vec<_>>()
                                    .join("  ")
                            };
                            let preview: String = preview.chars().take(110).collect();
                            ui.add(
                                egui::Label::new(
                                    RichText::new(preview).size(12.0).color(p.text_secondary),
                                )
                                .truncate(),
                            );
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        open = Some(i);
                    }
                    ui.add_space(4.0);
                }
            });
        if let Some(i) = copy {
            let text = self.s.history[i].content.clone();
            self.copy_text(text, "History entry");
        }
        if let Some(i) = open {
            self.dialog = Some(Dialog::HistoryDetail(i));
        }
        ui.add_space(8.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::secondary_button(ui, &p, Some(icons::TRASH), "Clear history").clicked() {
                self.s.history.clear();
            }
        });
    }

    fn history_detail_dialog(&mut self, ui: &mut egui::Ui, i: usize, h: f32, close: &mut bool) {
        let p = self.palette;
        let Some(e) = self.s.history.get(i).cloned() else {
            *close = true;
            return;
        };
        let exported = e.label.ends_with("export");
        let (title, done) = if exported {
            ("Exported Content Detail", "Exported")
        } else {
            ("Copied Content Detail", "Copied")
        };
        self.dialog_title(ui, icons::CLIPBOARD_TEXT, title, close);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{done} on {}",
                    settings::format_timestamp(e.timestamp)
                ))
                .color(p.text_secondary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let copyable = !e.content_dropped;
                if ui
                    .add_enabled_ui(copyable, |ui| {
                        widgets::secondary_button(ui, &p, Some(icons::COPY), "Copy to clipboard")
                    })
                    .inner
                    .clicked()
                {
                    self.copy_text(e.content.clone(), "History entry");
                }
                if widgets::secondary_button(ui, &p, Some(icons::ARROW_COUNTER_CLOCKWISE), "Back")
                    .clicked()
                {
                    self.dialog = Some(Dialog::History);
                }
            });
        });
        ui.add_space(6.0);
        Frame::new()
            .fill(p.bg_secondary)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                egui::ScrollArea::both()
                    .max_height(h - 90.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if e.content_dropped {
                            ui.label(
                                RichText::new(
                                    "This payload was over 1 MB, so it was not stored. \
                                     Only its date, size and folder were kept.",
                                )
                                .color(p.text_secondary),
                            );
                        }
                        ui.add(
                            egui::Label::new(RichText::new(&e.content).monospace().size(12.0))
                                .selectable(true),
                        );
                    });
            });
    }

    // ------------------------------------------------------------ custom task types

    fn tasks_dialog(&mut self, ui: &mut egui::Ui, h: f32, close: &mut bool) {
        let p = self.palette;
        let title = if self.task_editing.is_some() {
            "Edit Custom Task Type"
        } else {
            "Add Custom Task Type"
        };
        self.dialog_title(ui, icons::SPARKLE, title, close);
        egui::Grid::new("task-form")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Task type name");
                ui.add(
                    egui::TextEdit::singleline(&mut self.task_draft.label)
                        .hint_text("Enter task type name")
                        .desired_width(f32::INFINITY),
                );
                ui.end_row();
                ui.label("Description");
                ui.add(
                    egui::TextEdit::singleline(&mut self.task_draft.description)
                        .hint_text("Enter a short description")
                        .desired_width(f32::INFINITY),
                );
                ui.end_row();
            });
        ui.label("Task type prompt");
        ui.add_sized(
            vec2(ui.available_width(), 130.0),
            egui::TextEdit::multiline(&mut self.task_draft.prompt)
                .hint_text("Enter task type prompt"),
        );
        if let Some(err) = &self.task_error {
            ui.label(RichText::new(err).color(p.error));
        }
        ui.add_space(6.0);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = if self.task_editing.is_some() {
                "Update task type"
            } else {
                "Add task type"
            };
            if widgets::primary_button(ui, &p, label, true, Some(160.0)).clicked() {
                let all = self.all_tasks();
                match tasks::validate_label(
                    &self.task_draft.label,
                    &all,
                    self.task_editing.as_deref(),
                ) {
                    Err(e) => self.task_error = Some(e.into()),
                    Ok(()) => {
                        let mut t = self.task_draft.clone();
                        t.label = t.label.trim().to_string();
                        match &self.task_editing {
                            Some(id) => {
                                t.id = id.clone();
                                if let Some(slot) =
                                    self.s.custom_tasks.iter_mut().find(|x| &x.id == id)
                                {
                                    *slot = t;
                                }
                            }
                            None => {
                                t.id = tasks::unique_id(&t.label, &all);
                                self.s.custom_tasks.push(t);
                            }
                        }
                        self.task_draft = crate::app::empty_task();
                        self.task_editing = None;
                        self.task_error = None;
                    }
                }
            }
            let secondary = if self.task_editing.is_some() {
                "Cancel"
            } else {
                "Clear"
            };
            if widgets::secondary_button(ui, &p, None, secondary).clicked() {
                self.task_draft = crate::app::empty_task();
                self.task_editing = None;
                self.task_error = None;
            }
        });

        if !self.s.custom_tasks.is_empty() {
            ui.add_space(10.0);
            ui.separator();
            ui.label(RichText::new("Existing custom task types").strong());
            let mut edit = None;
            let mut delete = None;
            egui::ScrollArea::vertical()
                .max_height((h - 360.0).max(120.0))
                .show(ui, |ui| {
                    for t in &self.s.custom_tasks {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&t.label).strong());
                                if !t.description.is_empty() {
                                    ui.label(
                                        RichText::new(&t.description)
                                            .small()
                                            .color(p.text_secondary),
                                    );
                                }
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, &p, icons::TRASH, "Delete").clicked() {
                                    delete = Some(t.id.clone());
                                }
                                if icon_button(ui, &p, icons::PENCIL_SIMPLE, "Edit").clicked() {
                                    edit = Some(t.clone());
                                }
                            });
                        });
                    }
                });
            if let Some(t) = edit {
                self.task_editing = Some(t.id.clone());
                self.task_draft = t;
                self.task_error = None;
            }
            if let Some(id) = delete {
                self.s.custom_tasks.retain(|t| t.id != id);
                if self.s.task_type == id {
                    self.s.task_type = "none".into();
                }
            }
        }
    }
}

/// Token understood by syntect's default syntax set: a file extension it knows, or a close
/// relative (the bundled set has no TypeScript or TOML grammar).
fn highlight_token(rel: &str) -> String {
    let ext = std::path::Path::new(rel)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "ts" | "tsx" | "mts" | "cts" | "jsx" | "mjs" | "cjs" => "js".into(),
        "toml" | "cfg" | "conf" => "ini".into(),
        "" => language::for_path(rel).into_owned(),
        _ => ext,
    }
}

fn dialog_key(d: &Dialog) -> &'static str {
    match d {
        Dialog::Preview(_) => "preview",
        Dialog::IgnorePatterns => "ignore",
        Dialog::Workspaces => "workspaces",
        Dialog::History => "history",
        Dialog::HistoryDetail(_) => "history-detail",
        Dialog::CustomTasks => "tasks",
        Dialog::ConfirmUseFolder { .. } => "confirm",
        Dialog::ConfirmSensitive(_) => "confirm-sensitive",
    }
}
