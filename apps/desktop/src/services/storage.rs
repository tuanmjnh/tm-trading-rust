#![allow(clippy::collapsible_if)]

use directories::{ProjectDirs, UserDirs};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use tempfile::tempdir;

/// Writes `bytes` to `path` atomically via a sibling temporary file and rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let tmp_name = format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        std::process::id()
    );
    let tmp_path = parent.join(tmp_name);
    let mut file = File::create(&tmp_path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp_path, path)
}

/// App subfolder inside the user's Downloads directory.
pub const DOWNLOADS_SUBFOLDER: &str = "TM Trading Desktop";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub root: PathBuf,
    pub config: PathBuf,
    pub data: PathBuf,
    pub database: PathBuf,
    pub cache: PathBuf,
    pub temp: PathBuf,
    pub logs: PathBuf,
    pub downloads: PathBuf,
    pub webview_data: PathBuf,
}

/// Creates a temporary scratch directory with the given prefix.
pub fn scratch_dir(prefix: &str) -> PathBuf {
    let dir = tempdir().expect("Failed to create temp dir");
    let path = dir.path().join(prefix);
    fs::create_dir_all(&path).expect("Failed to create scratch dir");
    path
}

impl AppPaths {
    pub fn resolve() -> Result<Self, String> {
        let dirs = ProjectDirs::from("com", "TM", "TM Trading Desktop")
            .ok_or_else(|| "OS application-data directory is unavailable".to_string())?;
        let local_data = dirs.data_local_dir();
        let root = if local_data.file_name().and_then(|name| name.to_str()) == Some("data") {
            local_data
                .parent()
                .map(PathBuf::from)
                .unwrap_or_else(|| local_data.to_path_buf())
        } else {
            local_data.to_path_buf()
        };
        let user = UserDirs::new();
        let downloads = user
            .and_then(|u| u.download_dir().map(|p| p.join("TM Trading Desktop")))
            .unwrap_or_else(|| root.join("downloads"));
        Ok(Self {
            config: dirs.config_dir().to_path_buf(),
            data: root.join("data"),
            database: root.join("database"),
            cache: dirs.cache_dir().to_path_buf(),
            temp: root.join("temp"),
            logs: root.join("logs"),
            downloads,
            webview_data: root.join("webview-profile"),
            root,
        })
    }

    pub fn new() -> Self {
        Self::resolve().expect("paths resolve")
    }

    pub fn ensure(&self) -> Result<(), String> {
        for path in [
            &self.root,
            &self.config,
            &self.data,
            &self.database,
            &self.cache,
            &self.temp,
            &self.logs,
            &self.downloads,
            &self.webview_data,
        ] {
            std::fs::create_dir_all(path).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn cleanup_roots(&self) -> Vec<PathBuf> {
        vec![self.cache.clone(), self.temp.clone()]
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    pub fn downloads_state_file(&self) -> PathBuf {
        self.database.join("downloads.json")
    }
    pub fn path(&self, category: StorageCategory) -> PathBuf {
        match category {
            StorageCategory::Config => self.config.clone(),
            StorageCategory::Data => self.data.clone(),
            StorageCategory::Database => self.database.clone(),
            StorageCategory::Cache => self.cache.clone(),
            StorageCategory::Temp => self.temp.clone(),
            StorageCategory::Logs => self.logs.clone(),
            StorageCategory::Downloads => self.downloads.clone(),
            StorageCategory::WebView => self.webview_data.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageCategory {
    Config,
    Data,
    Database,
    Cache,
    Temp,
    Logs,
    Downloads,
    WebView,
}

impl StorageCategory {
    pub fn label(self) -> &'static str {
        match self {
            StorageCategory::Config => "Config",
            StorageCategory::Data => "Data",
            StorageCategory::Cache => "Cache",
            StorageCategory::Temp => "Temp",
            StorageCategory::Logs => "Logs",
            StorageCategory::Downloads => "Downloads",
            StorageCategory::Database => "Database",
            StorageCategory::WebView => "WebView",
        }
    }
    pub fn is_cleanup_eligible(self) -> bool {
        matches!(self, StorageCategory::Cache | StorageCategory::Temp)
    }
}

#[derive(Debug, Clone)]
pub struct StorageUsage {
    pub category: StorageCategory,
    pub label: &'static str,
    pub path: std::path::PathBuf,
    pub bytes: u64,
    pub files: u64,
    pub exists: bool,
}

#[derive(Debug, Clone)]
pub struct CleanupEntry {
    pub name: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default)]
pub struct CleanupReport {
    pub entries: Vec<CleanupEntry>,
    pub total_bytes: u64,
    pub total_files: u64,
    pub removed: usize,
    pub errors: Vec<String>,
}

impl AppPaths {
    pub fn ensure_config(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.config).map_err(|e| e.to_string())
    }
    pub fn ensure_data(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.data).map_err(|e| e.to_string())
    }
    pub fn ensure_cache(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.cache).map_err(|e| e.to_string())
    }
    pub fn ensure_logs(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.logs).map_err(|e| e.to_string())
    }
    pub fn ensure_temp(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.temp).map_err(|e| e.to_string())
    }
    pub fn ensure_database(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.database).map_err(|e| e.to_string())
    }
    pub fn ensure_downloads(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.downloads).map_err(|e| e.to_string())
    }
    pub fn ensure_webview_data(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.webview_data).map_err(|e| e.to_string())
    }

    pub fn storage_usage(paths: &Self) -> Vec<StorageUsage> {
        let dirs = [
            (StorageCategory::Config, "config", &paths.config),
            (StorageCategory::Data, "data", &paths.data),
            (StorageCategory::Database, "database", &paths.database),
            (StorageCategory::Cache, "cache", &paths.cache),
            (StorageCategory::Temp, "temp", &paths.temp),
            (StorageCategory::Logs, "logs", &paths.logs),
            (StorageCategory::Downloads, "downloads", &paths.downloads),
            (
                StorageCategory::WebView,
                "webview-profile",
                &paths.webview_data,
            ),
        ];
        dirs.iter()
            .map(|(cat, label, p)| {
                let bytes = dir_size(p);
                StorageUsage {
                    category: *cat,
                    label,
                    path: p.to_path_buf(),
                    bytes,
                    files: 0,
                    exists: p.exists(),
                }
            })
            .collect()
    }

    pub fn cleanup_preview(&self) -> CleanupReport {
        let mut report = CleanupReport::default();
        for (name, dir) in [
            ("cache", &self.cache),
            ("temp", &self.temp),
            ("logs", &self.logs),
        ] {
            if let Ok(size) = dir_size_result(dir) {
                if size > 0 {
                    report.entries.push(CleanupEntry {
                        name: name.to_string(),
                        bytes: size,
                    });
                    report.total_bytes += size;
                }
            }
        }
        report
    }

    pub fn cleanup_execute(&self) -> CleanupReport {
        let preview = self.cleanup_preview();
        let mut report = preview.clone();
        let mut removed = 0usize;
        for (name, dir) in [
            ("cache", &self.cache),
            ("temp", &self.temp),
            ("logs", &self.logs),
        ] {
            if dir.exists() {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            let _ = std::fs::remove_dir_all(&path);
                        } else {
                            let _ = std::fs::remove_file(&path);
                        }
                        removed += 1;
                    }
                }
            }
            let _ = name;
        }
        report.removed = removed;
        report
    }
}

fn dir_size(path: &std::path::Path) -> u64 {
    dir_size_result(path).unwrap_or(0)
}

fn dir_size_result(path: &std::path::Path) -> Result<u64, std::io::Error> {
    let mut total = 0u64;
    if path.is_dir() {
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let meta = std::fs::symlink_metadata(entry.path())?;
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                total += dir_size_result(&entry.path()).unwrap_or(0);
            } else if meta.is_file() {
                total += meta.len();
            }
        }
    }
    Ok(total)
}

impl Default for AppPaths {
    fn default() -> Self {
        Self::new()
    }
}
