//! Backend of the standalone Theta Guardian Monitor.
//!
//! The web UI never builds a shell command. It hands over the SSH target as separate fields;
//! this module validates them, assembles the argument list itself and starts `ssh` directly
//! (no shell). The read-only check script is passed to the remote `bash -s` over stdin.

use serde::{Deserialize, Serialize};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

#[derive(Deserialize)]
pub struct Target {
    host: String,
    #[serde(default)]
    port: String,
    #[serde(default)]
    key: String,
    #[serde(default)]
    jump: String,
}

#[derive(Serialize)]
pub struct CheckOutput {
    stdout: String,
    stderr: String,
    code: Option<i32>,
}

/// user@host or an SSH alias; never starts with '-' so it cannot be read as an ssh option.
fn valid_host(s: &str, allow_port: bool) -> bool {
    !s.is_empty()
        && s.len() <= 255
        && !s.starts_with('-')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c) || (allow_port && c == ':'))
}

fn home_dir_string() -> String {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default()
}

fn expand_home(p: &str) -> String {
    match p.strip_prefix('~') {
        Some(rest) => format!("{}{}", home_dir_string(), rest),
        None => p.to_string(),
    }
}

/// A process without a flashing console window on Windows.
fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

fn ssh_args(t: &Target) -> Result<Vec<String>, String> {
    if !valid_host(&t.host, false) {
        return Err("Invalid SSH target. Use user@host or an SSH alias.".into());
    }
    if !t.jump.is_empty() && !valid_host(&t.jump, true) {
        return Err("Invalid jump host. Use user@host:port.".into());
    }
    let port: u16 = if t.port.trim().is_empty() {
        22
    } else {
        t.port.trim().parse().map_err(|_| "Invalid SSH port.".to_string())?
    };
    if t.key.contains(['\r', '\n', '"']) {
        return Err("Invalid key file path.".into());
    }

    let mut a: Vec<String> = vec!["-p".into(), port.to_string()];
    if !t.key.trim().is_empty() {
        a.extend(["-i".into(), expand_home(t.key.trim()), "-o".into(), "IdentitiesOnly=yes".into()]);
    }
    if !t.jump.is_empty() {
        a.extend(["-J".into(), t.jump.clone()]);
    }
    for o in ["BatchMode=yes", "ConnectTimeout=8", "StrictHostKeyChecking=accept-new"] {
        a.extend(["-o".into(), o.into()]);
    }
    a.extend(["--".into(), t.host.clone(), "bash".into(), "-s".into()]);
    Ok(a)
}

/// Runs the read-only check script on the node's server and returns its output.
#[tauri::command]
async fn run_check(target: Target, script: String, timeout_ms: Option<u64>) -> Result<CheckOutput, String> {
    let args = ssh_args(&target)?;
    let mut child = command("ssh")
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Cannot start ssh ({e}). Is OpenSSH installed and on the PATH?"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(script.as_bytes()).await.map_err(|e| e.to_string())?;
        // stdin is dropped here, which closes it so the remote bash sees end of input
    }

    let limit = Duration::from_millis(timeout_ms.unwrap_or(50_000).clamp(5_000, 120_000));
    let out = tokio::time::timeout(limit, child.wait_with_output())
        .await
        .map_err(|_| "ssh did not finish in time.".to_string())?
        .map_err(|e| e.to_string())?;

    Ok(CheckOutput {
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        code: out.status.code(),
    })
}

/// Process list of this computer, used to warn about a local Guardian Node with the same key.
#[tauri::command]
async fn local_processes() -> Result<String, String> {
    let out = if cfg!(windows) {
        command("tasklist").args(["/FO", "CSV", "/NH"]).output().await
    } else {
        command("ps").args(["-axo", "comm="]).output().await
    }
    .map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[tauri::command]
fn platform() -> String {
    match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        other => other,
    }
    .to_string()
}

#[tauri::command]
fn home_dir() -> String {
    home_dir_string()
}

/// ~/.theta-guardian-monitor/settings.json – shared with the Claude edition of the monitor.
fn settings_path() -> std::path::PathBuf {
    std::path::PathBuf::from(home_dir_string())
        .join(".theta-guardian-monitor")
        .join("settings.json")
}

fn read_settings_at(path: &std::path::Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn write_settings_at(path: &std::path::Path, content: &str) -> Result<(), String> {
    if content.len() > 1_000_000 {
        return Err("Settings are too large.".into());
    }
    serde_json::from_str::<serde_json::Value>(content).map_err(|e| format!("Settings are not valid JSON: {e}"))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    // write next to the file, then replace it, so a crash never leaves half a file behind
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, content).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// The saved node list, or null when nothing has been saved yet.
#[tauri::command]
fn load_settings() -> Result<Option<String>, String> {
    read_settings_at(&settings_path())
}

#[tauri::command]
fn save_settings(content: String) -> Result<(), String> {
    write_settings_at(&settings_path(), &content)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![run_check, local_processes, platform, home_dir, load_settings, save_settings])
        .run(tauri::generate_context!())
        .expect("error while running Theta Guardian Monitor");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(host: &str, port: &str, key: &str, jump: &str) -> Target {
        Target { host: host.into(), port: port.into(), key: key.into(), jump: jump.into() }
    }

    #[test]
    fn builds_args_without_shell() {
        let a = ssh_args(&t("ubuntu@203.0.113.10", "2222", "", "admin@bastion:22")).unwrap();
        assert_eq!(a[..2], ["-p", "2222"]);
        assert!(a.windows(2).any(|w| w == ["-J", "admin@bastion:22"]));
        assert_eq!(a[a.len() - 4..], ["--", "ubuntu@203.0.113.10", "bash", "-s"]);
    }

    /// Live test against a real server. Run with:
    /// GN_TEST_HOST=user@host [GN_TEST_KEY=~/.ssh/key] cargo test -- --ignored
    #[test]
    #[ignore]
    fn live_check_over_ssh() {
        let host = std::env::var("GN_TEST_HOST").expect("set GN_TEST_HOST");
        let key = std::env::var("GN_TEST_KEY").unwrap_or_default();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let out = rt
            .block_on(run_check(t(&host, "", &key, ""), "echo @@HELLO; uname -s; echo @@END\n".into(), Some(30_000)))
            .unwrap();
        assert!(out.stdout.contains("@@HELLO") && out.stdout.contains("@@END"), "stdout: {} stderr: {}", out.stdout, out.stderr);
    }

    #[test]
    fn settings_file_round_trip() {
        let dir = std::env::temp_dir().join(format!("tgm-test-{}", std::process::id()));
        let path = dir.join("sub").join("settings.json");
        assert_eq!(read_settings_at(&path).unwrap(), None);
        write_settings_at(&path, r#"{"version":1,"nodes":[]}"#).unwrap();
        write_settings_at(&path, r#"{"version":1,"nodes":[{"id":"a"}]}"#).unwrap();
        assert_eq!(read_settings_at(&path).unwrap().as_deref(), Some(r#"{"version":1,"nodes":[{"id":"a"}]}"#));
        assert!(write_settings_at(&path, "not json").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rejects_option_injection() {
        assert!(ssh_args(&t("-oProxyCommand=calc", "", "", "")).is_err());
        assert!(ssh_args(&t("host;rm", "", "", "")).is_err());
        assert!(ssh_args(&t("host", "abc", "", "")).is_err());
        assert!(ssh_args(&t("host", "", "", "-oX=1")).is_err());
        assert!(ssh_args(&t("host", "", "a\"b", "")).is_err());
    }
}
