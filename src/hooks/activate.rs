use std::env;
use std::fs;
use std::path::Path;
use std::time::Duration;

use regex::Regex;
use serde_json::Value;

use crate::core::config::{claude_dir, default_mode, is_shell_safe, write_mode_flag};
use crate::core::instructions::get_instructions;
use crate::core::runtime::{
    Host, clear_mode, detect_host, format_hook_output, read_mode, read_stdin_with_timeout,
    set_mode, write_stdout,
};
use crate::hooks::map;

pub fn print_help() {
    println!(
        "\
Uso: musteltail activate [--print-mode <modo>]

Hook SessionStart: grava a flag de modo ativo, emite as instruções filtradas
de SKILL.md, anexa o mapa do repositório (exceto em review ou MUSTELTAIL_MAP=0)
e sugere configurar 'musteltail statusline' no Claude Code quando ausente.

Opções:
  --print-mode <modo>   Imprime apenas as instruções filtradas (uso por adaptadores)"
    );
}

fn statusline_nudge(claude_cfg_dir: &Path) -> Option<String> {
    let settings_path = claude_cfg_dir.join("settings.json");
    let mut status_command: Option<String> = None;

    if let Ok(raw) = fs::read_to_string(&settings_path) {
        let clean = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(clean)
            && let Some(sl) = map.get("statusLine").and_then(Value::as_object)
        {
            status_command = Some(
                sl.get("command")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
            );
        }
    }

    let script_re = Regex::new(
        r#""([^"]*(?:musteltail|ponytail)-statusline\.(?:sh|ps1))"|(\S*(?:musteltail|ponytail)-statusline\.(?:sh|ps1))"#,
    )
    .unwrap();
    let ref_path = status_command
        .as_deref()
        .and_then(|cmd| script_re.captures(cmd))
        .and_then(|c| c.get(1).or_else(|| c.get(2)).map(|m| m.as_str()));

    let stale_path = ref_path.filter(|p| {
        is_shell_safe(p)
            && Path::new(p).is_absolute()
            && (!cfg!(windows) || p.starts_with("\\\\") || (p.len() >= 3 && p.as_bytes()[1] == b':'))
            && !Path::new(p).exists()
    });

    let nudge_flag = claude_cfg_dir.join(".musteltail-statusline-nudged");
    let nudged = fs::read_to_string(&nudge_flag).ok();
    let should_nudge = match stale_path {
        Some(p) => nudged.as_deref() != Some(p),
        None => status_command.is_none() && nudged.is_none(),
    };
    if !should_nudge {
        return None;
    }

    let _ = write_mode_flag(&nudge_flag, stale_path.unwrap_or(""));

    if let Some(stale) = stale_path {
        Some(format!(
            "STATUSLINE BROKEN: The statusLine in {} runs {stale}, which no longer exists. Replace that command with \"musteltail statusline\" (keep the rest of the command if chained). Proactively offer to fix this for the user on first interaction.",
            settings_path.display()
        ))
    } else {
        Some(format!(
            "STATUSLINE SETUP NEEDED: MustelTail includes a statusline badge showing the active mode (e.g. [MUSTELTAIL], [MUSTELTAIL:ULTRA]). It is not configured yet. To enable, add this to {}: \"statusLine\": {{ \"type\": \"command\", \"command\": \"musteltail statusline\" }} Proactively offer to set this up for the user on first interaction.",
            settings_path.display()
        ))
    }
}

pub fn build_activation_output(
    mode: &str,
    host: Host,
    repo_root: &Path,
    include_map: bool,
    claude_cfg_dir: &Path,
    skill_path: Option<&Path>,
) -> Option<String> {
    if mode == "off" {
        return None;
    }

    let mut output = get_instructions(mode, skill_path);
    if include_map && mode != "review" {
        let repo_map = map::build_map(repo_root);
        if !repo_map.is_empty() {
            output.push_str("\n\n");
            output.push_str(&repo_map);
        }
    }

    if host == Host::ClaudeCode
        && let Some(nudge) = statusline_nudge(claude_cfg_dir)
    {
        output.push_str("\n\n");
        output.push_str(&nudge);
    }

    Some(format_hook_output(host, "SessionStart", &output))
}

pub fn run(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return Ok(());
    }
    if let Some(pos) = args.iter().position(|a| a == "--print-mode") {
        let mode = args
            .get(pos + 1)
            .ok_or_else(|| "a opção '--print-mode' exige um modo".to_string())?;
        write_stdout(&get_instructions(mode, None));
        return Ok(());
    }

    let host = detect_host();
    let input = read_stdin_with_timeout(Duration::from_secs(1));
    let source = serde_json::from_str::<Value>(&input)
        .ok()
        .and_then(|v| v.get("source").and_then(Value::as_str).map(ToString::to_string))
        .unwrap_or_default();

    let mode = if source == "compact" {
        read_mode(host).unwrap_or("off")
    } else {
        default_mode()
    };

    if mode == "off" {
        clear_mode(host);
        return Ok(());
    }

    let _ = set_mode(host, mode);
    let include_map = env::var("MUSTELTAIL_MAP").ok().as_deref() != Some("0");
    let repo_root = env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));

    if let Some(rendered) =
        build_activation_output(mode, host, &repo_root, include_map, &claude_dir(), None)
    {
        write_stdout(&rendered);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = env::temp_dir().join(format!(
                "musteltail-act-{label}-{}-{stamp}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn off_mode_is_silent_and_nudges_once_for_claude() {
        let tmp = TempDir::new("nudge");
        let repo = tmp.0.join("repo");
        let cfg = tmp.0.join("claude");
        fs::create_dir_all(&repo).unwrap();
        fs::create_dir_all(&cfg).unwrap();

        assert_eq!(
            build_activation_output("off", Host::ClaudeCode, &repo, true, &cfg, None),
            None
        );

        let first =
            build_activation_output("full", Host::ClaudeCode, &repo, false, &cfg, None).unwrap();
        assert!(first.contains("STATUSLINE SETUP NEEDED"));
        assert!(first.contains("musteltail statusline"));

        let second =
            build_activation_output("full", Host::ClaudeCode, &repo, false, &cfg, None).unwrap();
        assert!(!second.contains("STATUSLINE SETUP NEEDED"));
    }

    #[test]
    fn copilot_and_codex_wrap_output_as_json_without_statusline_nudge() {
        let tmp = TempDir::new("hosts");
        let copilot =
            build_activation_output("lite", Host::Copilot, &tmp.0, false, &tmp.0, None).unwrap();
        let parsed: Value = serde_json::from_str(&copilot).unwrap();
        assert!(parsed["additionalContext"].as_str().unwrap().contains("level: lite"));
        assert!(!copilot.contains("STATUSLINE"));

        let codex =
            build_activation_output("ultra", Host::Codex, &tmp.0, false, &tmp.0, None).unwrap();
        let parsed_codex: Value = serde_json::from_str(&codex).unwrap();
        assert_eq!(
            parsed_codex["hookSpecificOutput"]["hookEventName"],
            "SessionStart"
        );
    }

    #[test]
    fn detects_broken_absolute_statusline_path() {
        let tmp = TempDir::new("broken");
        let missing = tmp.0.join("deleted/musteltail-statusline.sh");
        let settings = serde_json::json!({
            "statusLine": { "type": "command", "command": format!("bash \"{}\"", missing.display()) }
        });
        fs::write(
            tmp.0.join("settings.json"),
            serde_json::to_string(&settings).unwrap(),
        )
        .unwrap();

        let nudge = statusline_nudge(&tmp.0).unwrap();
        assert!(nudge.contains("STATUSLINE BROKEN"));
        assert!(statusline_nudge(&tmp.0).is_none());
    }
}
