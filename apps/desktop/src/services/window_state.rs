use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::storage::AppPaths;

/// Saved window placement, persisted next to `settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowState {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: 1280,
            height: 820,
            maximized: false,
        }
    }
}

impl WindowState {
    pub fn file(paths: &AppPaths) -> PathBuf {
        paths.config.join("window-state.json")
    }

    pub fn load(paths: &AppPaths) -> Self {
        Self::load_from(&Self::file(paths))
    }

    pub fn load_from(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &AppPaths) -> io::Result<()> {
        self.save_to(&Self::file(paths))
    }

    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut bytes = serde_json::to_vec_pretty(self)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        bytes.push(b'\n');
        fs::write(path, bytes)
    }

    /// Snapshot the current window. While maximized, keep the last restore
    /// bounds so the window does not open at full screen size when restored.
    pub fn capture(window: &gpui::Window, previous: Self) -> Self {
        let mut next = previous;
        next.maximized = window.is_maximized();
        if !next.maximized {
            let bounds = window.bounds();
            next.x = Some(bounds.origin.x.as_f32().round() as i32);
            next.y = Some(bounds.origin.y.as_f32().round() as i32);
            next.width = (bounds.size.width.as_f32().round() as u32).max(980);
            next.height = (bounds.size.height.as_f32().round() as u32).max(640);
        }
        next
    }

    /// Capture and write the current window placement; errors are ignored
    /// because losing layout state must never block app shutdown.
    pub fn save_for_window(window: &gpui::Window, paths: &AppPaths) {
        let previous = Self::load(paths);
        let next = Self::capture(window, previous);
        let _ = next.save(paths);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::scratch::scratch_dir;

    #[test]
    fn missing_file_falls_back_to_default() {
        let dir = scratch_dir("window-state-missing");
        let state = WindowState::load_from(&dir.join("window-state.json"));
        assert_eq!(state, WindowState::default());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = scratch_dir("window-state-roundtrip");
        let path = dir.join("config").join("window-state.json");
        let state = WindowState {
            x: Some(120),
            y: Some(-40),
            width: 1440,
            height: 900,
            maximized: true,
        };
        state.save_to(&path).expect("save window state");
        assert_eq!(WindowState::load_from(&path), state);
        let _ = fs::remove_dir_all(dir);
    }
}
