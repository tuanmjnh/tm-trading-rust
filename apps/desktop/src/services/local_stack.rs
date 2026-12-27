use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::services::settings::PowerShellMode;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

/// Finds the workspace or packaged installation root containing `scripts/`.
pub fn find_app_root() -> Option<PathBuf> {
    let marker = if cfg!(windows) {
        "start-all-services.ps1"
    } else {
        "start-all-services.sh"
    };

    let check = |base: &Path| -> Option<PathBuf> {
        base.join("scripts")
            .join(marker)
            .is_file()
            .then(|| base.to_path_buf())
    };

    if let Ok(cwd) = std::env::current_dir()
        && let Some(root) = check(&cwd)
    {
        return Some(root);
    }

    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().take(5) {
            if let Some(root) = check(ancestor) {
                return Some(root);
            }
        }
    }

    None
}

fn find_scripts_dir() -> Option<PathBuf> {
    find_app_root().map(|root| root.join("scripts"))
}

/// Opens a directory in the OS file manager, creating it if missing.
pub fn open_folder(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path)
        .map_err(|err| format!("Failed to create folder {}: {err}", path.display()))?;
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let cleaned = path
            .display()
            .to_string()
            .trim_start_matches(r"\\?\")
            .replace('/', "\\");
        Command::new("explorer.exe")
            .raw_arg(format!("\"{cleaned}\""))
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("Failed to open Explorer: {err}"))
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("Failed to open Finder: {err}"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("Failed to open file manager: {err}"))
    }
}

/// Opens a visible terminal window tailing `log_path` live in UTF-8 using the
/// user's selected PowerShell mode.
pub fn open_log_tail_window(
    log_path: &Path,
    title: &str,
    powershell_mode: PowerShellMode,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let bin = resolve_powershell(powershell_mode)?;
        let bin_str = bin.display().to_string();
        let escaped = log_path.display().to_string().replace('\'', "''");
        let ps_cmd = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; chcp 65001 > $null; if (Test-Path '{escaped}') {{ Get-Content -Path '{escaped}' -Encoding UTF8 -Tail 150 -Wait }} else {{ Write-Host 'No log file yet: {escaped}' }}"
        );
        Command::new("cmd")
            .args([
                "/C", "start", title, &bin_str, "-NoExit", "-Command", &ps_cmd,
            ])
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("Failed to open log viewer: {err}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, powershell_mode);
        let cmd = format!("tail -n 150 -f '{}'", log_path.display());
        Command::new("x-terminal-emulator")
            .args(["-e", "sh", "-c", &cmd])
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("Failed to open log viewer: {err}"))
    }
}

#[cfg(target_os = "windows")]
fn find_via_where(exe: &str) -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    let out = Command::new("where")
        .arg(exe)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| PathBuf::from(line.trim()))
        .find(|path| path.is_file())
}

#[cfg(target_os = "windows")]
fn detect_pwsh() -> Option<PathBuf> {
    for candidate in [
        r"C:\Program Files\PowerShell\7\pwsh.exe",
        r"C:\Program Files\PowerShell\7-preview\pwsh.exe",
    ] {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    find_via_where("pwsh.exe")
}

#[cfg(target_os = "windows")]
fn detect_windows_powershell() -> Option<PathBuf> {
    for candidate in [
        r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
        r"C:\Windows\SysWOW64\WindowsPowerShell\v1.0\powershell.exe",
    ] {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    find_via_where("powershell.exe")
}

/// Resolves the PowerShell executable according to the user's preference.
///
/// Mirrors `tm-system-manager`'s `Auto` behavior by preferring PowerShell 7
/// (`pwsh.exe`) for UTF-8 handling and falling back to Windows PowerShell 5.1.
#[cfg(target_os = "windows")]
pub fn resolve_powershell(mode: PowerShellMode) -> Result<PathBuf, String> {
    match mode {
        PowerShellMode::Auto => detect_pwsh()
            .or_else(detect_windows_powershell)
            .ok_or_else(|| "Neither pwsh.exe nor powershell.exe was found".to_owned()),
        PowerShellMode::Pwsh => detect_pwsh().ok_or_else(|| {
            "PowerShell 7 (pwsh.exe) is not installed; switch to Auto or Windows PowerShell 5.1."
                .to_owned()
        }),
        PowerShellMode::WindowsPowerShell => detect_windows_powershell()
            .ok_or_else(|| "Windows PowerShell 5.1 (powershell.exe) was not found".to_owned()),
    }
}

fn spawn_script(
    script_name: &str,
    args: &[&str],
    hide_console: bool,
    powershell_mode: PowerShellMode,
) -> Result<(), String> {
    let scripts_dir = find_scripts_dir().ok_or_else(|| {
        format!("Could not locate scripts/{script_name} next to workspace or app")
    })?;
    let script_path = scripts_dir.join(script_name);
    if !script_path.is_file() {
        return Err(format!("Script not found: {}", script_path.display()));
    }

    #[cfg(target_os = "windows")]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let shell = resolve_powershell(powershell_mode)?;
        let window_style = if hide_console { "Hidden" } else { "Normal" };
        let mut cmd = Command::new(shell);
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            window_style,
            "-File",
        ])
        .arg(&script_path)
        .args(args);
        if hide_console {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd
    };

    #[cfg(not(target_os = "windows"))]
    let mut command = {
        let _ = (hide_console, powershell_mode);
        let mut cmd = Command::new("sh");
        cmd.arg(&script_path).args(args);
        cmd
    };

    if hide_console {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }

    command
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Failed to spawn {script_name}: {err}"))
}

/// Launches the local Management API, Host Agent, and enabled workers without
/// opening a second Desktop window.
pub fn start_local_stack(
    hide_console: bool,
    powershell_mode: PowerShellMode,
) -> Result<(), String> {
    if cfg!(windows) {
        spawn_script(
            "start-all-services.ps1",
            &["-NoDesktop"],
            hide_console,
            powershell_mode,
        )
    } else {
        spawn_script(
            "start-all-services.sh",
            &["--no-desktop"],
            hide_console,
            powershell_mode,
        )
    }
}

/// Stops the local Host Agent, workers, and Management API using the canonical
/// lifecycle script.
pub fn stop_local_stack(hide_console: bool, powershell_mode: PowerShellMode) -> Result<(), String> {
    if cfg!(windows) {
        spawn_script("stop-all-services.ps1", &[], hide_console, powershell_mode)
    } else {
        spawn_script("stop-all-services.sh", &[], hide_console, powershell_mode)
    }
}

/// Restarts the local stack sequentially in the background (stop -> wait -> start
/// without opening a second Desktop window).
pub fn restart_local_stack(
    hide_console: bool,
    powershell_mode: PowerShellMode,
) -> Result<(), String> {
    let scripts_dir = find_scripts_dir()
        .ok_or_else(|| "Could not locate scripts directory next to workspace or app".to_owned())?;

    #[cfg(target_os = "windows")]
    let mut command = {
        use std::os::windows::process::CommandExt;
        let stop_script = scripts_dir.join("stop-all-services.ps1");
        let start_script = scripts_dir.join("start-all-services.ps1");
        if !stop_script.is_file() || !start_script.is_file() {
            return Err(format!(
                "Restart scripts not found in {}",
                scripts_dir.display()
            ));
        }
        let shell = resolve_powershell(powershell_mode)?;
        let window_style = if hide_console { "Hidden" } else { "Normal" };
        let stop_esc = stop_script.display().to_string().replace('\'', "''");
        let start_esc = start_script.display().to_string().replace('\'', "''");
        let ps_cmd =
            format!("& '{stop_esc}'; Start-Sleep -Milliseconds 500; & '{start_esc}' -NoDesktop");
        let mut cmd = Command::new(shell);
        cmd.args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            window_style,
            "-Command",
            &ps_cmd,
        ]);
        if hide_console {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd
    };

    #[cfg(not(target_os = "windows"))]
    let mut command = {
        let _ = (hide_console, powershell_mode);
        let stop_script = scripts_dir.join("stop-all-services.sh");
        let start_script = scripts_dir.join("start-all-services.sh");
        if !stop_script.is_file() || !start_script.is_file() {
            return Err(format!(
                "Restart scripts not found in {}",
                scripts_dir.display()
            ));
        }
        let sh_cmd = format!(
            "sh '{}' && sleep 0.5 && sh '{}' --no-desktop",
            stop_script.display(),
            start_script.display()
        );
        let mut cmd = Command::new("sh");
        cmd.args(["-c", &sh_cmd]);
        cmd
    };

    if hide_console {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
    }

    command
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Failed to restart local stack: {err}"))
}

/// Live resource snapshot for one running `tm-trading-*` process.
#[derive(Debug, Clone, PartialEq)]
pub struct LocalProcessInfo {
    /// Executable base name without `.exe` (e.g. `tm-trading-market-worker`).
    pub name: String,
    pub pid: u32,
    pub memory_mb: f64,
    pub cpu_secs: f64,
}

/// Static catalog of all known TM Trading worker definition IDs so the UI can
/// display the full fleet even before the Management API or Agent connects.
pub const KNOWN_WORKERS: [&str; 6] = [
    "sample-worker",
    "market-worker",
    "research-worker",
    "news-worker",
    "ai-worker",
    "notification-worker",
];

/// Parses the JSON output of `Get-Process ... | ConvertTo-Json -Compress`,
/// handling both a single object and an array of objects.
pub fn parse_process_json(raw: &str) -> Vec<LocalProcessInfo> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return Vec::new();
    };
    let items: Vec<&serde_json::Value> = match &value {
        serde_json::Value::Array(arr) => arr.iter().collect(),
        serde_json::Value::Object(_) => vec![&value],
        _ => return Vec::new(),
    };
    items
        .into_iter()
        .filter_map(|item| {
            let name = item.get("ProcessName")?.as_str()?.to_owned();
            let pid = item.get("Id")?.as_u64()? as u32;
            let memory_mb = item.get("MemMB").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let cpu_secs = item.get("CpuSecs").and_then(|v| v.as_f64()).unwrap_or(0.0);
            Some(LocalProcessInfo {
                name,
                pid,
                memory_mb,
                cpu_secs,
            })
        })
        .collect()
}

/// Scans running `tm-trading-*` processes on the local machine with PID, RAM,
/// and cumulative CPU time. Safe to call from a blocking background task.
pub fn scan_local_processes(powershell_mode: PowerShellMode) -> Vec<LocalProcessInfo> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let Ok(shell) = resolve_powershell(powershell_mode) else {
            return Vec::new();
        };
        let script = "Get-Process -Name 'tm-trading-*' -ErrorAction SilentlyContinue | Select-Object ProcessName, Id, @{N='MemMB';E={[math]::Round($_.WorkingSet64/1MB,1)}}, @{N='CpuSecs';E={[math]::Round([double]$_.CPU,1)}} | ConvertTo-Json -Compress";
        let Ok(output) = Command::new(shell)
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        parse_process_json(&String::from_utf8_lossy(&output.stdout))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = powershell_mode;
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_and_array_process_json() {
        let single = r#"{"ProcessName":"tm-trading-agent","Id":1234,"MemMB":12.5,"CpuSecs":3.2}"#;
        let parsed = parse_process_json(single);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].name, "tm-trading-agent");
        assert_eq!(parsed[0].pid, 1234);
        assert_eq!(parsed[0].memory_mb, 12.5);
        assert_eq!(parsed[0].cpu_secs, 3.2);

        let arr = r#"[{"ProcessName":"tm-trading-market-worker","Id":5678,"MemMB":24.0,"CpuSecs":10.1},{"ProcessName":"tm-trading-api","Id":90,"MemMB":40.2,"CpuSecs":5.0}]"#;
        let parsed_arr = parse_process_json(arr);
        assert_eq!(parsed_arr.len(), 2);
        assert_eq!(parsed_arr[0].pid, 5678);
        assert_eq!(parsed_arr[1].name, "tm-trading-api");

        assert!(parse_process_json("").is_empty());
    }

    #[test]
    fn detects_loopback_urls() {
        assert!(is_loopback_api_url("http://127.0.0.1:8787"));
        assert!(is_loopback_api_url("http://localhost:8787/api/v1"));
        assert!(is_loopback_api_url("https://[::1]:8787"));
        assert!(!is_loopback_api_url("https://api.example.com"));
        assert!(!is_loopback_api_url("http://192.168.1.10:8787"));
    }
}
