//! LLM model catalogue (context windows) from the public OpenRouter model list.
//!
//! The list is cached on disk for one hour. Offline, a few generic context sizes are offered
//! so the context gauge keeps working.

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const MODELS_URL: &str = "https://openrouter.ai/api/v1/models";
const CACHE_TTL: Duration = Duration::from_secs(60 * 60);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub context_length: usize,
}

#[derive(Serialize, Deserialize)]
struct Cache {
    fetched_at: u64,
    models: Vec<ModelInfo>,
}

/// Generic entries used when the catalogue cannot be fetched.
pub fn fallback() -> Vec<ModelInfo> {
    [
        ("generic/32k", "Generic 32K context", 32_000),
        ("generic/128k", "Generic 128K context", 128_000),
        ("generic/200k", "Generic 200K context", 200_000),
        ("generic/1m", "Generic 1M context", 1_000_000),
    ]
    .into_iter()
    .map(|(id, name, ctx)| ModelInfo {
        id: id.into(),
        name: name.into(),
        context_length: ctx,
    })
    .collect()
}

fn cache_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "RepoCrate").map(|d| d.cache_dir().join("models.json"))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Cached list when it is fresh enough (or any age when `allow_stale`).
pub fn load_cached(allow_stale: bool) -> Option<Vec<ModelInfo>> {
    let text = std::fs::read_to_string(cache_path()?).ok()?;
    let cache: Cache = serde_json::from_str(&text).ok()?;
    let fresh = now_secs().saturating_sub(cache.fetched_at) < CACHE_TTL.as_secs();
    (fresh || allow_stale)
        .then_some(cache.models)
        .filter(|m| !m.is_empty())
}

/// Download the catalogue (blocking; call from a worker thread) and refresh the cache.
pub fn fetch() -> anyhow::Result<Vec<ModelInfo>> {
    #[derive(Deserialize)]
    struct Resp {
        data: Vec<Raw>,
    }
    #[derive(Deserialize)]
    struct Raw {
        id: String,
        name: Option<String>,
        context_length: Option<f64>,
    }
    // HTTPS only, bounded time and redirects; ureq also caps the body at 10 MB.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(20)))
        .max_redirects(3)
        .build()
        .into();
    let body = agent
        .get(MODELS_URL)
        .header("User-Agent", "RepoCrate")
        .call()?
        .body_mut()
        .read_to_string()?;
    let resp: Resp = serde_json::from_str(&body)?;
    let mut models: Vec<ModelInfo> = resp
        .data
        .into_iter()
        .map(|r| ModelInfo {
            name: r
                .name
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| r.id.clone()),
            id: r.id,
            context_length: r.context_length.unwrap_or(0.0).max(0.0) as usize,
        })
        .collect();
    models.sort_by_key(|m| m.name.to_lowercase());
    anyhow::ensure!(!models.is_empty(), "No models available");
    if let Some(path) = cache_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let cache = Cache {
            fetched_at: now_secs(),
            models: models.clone(),
        };
        let _ = std::fs::write(path, serde_json::to_string(&cache)?);
    }
    Ok(models)
}

/// `"200k tokens"`, `"1M tokens"`, `"1.5M tokens"`, `"N/A"`.
pub fn format_context(n: usize) -> String {
    let k = (n + 500) / 1_000;
    if n == 0 {
        "N/A".into()
    } else if k >= 1_000 {
        // Also covers 999_500..1_000_000, which would otherwise read "1000k".
        let m = format!("{:.1}", n as f64 / 1_000_000.0);
        format!("{}M tokens", m.trim_end_matches(".0"))
    } else if n >= 1_000 {
        format!("{k}k tokens")
    } else {
        format!("{n} tokens")
    }
}

/// Context usage level, as in PasteMax's model dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Usage {
    Normal,
    Medium,
    High,
    Critical,
}

pub fn usage(tokens: usize, context: usize) -> (f32, Usage) {
    if context == 0 {
        return (0.0, Usage::Normal);
    }
    let pct = tokens as f32 / context as f32 * 100.0;
    let level = match pct {
        p if p >= 100.0 => Usage::Critical,
        p if p >= 90.0 => Usage::High,
        p if p >= 75.0 => Usage::Medium,
        _ => Usage::Normal,
    };
    (pct, level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_format() {
        assert_eq!(format_context(0), "N/A");
        assert_eq!(format_context(1_000_000), "1M tokens");
        assert_eq!(format_context(1_048_576), "1M tokens");
        assert_eq!(format_context(1_500_000), "1.5M tokens");
        assert_eq!(format_context(200_000), "200k tokens");
        assert_eq!(format_context(512), "512 tokens");
        assert_eq!(format_context(999_600), "1M tokens");
        assert_eq!(format_context(131_072), "131k tokens");
    }

    /// Network test, run on demand: `cargo test -- --ignored fetch_live`.
    #[test]
    #[ignore]
    fn fetch_live() {
        let models = fetch().expect("model list");
        assert!(models.len() > 10);
    }

    #[test]
    fn usage_levels() {
        assert_eq!(usage(50, 100).1, Usage::Normal);
        assert_eq!(usage(80, 100).1, Usage::Medium);
        assert_eq!(usage(95, 100).1, Usage::High);
        assert_eq!(usage(150, 100).1, Usage::Critical);
    }
}
