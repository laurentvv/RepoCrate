//! Application state and the non-visual half of the app (scans, selection, copy).

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender};
use rayon::prelude::*;
use repocrate::core::budget;
use repocrate::core::format::{self, CopyOptions};
use repocrate::core::git::{self, ChangeScope};
use repocrate::core::ignore_rules::GitignoreFile;
use repocrate::core::models::{self, ModelInfo};
use repocrate::core::scan::{self, FileEntry, ScanEvent, ScanHandle, ScanRequest};
use repocrate::core::search;
use repocrate::core::tasks::{self, TaskType};
use repocrate::core::tokens;
use repocrate::core::tree::{FileTree, NodeId, NodeKind};
use repocrate::core::watcher::{ChangeBatch, FolderWatcher};

use crate::settings::{self, HistoryEntry, Settings, ThemeChoice};
use crate::ui::theme::{self, Palette};
use crate::ui::widgets::Check;

/// Which dialog is open.
#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    /// Keyed by relative path: file indices change on every rescan.
    Preview(String),
    IgnorePatterns,
    Workspaces,
    History,
    HistoryDetail(usize),
    CustomTasks,
    ConfirmUseFolder {
        workspace: String,
    },
    ConfirmSensitiveCopy,
}

/// What the sensitive-file confirmation dialog leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingAction {
    Copy,
    Export,
}

pub struct Toast {
    pub text: String,
    pub error: bool,
    pub at: Instant,
}

pub struct ScanState {
    pub handle: ScanHandle,
    /// Each scan has its own channel: events of a cancelled scan can never reach its successor.
    rx: Receiver<ScanEvent>,
    pub progress: (usize, usize),
    pub refresh: bool,
}

/// Debounced computation of the exact token count of the clipboard payload.
pub struct TotalTokens {
    pub generation: u64,
    pub value: Option<usize>,
    /// Tokens saved by compact mode (uncompressed minus compressed payload), when known.
    pub saved: Option<usize>,
    pub dirty_since: Option<Instant>,
}

/// What is known about the opened folder as a git working tree.
#[derive(Debug, Clone)]
pub struct GitInfo {
    /// The branch pull requests usually target, when one was found.
    pub base: Option<String>,
}

type TotalMsg = (u64, usize, Option<usize>);

pub struct RepoCrateApp {
    pub s: Settings,
    pub palette: Palette,

    // Folder data.
    pub root: Option<PathBuf>,
    pub files: Vec<FileEntry>,
    pub index: HashMap<String, usize>,
    pub tree: FileTree,
    pub selected: Vec<bool>,
    pub collapsed: BTreeSet<String>,
    /// (selectable, selected) per tree node.
    pub counts: Vec<(usize, usize)>,
    /// Flattened visible rows of the tree.
    pub rows: Vec<NodeId>,
    pub rows_dirty: bool,
    pub search: String,
    pub search_applied: String,
    /// Nodes matching the search (or with matching descendants).
    pub search_hits: Vec<bool>,
    /// Per file: its path (or, with content search on, its content) matches the search.
    pub search_file_hits: Vec<bool>,
    pub card_filter: String,

    pub scan: Option<ScanState>,
    watcher: Option<FolderWatcher>,
    watch_tx: Sender<ChangeBatch>,
    watch_rx: Receiver<ChangeBatch>,
    pub pending_reload: Option<Instant>,
    pub last_scan_ms: Option<u128>,
    pub error: Option<String>,

    // Models.
    pub models: Vec<ModelInfo>,
    pub models_loading: bool,
    pub models_error: Option<String>,
    models_rx: Receiver<Result<Vec<ModelInfo>, String>>,
    models_tx: Sender<Result<Vec<ModelInfo>, String>>,
    pub model_search: String,

    // Totals.
    pub total: TotalTokens,
    total_tx: Sender<TotalMsg>,
    total_rx: Receiver<TotalMsg>,

    // Git. `None` = not a repository, or not probed yet.
    pub git_info: Option<GitInfo>,
    git_probe_rx: Option<Receiver<Option<GitInfo>>>,
    git_select_rx: Option<Receiver<Result<Vec<String>, String>>>,

    pub dialog: Option<Dialog>,
    /// What a pending confirmation dialog (sensitive files) will do once confirmed.
    pub pending_action: PendingAction,
    pub toast: Option<Toast>,
    pub copied_at: Option<Instant>,
    pub ctx: egui::Context,

    // Dialog-local state.
    pub new_workspace_name: String,
    pub new_ignore_pattern: String,
    pub ignore_search: String,
    pub ignore_draft: Option<(repocrate::core::ignore_rules::IgnoreMode, Vec<String>)>,
    pub gitignores: Option<Vec<GitignoreFile>>,
    /// Pending background read of the `.gitignore` files; dropped to discard the result.
    pub gitignores_rx: Option<Receiver<Vec<GitignoreFile>>>,
    pub task_draft: TaskType,
    pub task_editing: Option<String>,
    pub task_error: Option<String>,
    pub focus_search: bool,
}

impl RepoCrateApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let s: Settings = cc
            .storage
            .and_then(|st| eframe::get_value(st, settings::STORAGE_KEY))
            .unwrap_or_default();
        theme::install(&cc.egui_ctx);
        apply_theme_choice(&cc.egui_ctx, s.theme);
        egui_extras::install_image_loaders(&cc.egui_ctx);

        let (watch_tx, watch_rx) = crossbeam_channel::unbounded();
        let (models_tx, models_rx) = crossbeam_channel::unbounded();
        let (total_tx, total_rx) = crossbeam_channel::unbounded();

        let mut app = Self {
            palette: Palette::for_theme(cc.egui_ctx.theme()),
            s,
            root: None,
            files: Vec::new(),
            index: HashMap::new(),
            tree: FileTree::default(),
            selected: Vec::new(),
            collapsed: BTreeSet::new(),
            counts: Vec::new(),
            rows: Vec::new(),
            rows_dirty: true,
            search: String::new(),
            search_applied: String::new(),
            search_hits: Vec::new(),
            search_file_hits: Vec::new(),
            card_filter: String::new(),
            scan: None,
            watcher: None,
            watch_tx,
            watch_rx,
            pending_reload: None,
            last_scan_ms: None,
            error: None,
            models: Vec::new(),
            models_loading: false,
            models_error: None,
            models_rx,
            models_tx,
            model_search: String::new(),
            total: TotalTokens {
                generation: 0,
                value: Some(0),
                saved: None,
                dirty_since: None,
            },
            total_tx,
            total_rx,
            git_info: None,
            git_probe_rx: None,
            git_select_rx: None,
            dialog: None,
            pending_action: PendingAction::Copy,
            toast: None,
            copied_at: None,
            ctx: cc.egui_ctx.clone(),
            new_workspace_name: String::new(),
            new_ignore_pattern: String::new(),
            ignore_search: String::new(),
            ignore_draft: None,
            gitignores: None,
            gitignores_rx: None,
            task_draft: empty_task(),
            task_editing: None,
            task_error: None,
            focus_search: false,
        };
        app.load_models(false);
        // A folder given on the command line wins over the last opened one.
        let cli = std::env::args_os()
            .nth(1)
            .map(PathBuf::from)
            .filter(|p| p.is_dir());
        let last = app
            .s
            .folder
            .clone()
            .map(PathBuf::from)
            .filter(|p| p.is_dir());
        if let Some(folder) = cli.or(last) {
            app.open_folder(folder);
        }
        app
    }

    // ---------------------------------------------------------------- folder & scan

    pub fn pick_folder(&mut self) {
        let mut dialog = rfd::FileDialog::new().set_title("Select a folder to import");
        if let Some(root) = &self.root {
            dialog = dialog.set_directory(root);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.s.current_workspace = None;
            self.open_folder(folder);
        }
    }

    pub fn open_folder(&mut self, folder: PathBuf) {
        self.save_selection();
        let key = folder.to_string_lossy().into_owned();
        self.s.folder = Some(key.clone());
        self.s.remember_folder(&key);
        self.collapsed = self.s.collapsed.get(&key).cloned().unwrap_or_default();
        self.root = Some(folder);
        self.files.clear();
        self.index.clear();
        self.tree = FileTree::default();
        self.selected.clear();
        self.gitignores = None;
        self.gitignores_rx = None;
        self.git_info = None;
        self.git_probe_rx = None;
        self.git_select_rx = None;
        self.search.clear();
        self.watcher = None;
        self.start_scan(false);
    }

    pub fn refresh(&mut self) {
        if self.root.is_some() {
            self.save_selection();
            self.gitignores = None;
            self.gitignores_rx = None;
            self.start_scan(true);
        }
    }

    fn start_scan(&mut self, refresh: bool) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if let Some(prev) = self.scan.take() {
            prev.handle.cancel();
        }
        self.error = None;
        let previous: HashMap<String, FileEntry> = if refresh {
            self.files
                .iter()
                .map(|f| (f.rel.clone(), f.clone()))
                .collect()
        } else {
            HashMap::new()
        };
        let req = ScanRequest {
            root,
            mode: self.s.ignore_mode,
            custom_ignores: self.s.custom_ignores.clone(),
        };
        let ctx = self.ctx.clone();
        let (tx, rx) = crossbeam_channel::unbounded();
        let handle = scan::start(req, previous, tx, move || ctx.request_repaint());
        self.scan = Some(ScanState {
            handle,
            rx,
            progress: (0, 0),
            refresh,
        });
    }

    pub fn cancel_scan(&mut self) {
        if let Some(scan) = self.scan.take() {
            scan.handle.cancel();
            self.notify("Directory loading cancelled", false);
        }
    }

    fn on_scan_done(&mut self, files: Vec<FileEntry>, elapsed_ms: u128) {
        let refresh = self.scan.as_ref().is_some_and(|s| s.refresh);
        self.scan = None;
        self.last_scan_ms = Some(elapsed_ms);
        let key = self.s.folder.clone().unwrap_or_default();
        let saved = self.s.selections.get(&key).cloned();

        self.index = files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.rel.clone(), i))
            .collect();
        self.tree = FileTree::build(&files);
        self.files = files;
        self.selected = vec![false; self.files.len()];
        match saved {
            // Keep the previous selection for files that still exist.
            Some(sel) => {
                for rel in sel {
                    if let Some(&i) = self.index.get(&rel)
                        && self.selectable(i)
                    {
                        self.selected[i] = true;
                    }
                }
            }
            // First visit: select every usable file, as PasteMax does, except likely secrets.
            None => {
                for i in 0..self.files.len() {
                    self.selected[i] = self.auto_selectable(i);
                }
            }
        }
        self.search_applied = String::from("\u{0}"); // force a search refresh
        self.rows_dirty = true;
        self.mark_selection_changed();
        if !refresh {
            self.notify(&format!("Found {} files", self.files.len()), false);
            self.probe_git();
        }
        self.start_watcher();
    }

    /// Find out, off the UI thread, whether the folder is a git repository and its base branch.
    fn probe_git(&mut self) {
        self.git_info = None;
        self.git_probe_rx = None;
        let Some(root) = self.root.clone() else {
            return;
        };
        let (tx, rx) = crossbeam_channel::bounded(1);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let info = git::is_repo(&root).then(|| GitInfo {
                base: git::default_base(&root),
            });
            let _ = tx.send(info);
            ctx.request_repaint();
        });
        self.git_probe_rx = Some(rx);
    }

    /// List the files changed in `scope` on a background thread; the selection is replaced
    /// when the answer arrives (see `pump`).
    pub fn select_git_changes(&mut self, scope: ChangeScope) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let (tx, rx) = crossbeam_channel::bounded(1);
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let res = git::changed_files(&root, &scope).map_err(|e| e.to_string());
            let _ = tx.send(res);
            ctx.request_repaint();
        });
        self.git_select_rx = Some(rx);
    }

    fn apply_git_selection(&mut self, paths: Vec<String>) {
        let mut targets = Vec::new();
        let mut sensitive = 0usize;
        for rel in &paths {
            let Some(&i) = self.index.get(rel) else {
                continue;
            };
            if self.auto_selectable(i) {
                targets.push(i);
            } else if self.selectable(i) && self.files[i].sensitive {
                sensitive += 1;
            }
        }
        if targets.is_empty() && sensitive == 0 {
            // Keep the current selection: replacing it with nothing would only lose work.
            self.notify("No changed files", false);
            return;
        }
        self.selected.iter_mut().for_each(|s| *s = false);
        for &i in &targets {
            self.selected[i] = true;
        }
        self.mark_selection_changed();
        let n = targets.len();
        let mut msg = format!("Selected {n} changed file{}", if n == 1 { "" } else { "s" });
        if sensitive > 0 {
            msg.push_str(&format!(" ({sensitive} sensitive skipped)"));
        }
        self.notify(&msg, false);
    }

    /// Deselect the largest selected files until the payload fits the model's context.
    ///
    /// Needs the exact payload count: the estimate shown while counting ignores the file map
    /// and wrappers, and would keep too many files. In compact mode the budget is computed on
    /// the uncompressed payload, which errs on the safe side.
    pub fn fit_to_context(&mut self) {
        let Some(ctx_len) = self.current_model().map(|m| m.context_length) else {
            return;
        };
        let Some(total) = self.total.value else {
            return;
        };
        let overhead =
            (total + self.total.saved.unwrap_or(0)).saturating_sub(self.selected_file_tokens());
        let files: Vec<(usize, usize)> = (0..self.files.len())
            .filter(|&i| self.selected[i])
            .map(|i| (i, self.files[i].tokens))
            .collect();
        let drop = budget::files_to_drop(&files, overhead, ctx_len);
        if drop.is_empty() {
            return;
        }
        for &i in &drop {
            self.selected[i] = false;
        }
        self.mark_selection_changed();
        let n = drop.len();
        self.notify(
            &format!(
                "Deselected {n} file{} to fit the context",
                if n == 1 { "" } else { "s" }
            ),
            false,
        );
    }

    fn start_watcher(&mut self) {
        self.watcher = None;
        if !self.s.auto_reload {
            return;
        }
        let Some(root) = &self.root else { return };
        let ctx = self.ctx.clone();
        match FolderWatcher::start(
            root,
            Duration::from_millis(500),
            self.watch_tx.clone(),
            move || ctx.request_repaint(),
        ) {
            Ok(w) => self.watcher = Some(w),
            Err(e) => self.notify(&format!("File watcher unavailable: {e}"), true),
        }
    }

    pub fn set_auto_reload(&mut self, on: bool) {
        self.s.auto_reload = on;
        if on {
            self.start_watcher();
        } else {
            self.watcher = None;
        }
    }

    /// Poll background channels. Called once per frame.
    pub fn pump(&mut self) {
        // Only the current scan's channel is read; a finished event ends the loop because it
        // replaces (or clears) `self.scan`.
        while let Some(ev) = self.scan.as_ref().and_then(|s| s.rx.try_recv().ok()) {
            match ev {
                ScanEvent::Progress { dirs, files } => {
                    if let Some(s) = &mut self.scan {
                        s.progress = (dirs, files);
                    }
                }
                ScanEvent::Done { files, elapsed_ms } => self.on_scan_done(files, elapsed_ms),
                ScanEvent::Cancelled => self.scan = None,
                ScanEvent::Failed(e) => {
                    self.scan = None;
                    self.error = Some(e);
                }
            }
        }
        while let Ok(batch) = self.watch_rx.try_recv() {
            if !batch.paths.is_empty() {
                self.pending_reload = Some(Instant::now());
            }
        }
        if let Some(t) = self.pending_reload {
            if self.scan.is_none() && t.elapsed() >= Duration::from_millis(300) {
                self.pending_reload = None;
                self.refresh();
            } else {
                self.ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        while let Ok(res) = self.models_rx.try_recv() {
            self.models_loading = false;
            match res {
                Ok(m) => {
                    self.models = m;
                    self.models_error = None;
                }
                Err(e) => {
                    self.models_error = Some(e);
                    if self.models.is_empty() {
                        self.models = models::load_cached(true).unwrap_or_else(models::fallback);
                    }
                }
            }
            self.ensure_valid_model();
        }
        while let Ok((generation, value, saved)) = self.total_rx.try_recv() {
            if generation == self.total.generation {
                self.total.value = Some(value);
                self.total.saved = saved;
            }
        }
        if let Some(info) = self.git_probe_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.git_probe_rx = None;
            self.git_info = info;
        }
        if let Some(res) = self
            .git_select_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            self.git_select_rx = None;
            match res {
                Ok(paths) => self.apply_git_selection(paths),
                Err(e) => self.notify(&e, true),
            }
        }
        if let Some(since) = self.total.dirty_since {
            if since.elapsed() >= Duration::from_millis(250) {
                self.total.dirty_since = None;
                self.spawn_total_count();
            } else {
                self.ctx.request_repaint_after(Duration::from_millis(60));
            }
        }
        if self.search != self.search_applied {
            self.apply_search();
        }
        if self.rows_dirty {
            self.rebuild_rows();
        }
    }

    // ---------------------------------------------------------------- models

    pub fn load_models(&mut self, force: bool) {
        if !force && let Some(cached) = models::load_cached(false) {
            self.models = cached;
            self.ensure_valid_model();
            return;
        }
        if self.models_loading {
            return;
        }
        self.models_loading = true;
        let tx = self.models_tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(models::fetch().map_err(|e| format!("Failed to load models: {e}")));
            ctx.request_repaint();
        });
    }

    /// Fall back to the default model when none is chosen or the saved one is not listed.
    fn ensure_valid_model(&mut self) {
        if self
            .s
            .model
            .as_ref()
            .is_none_or(|id| !self.models.iter().any(|m| &m.id == id))
        {
            self.s.model = default_model(&self.models);
        }
    }

    pub fn current_model(&self) -> Option<&ModelInfo> {
        let id = self.s.model.as_ref()?;
        self.models.iter().find(|m| &m.id == id)
    }

    // ---------------------------------------------------------------- selection

    pub fn selectable(&self, i: usize) -> bool {
        let f = &self.files[i];
        f.skipped.is_none() && (self.s.include_binary_paths || !f.is_binary)
    }

    /// Selectable by bulk actions (first visit, select all, folder checkbox): sensitive files
    /// (`.env`, keys, credentials) can only be ticked one by one.
    pub fn auto_selectable(&self, i: usize) -> bool {
        self.selectable(i) && !self.files[i].sensitive
    }

    pub fn toggle_file(&mut self, i: usize) {
        if self.selectable(i) || self.selected[i] {
            self.selected[i] = !self.selected[i];
            self.mark_selection_changed();
        }
    }

    pub fn set_file(&mut self, i: usize, on: bool) {
        if self.selected[i] != on && (!on || self.selectable(i)) {
            self.selected[i] = on;
            self.mark_selection_changed();
        }
    }

    pub fn toggle_node(&mut self, id: NodeId) {
        let (selectable, selected) = self.counts.get(id).copied().unwrap_or((0, 0));
        let on = selected < selectable;
        let mut list = Vec::new();
        self.tree.files_under(id, &mut list);
        for i in list {
            if self.auto_selectable(i) {
                self.selected[i] = on;
            } else if !on {
                self.selected[i] = false;
            }
        }
        self.mark_selection_changed();
    }

    pub fn node_check(&self, id: NodeId) -> (Check, bool) {
        let (selectable, selected) = self.counts.get(id).copied().unwrap_or((0, 0));
        let state = if selectable == 0 || selected == 0 {
            Check::Off
        } else if selected >= selectable {
            Check::On
        } else {
            Check::Partial
        };
        (state, selectable > 0)
    }

    /// Select (or deselect) every file visible with the current search.
    pub fn select_visible(&mut self, on: bool) {
        let searching = !self.search.trim().is_empty();
        if searching && self.search != self.search_applied {
            self.apply_search();
        }
        for i in 0..self.files.len() {
            // Exactly the files the tree shows as hits (path, or content when enabled).
            if searching && !self.search_file_hits.get(i).copied().unwrap_or(false) {
                continue;
            }
            if on {
                if self.auto_selectable(i) {
                    self.selected[i] = true;
                }
            } else {
                self.selected[i] = false;
            }
        }
        self.mark_selection_changed();
    }

    pub fn set_include_binary(&mut self, on: bool) {
        self.s.include_binary_paths = on;
        for i in 0..self.files.len() {
            if self.files[i].is_binary
                && self.files[i].skipped.is_none()
                && !self.files[i].sensitive
            {
                self.selected[i] = on;
            }
        }
        self.mark_selection_changed();
    }

    pub fn mark_selection_changed(&mut self) {
        self.recount();
        self.total.generation += 1;
        self.total.value = None;
        self.total.saved = None;
        self.total.dirty_since = Some(Instant::now());
        self.ctx.request_repaint_after(Duration::from_millis(260));
    }

    pub fn mark_output_changed(&mut self) {
        self.mark_selection_changed();
    }

    fn recount(&mut self) {
        let n = self.tree.nodes.len();
        let mut counts = vec![(0usize, 0usize); n];
        // Nodes are created parent-before-child, so a reverse pass aggregates bottom-up.
        for id in (0..n).rev() {
            if let NodeKind::File(fi) = self.tree.nodes[id].kind {
                // Folder checkboxes only drive non-sensitive files; a sensitive file ticked by
                // hand still counts as selected.
                let sel = self.auto_selectable(fi);
                counts[id] = (usize::from(sel), usize::from(self.selected[fi]));
            }
            if let Some(parent) = self.tree.nodes[id].parent {
                counts[parent].0 += counts[id].0;
                counts[parent].1 += counts[id].1;
            }
        }
        self.counts = counts;
    }

    fn save_selection(&mut self) {
        let Some(key) = self.s.folder.clone() else {
            return;
        };
        if self.files.is_empty() {
            return;
        }
        let sel: BTreeSet<String> = self
            .files
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(f, _)| f.rel.clone())
            .collect();
        self.s.selections.insert(key.clone(), sel);
        self.s.collapsed.insert(key, self.collapsed.clone());
    }

    pub fn selected_files(&self) -> Vec<&FileEntry> {
        self.files
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(f, _)| f)
            .collect()
    }

    pub fn selected_count(&self) -> usize {
        self.selected.iter().filter(|s| **s).count()
    }

    pub fn selected_file_tokens(&self) -> usize {
        self.files
            .iter()
            .zip(&self.selected)
            .filter(|(_, s)| **s)
            .map(|(f, _)| f.tokens)
            .sum()
    }

    // ---------------------------------------------------------------- tree view

    pub fn toggle_collapsed(&mut self, id: NodeId) {
        let rel = self.tree.nodes[id].rel.clone();
        if !self.collapsed.remove(&rel) {
            self.collapsed.insert(rel);
        }
        self.rows_dirty = true;
    }

    pub fn is_expanded(&self, id: NodeId) -> bool {
        !self.collapsed.contains(&self.tree.nodes[id].rel)
    }

    pub fn expand_all(&mut self, expand: bool) {
        self.collapsed.clear();
        if !expand {
            self.collapsed
                .extend(self.tree.dir_paths().map(str::to_string));
        }
        self.rows_dirty = true;
    }

    /// Toggle content search and force the next frame to search again.
    pub fn set_search_content(&mut self, on: bool) {
        self.s.search_content = on;
        self.search_applied = String::from("\u{0}");
    }

    pub fn apply_search(&mut self) {
        self.search_applied = self.search.clone();
        let needle = self.search.trim();
        let term = needle.to_lowercase();
        let n = self.tree.nodes.len();
        let mut hits = vec![term.is_empty(); n];
        let mut file_hits: Vec<bool> = self
            .files
            .iter()
            .map(|f| f.rel.to_lowercase().contains(&term))
            .collect();
        if self.s.search_content && !term.is_empty() {
            // Contents are searched in parallel; files already matched by path are skipped.
            let by_content: Vec<bool> = self
                .files
                .par_iter()
                .zip(file_hits.par_iter())
                .map(|(f, &hit)| !hit && search::contains_ignore_ascii_case(&f.content, needle))
                .collect();
            for (h, c) in file_hits.iter_mut().zip(by_content) {
                *h |= c;
            }
        }
        if !term.is_empty() {
            for id in (0..n).rev() {
                let node = &self.tree.nodes[id];
                let own = match node.kind {
                    NodeKind::File(fi) => file_hits.get(fi).copied().unwrap_or(false),
                    NodeKind::Dir { .. } => node.name.to_lowercase().contains(&term),
                };
                if own {
                    hits[id] = true;
                }
                if hits[id]
                    && let Some(p) = node.parent
                {
                    hits[p] = true;
                }
            }
        }
        self.search_hits = hits;
        self.search_file_hits = file_hits;
        self.rows_dirty = true;
    }

    fn rebuild_rows(&mut self) {
        self.rows_dirty = false;
        self.rows.clear();
        if self.tree.nodes.is_empty() {
            return;
        }
        let searching = !self.search.trim().is_empty();
        let mut stack: Vec<NodeId> = self.tree.root().children().iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            if searching && !self.search_hits.get(id).copied().unwrap_or(true) {
                continue;
            }
            self.rows.push(id);
            let node = &self.tree.nodes[id];
            // While searching, matching folders are always open.
            if node.is_dir() && (searching || self.is_expanded(id)) {
                stack.extend(node.children().iter().rev().copied());
            }
        }
    }

    // ---------------------------------------------------------------- output

    fn copy_options(&self) -> CopyOptions<'_> {
        CopyOptions {
            root_display: self.s.folder.as_deref().unwrap_or(""),
            include_tree: self.s.include_tree,
            include_binary_paths: self.s.include_binary_paths,
            sort: self.s.sort,
            style: self.s.output_style,
            compress: self.s.compress,
        }
    }

    pub fn build_output(&self) -> String {
        let selected = self.selected_files();
        format::build(&selected, &self.copy_options(), &self.s.instructions)
    }

    /// Count the payload's tokens off the UI thread. In compact mode the uncompressed payload
    /// is counted too, to report what compaction saved.
    fn spawn_total_count(&self) {
        let files: Vec<FileEntry> = self.selected_files().into_iter().cloned().collect();
        let root = self.s.folder.clone().unwrap_or_default();
        let instructions = self.s.instructions.clone();
        let (include_tree, include_binary_paths, sort, style, compress) = (
            self.s.include_tree,
            self.s.include_binary_paths,
            self.s.sort,
            self.s.output_style,
            self.s.compress,
        );
        let generation = self.total.generation;
        let tx = self.total_tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let refs: Vec<&FileEntry> = files.iter().collect();
            let count = |compress: bool| {
                let opts = CopyOptions {
                    root_display: &root,
                    include_tree,
                    include_binary_paths,
                    sort,
                    style,
                    compress,
                };
                tokens::count(&format::build(&refs, &opts, &instructions))
            };
            let total = count(compress);
            let saved = compress.then(|| count(false).saturating_sub(total));
            let _ = tx.send((generation, total, saved));
            ctx.request_repaint();
        });
    }

    /// Best available total: exact when computed, else the file-token sum.
    pub fn total_tokens(&self) -> (usize, bool) {
        match self.total.value {
            Some(v) => (v, true),
            None => (
                self.selected_file_tokens() + tokens::count(&self.s.instructions),
                false,
            ),
        }
    }

    /// Selected files that look like secrets.
    pub fn selected_sensitive(&self) -> Vec<usize> {
        (0..self.files.len())
            .filter(|&i| self.selected[i] && self.files[i].sensitive)
            .collect()
    }

    /// Copy the payload, asking first when likely secrets are selected.
    pub fn copy_all(&mut self) {
        if self.selected_count() == 0 {
            return;
        }
        if !self.selected_sensitive().is_empty() {
            self.pending_action = PendingAction::Copy;
            self.dialog = Some(Dialog::ConfirmSensitiveCopy);
            return;
        }
        self.copy_all_confirmed();
    }

    /// Copy the payload without the sensitive-file check (after the user confirmed).
    pub fn copy_all_confirmed(&mut self) {
        let n = self.selected_count();
        if n == 0 {
            self.notify("Nothing to copy: no file is selected", true);
            return;
        }
        let text = self.build_output();
        let tokens = self.total_tokens().0;
        self.ctx.copy_text(text.clone());
        self.s.push_history(HistoryEntry {
            content: text,
            timestamp: settings::now_secs(),
            label: format!("{n} files"),
            folder: self.s.folder.clone(),
            tokens,
            content_dropped: false,
        });
        self.copied_at = Some(Instant::now());
        self.notify("Copied to clipboard!", false);
    }

    pub fn copy_text(&mut self, text: String, what: &str) {
        self.ctx.copy_text(text);
        self.notify(&format!("{what} copied to clipboard"), false);
    }

    /// Export the payload to a file, asking first when likely secrets are selected.
    pub fn export_all(&mut self) {
        if self.selected_count() == 0 {
            return;
        }
        if !self.selected_sensitive().is_empty() {
            self.pending_action = PendingAction::Export;
            self.dialog = Some(Dialog::ConfirmSensitiveCopy);
            return;
        }
        self.export_all_confirmed();
    }

    /// Export the payload without the sensitive-file check (after the user confirmed).
    /// The native save dialog comes first: nothing is built when it is cancelled.
    pub fn export_all_confirmed(&mut self) {
        let n = self.selected_count();
        if n == 0 {
            self.notify("Nothing to export: no file is selected", true);
            return;
        }
        let style = self.s.output_style;
        let suggested = format::default_file_name(style, self.s.folder.as_deref().unwrap_or(""));
        let target = rfd::FileDialog::new()
            .set_title("Export the prompt to a file")
            .set_file_name(&suggested)
            .save_file();
        let Some(path) = target else {
            return;
        };
        let text = self.build_output();
        let tokens = self.total_tokens().0;
        match std::fs::write(&path, text.as_bytes()) {
            Ok(()) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.to_string_lossy().into_owned());
                self.s.push_history(HistoryEntry {
                    content: text,
                    timestamp: settings::now_secs(),
                    label: format!("{n} files \u{b7} export"),
                    folder: self.s.folder.clone(),
                    tokens,
                    content_dropped: false,
                });
                self.notify(&format!("Exported to {name}"), false);
            }
            Err(e) => self.notify(&format!("Export failed: {e}"), true),
        }
    }

    pub fn notify(&mut self, text: &str, error: bool) {
        self.toast = Some(Toast {
            text: text.to_string(),
            error,
            at: Instant::now(),
        });
        self.ctx.request_repaint();
    }

    // ---------------------------------------------------------------- tasks

    pub fn all_tasks(&self) -> Vec<TaskType> {
        let mut v = tasks::defaults();
        v.extend(self.s.custom_tasks.iter().cloned());
        v
    }

    pub fn select_task(&mut self, task: &TaskType) {
        self.s.task_type = task.id.clone();
        self.s.instructions = task.prompt.clone();
        self.mark_output_changed();
    }

    // ---------------------------------------------------------------- ignore settings

    pub fn apply_ignore_settings(
        &mut self,
        mode: repocrate::core::ignore_rules::IgnoreMode,
        custom: Vec<String>,
    ) {
        let changed = mode != self.s.ignore_mode || custom != self.s.custom_ignores;
        self.s.ignore_mode = mode;
        self.s.custom_ignores = custom;
        if changed {
            self.notify("Applying ignore mode…", false);
            self.refresh();
        }
    }

    // ---------------------------------------------------------------- theme

    pub fn set_theme(&mut self, choice: ThemeChoice) {
        self.s.theme = choice;
        apply_theme_choice(&self.ctx, choice);
    }
}

/// Preferred default: the largest-context Anthropic model, else the largest context overall.
fn default_model(list: &[ModelInfo]) -> Option<String> {
    list.iter()
        .filter(|m| m.id.starts_with("anthropic/"))
        .max_by_key(|m| m.context_length)
        .or_else(|| list.iter().max_by_key(|m| m.context_length))
        .map(|m| m.id.clone())
}

pub fn empty_task() -> TaskType {
    TaskType {
        id: String::new(),
        label: String::new(),
        description: String::new(),
        prompt: String::new(),
    }
}

fn apply_theme_choice(ctx: &egui::Context, choice: ThemeChoice) {
    ctx.set_theme(match choice {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
    });
}

impl eframe::App for RepoCrateApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.palette = Palette::for_theme(ui.ctx().theme());
        self.pump();
        self.handle_shortcuts(ui.ctx());
        self.handle_dropped_files(ui.ctx());
        self.draw(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.save_selection();
        eframe::set_value(storage, settings::STORAGE_KEY, &self.s);
    }

    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(15)
    }
}

impl RepoCrateApp {
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let open = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
        let copy = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::C);
        let export = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
        let find = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
        let refresh = KeyboardShortcut::new(Modifiers::NONE, Key::F5);
        // A modal dialog owns the keyboard: the shortcuts would act on the window behind it.
        if self.dialog.is_some() {
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&open)) {
            self.pick_folder();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&copy)) {
            self.copy_all();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&export)) {
            self.export_all();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&find)) {
            self.focus_search = true;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&refresh)) {
            self.refresh();
        }
        if self.scan.is_some() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.cancel_scan();
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if let Some(path) = dropped.into_iter().next() {
            let folder = if path.is_dir() {
                Some(path)
            } else {
                path.parent().map(PathBuf::from)
            };
            if let Some(folder) = folder {
                self.s.current_workspace = None;
                self.open_folder(folder);
            }
        }
    }
}
