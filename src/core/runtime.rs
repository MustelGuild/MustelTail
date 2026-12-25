use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::core::config::{claude_dir, read_mode_flag, write_mode_flag};
use crate::core::sha256::sha256_hex;

pub const STATE_FILE: &str = ".musteltail-active";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    ClaudeCode,
    Codex,
    Copilot,
}

fn is_vscode_copilot_root(plugin_root: &str) -> bool {
    let lower = plugin_root.to_ascii_lowercase();
    lower.contains(".vscode")
        && plugin_root
            .split(['/', '\\'])
            .any(|seg| seg == "agent-plugins")
}

pub fn detect_host_from_env(
    copilot_plugin_data: Option<&str>,
    claude_plugin_root: Option<&str>,
    plugin_data: Option<&str>,
) -> Host {
    let is_copilot = copilot_plugin_data.is_some_and(|v| !v.is_empty())
        || claude_plugin_root.is_some_and(is_vscode_copilot_root);
    if is_copilot {
        Host::Copilot
    } else if plugin_data.is_some_and(|v| !v.is_empty()) {
        Host::Codex
    } else {
        Host::ClaudeCode
    }
}

pub fn detect_host() -> Host {
    let copilot_data = env::var("COPILOT_PLUGIN_DATA").ok();
    let claude_root = env::var("CLAUDE_PLUGIN_ROOT").ok();
    let plugin_data = env::var("PLUGIN_DATA").ok();
    detect_host_from_env(
        copilot_data.as_deref(),
        claude_root.as_deref(),
        plugin_data.as_deref(),
    )
}

pub fn state_dir(host: Host) -> PathBuf {
    match host {
        Host::Codex => env::var_os("PLUGIN_DATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(claude_dir),
        Host::Copilot => env::var_os("COPILOT_PLUGIN_DATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(claude_dir),
        Host::ClaudeCode => claude_dir(),
    }
}

pub fn shared_state_path(dir: &Path) -> PathBuf {
    dir.join(STATE_FILE)
}

pub fn normalize_project_path(raw: &str) -> String {
    let path = Path::new(raw.trim());
    let mut normalized = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() && !path.is_absolute() {
                    normalized.push("..");
                }
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    let text = normalized.to_string_lossy().to_string();
    if text.is_empty() {
        ".".to_string()
    } else {
        text
    }
}

pub fn project_state_path(dir: &Path, project_dir: &str) -> Option<PathBuf> {
    let trimmed = project_dir.trim();
    if trimmed.is_empty() {
        return None;
    }
    let key = sha256_hex(normalize_project_path(trimmed).as_bytes());
    Some(dir.join("musteltail-modes").join(key))
}

pub fn current_state_paths(host: Host) -> (PathBuf, Option<PathBuf>) {
    let dir = state_dir(host);
    let shared = shared_state_path(&dir);
    let project = env::var("CLAUDE_PROJECT_DIR")
        .ok()
        .and_then(|p| project_state_path(&dir, &p));
    (shared, project)
}

pub fn set_mode(host: Host, mode: &str) -> Result<(), String> {
    let (shared, project) = current_state_paths(host);
    if let Some(proj) = project {
        write_mode_flag(&proj, mode)?;
    }
    write_mode_flag(&shared, mode)
}

pub fn clear_mode(host: Host) {
    let (shared, project) = current_state_paths(host);
    if let Some(proj) = project {
        let _ = fs::remove_file(proj);
    }
    let _ = fs::remove_file(shared);
}

pub fn read_mode(host: Host) -> Option<&'static str> {
    let (shared, project) = current_state_paths(host);
    read_mode_flag(project.as_deref().unwrap_or(&shared))
}

pub fn format_hook_output(host: Host, event: &str, context: &str) -> String {
    match host {
        Host::Copilot => {
            if event == "SessionStart" && !context.is_empty() {
                json!({ "additionalContext": context }).to_string()
            } else {
                "{}".to_string()
            }
        }
        Host::Codex => {
            if context.is_empty() {
                "{}".to_string()
            } else {
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": event,
                        "additionalContext": context,
                    }
                })
                .to_string()
            }
        }
        Host::ClaudeCode => {
            if event == "SubagentStart" {
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": event,
                        "additionalContext": context,
                    }
                })
                .to_string()
            } else {
                context.to_string()
            }
        }
    }
}

pub fn write_stdout(text: &str) {
    let mut out = io::stdout().lock();
    let _ = io::Write::write_all(&mut out, text.as_bytes());
    let _ = io::Write::flush(&mut out);
}

// Lê bytes brutos em thread dedicada com timeout curto para nunca travar o host
// (ex.: wrapper PowerShell no Windows mantendo stdin aberto sem EOF) e sem quebrar UTF-8 entre chunks.
pub fn read_stdin_with_timeout(timeout: Duration) -> String {
    read_from_with_timeout(io::stdin(), timeout)
}

pub fn read_from_with_timeout<R: Read + Send + 'static>(mut reader: R, timeout: Duration) -> String {
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let deadline = Instant::now() + timeout;
    let mut raw = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match rx.recv_timeout(remaining) {
            Ok(chunk) => raw.extend_from_slice(&chunk),
            Err(_) => break,
        }
    }

    let text = String::from_utf8_lossy(&raw).into_owned();
    text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_three_hook_hosts() {
        assert_eq!(detect_host_from_env(None, None, None), Host::ClaudeCode);
        assert_eq!(
            detect_host_from_env(None, None, Some("/tmp/codex-data")),
            Host::Codex
        );
        assert_eq!(
            detect_host_from_env(Some("/tmp/copilot"), None, Some("/tmp/codex")),
            Host::Copilot
        );
        assert_eq!(
            detect_host_from_env(
                None,
                Some("/home/u/.vscode/agent-plugins/musteltail"),
                None
            ),
            Host::Copilot
        );
    }

    #[test]
    fn formats_output_per_host() {
        assert_eq!(
            format_hook_output(Host::ClaudeCode, "SessionStart", "hi"),
            "hi"
        );
        assert_eq!(
            format_hook_output(Host::ClaudeCode, "SubagentStart", "hi"),
            r#"{"hookSpecificOutput":{"additionalContext":"hi","hookEventName":"SubagentStart"}}"#
        );
        assert_eq!(
            format_hook_output(Host::Codex, "UserPromptSubmit", "ok"),
            r#"{"hookSpecificOutput":{"additionalContext":"ok","hookEventName":"UserPromptSubmit"}}"#
        );
        assert_eq!(format_hook_output(Host::Codex, "UserPromptSubmit", ""), "{}");
        assert_eq!(
            format_hook_output(Host::Copilot, "SessionStart", "rules"),
            r#"{"additionalContext":"rules"}"#
        );
        assert_eq!(
            format_hook_output(Host::Copilot, "UserPromptSubmit", "ignored"),
            "{}"
        );
    }

    #[test]
    fn isolates_project_state_paths_without_aliasing() {
        let base = Path::new("/tmp/state");
        let a = project_state_path(base, "/work/a/b").unwrap();
        let b = project_state_path(base, "/work/a_b").unwrap();
        let c = project_state_path(base, "/work/a//b/").unwrap();
        assert_ne!(a, b);
        assert_eq!(a, c);
    }

    struct SplitUtf8Reader {
        chunks: Vec<Vec<u8>>,
        index: usize,
    }

    impl Read for SplitUtf8Reader {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.index >= self.chunks.len() {
                return Ok(0);
            }
            let chunk = &self.chunks[self.index];
            self.index += 1;
            buf[..chunk.len()].copy_from_slice(chunk);
            Ok(chunk.len())
        }
    }

    #[test]
    fn decodes_utf8_split_across_read_chunks_and_strips_bom() {
        let text = "\u{FEFF}{\"prompt\":\"olá 🚀\"}";
        let bytes = text.as_bytes();
        let mid = bytes.iter().position(|&b| b == 0xC3).unwrap() + 1;
        let reader = SplitUtf8Reader {
            chunks: vec![bytes[..mid].to_vec(), bytes[mid..].to_vec()],
            index: 0,
        };
        let decoded = read_from_with_timeout(reader, Duration::from_millis(500));
        assert_eq!(decoded, "{\"prompt\":\"olá 🚀\"}");
    }
}
