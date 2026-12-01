//! Everything persisted between runs (stored through eframe's storage).

use std::collections::{BTreeMap, BTreeSet};

use repocrate::core::format::{OutputStyle, SortOrder};
use repocrate::core::ignore_rules::IgnoreMode;
use repocrate::core::tasks::TaskType;
use serde::{Deserialize, Serialize};

pub const STORAGE_KEY: &str = "repocrate-settings";
pub const MAX_HISTORY: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub folder: Option<String>,
    pub created_at: u64,
    pub last_used: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub content: String,
    pub timestamp: u64,
    pub label: String,
    pub folder: Option<String>,
    pub tokens: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub folder: Option<String>,
    /// Selected files per folder (relative paths).
    pub selections: BTreeMap<String, BTreeSet<String>>,
    /// Collapsed folders per root (folders are expanded by default, as in PasteMax).
    pub collapsed: BTreeMap<String, BTreeSet<String>>,
    pub sort: SortOrder,
    pub ignore_mode: IgnoreMode,
    pub custom_ignores: Vec<String>,
    pub include_tree: bool,
    pub include_binary_paths: bool,
    pub output_style: OutputStyle,
    pub auto_reload: bool,
    pub instructions: String,
    pub instructions_height: f32,
    pub task_type: String,
    pub custom_tasks: Vec<TaskType>,
    pub workspaces: Vec<Workspace>,
    pub current_workspace: Option<String>,
    pub history: Vec<HistoryEntry>,
    pub model: Option<String>,
    pub recent_folders: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            folder: None,
            selections: BTreeMap::new(),
            collapsed: BTreeMap::new(),
            sort: SortOrder::TokensDesc,
            ignore_mode: IgnoreMode::Automatic,
            custom_ignores: Vec::new(),
            include_tree: true,
            include_binary_paths: false,
            output_style: OutputStyle::Structured,
            auto_reload: true,
            instructions: String::new(),
            instructions_height: 110.0,
            task_type: "none".into(),
            custom_tasks: Vec::new(),
            workspaces: Vec::new(),
            current_workspace: None,
            history: Vec::new(),
            model: None,
            recent_folders: Vec::new(),
        }
    }
}

impl Settings {
    pub fn push_history(&mut self, entry: HistoryEntry) {
        self.history.insert(0, entry);
        self.history.truncate(MAX_HISTORY);
    }

    pub fn remember_folder(&mut self, folder: &str) {
        self.recent_folders.retain(|f| f != folder);
        self.recent_folders.insert(0, folder.to_string());
        self.recent_folders.truncate(8);
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// `2026-12-01 14:03` in local-agnostic UTC (no timezone database needed).
pub fn format_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (h, m) = (rem / 3600, (rem % 3600) / 60);
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(mo <= 2);
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_formatting() {
        assert_eq!(format_timestamp(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_timestamp(1_796_121_780), "2026-12-01 10:43 UTC");
    }

    #[test]
    fn history_is_capped() {
        let mut s = Settings::default();
        for i in 0..30 {
            s.push_history(HistoryEntry {
                content: i.to_string(),
                timestamp: i,
                label: String::new(),
                folder: None,
                tokens: 0,
            });
        }
        assert_eq!(s.history.len(), MAX_HISTORY);
        assert_eq!(s.history[0].content, "29");
    }
}
