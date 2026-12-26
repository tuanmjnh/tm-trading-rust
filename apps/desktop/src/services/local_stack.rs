use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Returns true when `api_url` targets the local loopback interface.
///
/// Local start/stop scripts are only allowed to manage a loopback stack so a
/// desktop pointed at a remote API never touches local processes.
pub fn is_loopback_api_url(api_url: &str) -> bool {
    let trimmed = api_url.trim();
    let without_scheme = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .unwrap_or(trimmed);
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    let host = if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next().unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    matches!(
        host.to_ascii_lowercase().as_str(),
        "127.0.0.1" | "localhost" | "::1"
    )
}

fn find_scripts_dir() -> Option<PathBuf> {
    let marker = if cfg!(windows) {
        "start-all-services.ps1"
    } else {
        "start-all-services.sh"
    };

    let check = |base: &Path| -> Option<PathBuf> {
        let candidate = base.join("scripts");
        candidate.join(marker).is_file().then_some(candidate)
    };

    if let Ok(cwd) = std::env::current_dir()
        && let Some(dir) = check(&cwd)
    {
        return Some(dir);
    }

    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().take(5) {
            if let Some(dir) = check(ancestor) {
                return Some(dir);
            }
        }
    }

    None
}

fn spawn_script(script_name: &str, args: &[&str]) -> Result<(), String> {
    let scripts_dir = find_scripts_dir().ok_or_else(|| {
        format!("Could not locate scripts/{script_name} next to workspace or app")
    })?;
    let script_path = scripts_dir.join(script_name);
    if !script_path.is_file() {
        return Err(format!("Script not found: {}", script_path.display()));
    }

    let mut command = if cfg!(windows) {
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ])
        .arg(&script_path)
        .args(args);
        cmd
    } else {
        let mut cmd = Command::new("sh");
        cmd.arg(&script_path).args(args);
        cmd
    };

    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Failed to spawn {script_name}: {err}"))
}

/// Launches the local Management API, Host Agent, and enabled workers without
/// opening a second Desktop window.
pub fn start_local_stack() -> Result<(), String> {
    if cfg!(windows) {
        spawn_script("start-all-services.ps1", &["-NoDesktop"])
    } else {
        spawn_script("start-all-services.sh", &["--no-desktop"])
    }
}

/// Stops the local Host Agent, workers, and Management API using the canonical
/// lifecycle script.
pub fn stop_local_stack() -> Result<(), String> {
    if cfg!(windows) {
        spawn_script("stop-all-services.ps1", &[])
    } else {
        spawn_script("stop-all-services.sh", &[])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_loopback_urls() {
        assert!(is_loopback_api_url("http://127.0.0.1:8787"));
        assert!(is_loopback_api_url("http://localhost:8787/api/v1"));
        assert!(is_loopback_api_url("https://[::1]:8787"));
        assert!(!is_loopback_api_url("https://api.example.com"));
        assert!(!is_loopback_api_url("http://192.168.1.10:8787"));
    }
}
