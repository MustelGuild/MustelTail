use std::io::{self, Write};
use std::time::Duration;

use serde_json::Value;

use crate::core::config::{
    WriteConfigError, default_mode, is_deactivation_command, normalize_mode, write_default_mode,
};
use crate::core::instructions::get_instructions;
use crate::core::runtime::{
    Host, clear_mode, detect_host, format_hook_output, read_mode, read_stdin_with_timeout,
    set_mode, write_stdout,
};

pub fn print_help() {
    println!(
        "\
Uso: musteltail mode-tracker [--get-default | --set-default <modo>]

Hook UserPromptSubmit: interpreta comandos /musteltail [lite|full|ultra|off|default <modo>]
e frases de desativação ('stop musteltail' / 'normal mode')."
    );
}

#[derive(Debug, PartialEq, Eq)]
pub enum TrackerAction {
    None,
    Report { mode: String },
    Switch { mode: String },
    Deactivate,
    SetDefault { mode: String },
}

pub fn classify_prompt(prompt_raw: &str, live_mode: Option<&str>, default_mode: &str) -> TrackerAction {
    let prompt = prompt_raw.trim().to_ascii_lowercase();
    let starts_cmd = prompt.starts_with("/musteltail")
        || prompt.starts_with("@musteltail")
        || prompt.starts_with("$musteltail");

    if starts_cmd {
        let mut parts = prompt.split_whitespace();
        let raw_cmd = parts.next().unwrap_or("");
        let cmd = if let Some(rest) = raw_cmd.strip_prefix('@').or_else(|| raw_cmd.strip_prefix('$')) {
            format!("/{rest}")
        } else {
            raw_cmd.to_string()
        };
        let arg = parts.next().unwrap_or("");

        // Skills one-shot (/musteltail-review, etc.) não alteram o nível da sessão.
        if cmd == "/musteltail" || cmd == "/musteltail:musteltail" {
            if arg == "default" {
                if let Some(dmode) = parts.next().and_then(normalize_mode) {
                    return TrackerAction::SetDefault {
                        mode: dmode.to_string(),
                    };
                }
                return TrackerAction::None;
            }
            if let Some(mode) = normalize_mode(arg) {
                return if mode == "off" {
                    TrackerAction::Deactivate
                } else {
                    TrackerAction::Switch {
                        mode: mode.to_string(),
                    }
                };
            }
            if arg.is_empty() {
                if let Some(live) = live_mode.filter(|&m| m != "off") {
                    return TrackerAction::Report {
                        mode: live.to_string(),
                    };
                }
                let next = if default_mode == "off" {
                    "full"
                } else {
                    default_mode
                };
                return TrackerAction::Switch {
                    mode: next.to_string(),
                };
            }
        }
    }

    if is_deactivation_command(&prompt) {
        return TrackerAction::Deactivate;
    }

    TrackerAction::None
}

pub fn run(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("--get-default") {
        println!("{}", default_mode());
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("--set-default") {
        let mode = args
            .get(1)
            .ok_or_else(|| "a opção '--set-default' exige um modo".to_string())?;
        return match write_default_mode(mode) {
            Ok(Some(saved)) => {
                println!("{saved}");
                Ok(())
            }
            Ok(None) => Err(format!("modo padrão inválido: '{mode}'")),
            Err(err) => Err(err.to_string()),
        };
    }

    let host = detect_host();
    let input = read_stdin_with_timeout(Duration::from_secs(1));
    let prompt = serde_json::from_str::<Value>(&input)
        .ok()
        .and_then(|v| v.get("prompt").and_then(Value::as_str).map(ToString::to_string))
        .unwrap_or_default();

    let action = classify_prompt(&prompt, read_mode(host), default_mode());
    match action {
        TrackerAction::None => {}
        TrackerAction::SetDefault { mode } => {
            let notice = match write_default_mode(&mode) {
                Ok(_) => format!("MUSTELTAIL DEFAULT SET — new sessions start in {mode}."),
                Err(err @ WriteConfigError::HardLink(_))
                | Err(err @ WriteConfigError::InvalidJson(_)) => {
                    let msg = format!("MUSTELTAIL DEFAULT NOT SAVED. {err}");
                    if host == Host::Copilot {
                        let _ = writeln!(io::stderr(), "{msg}");
                    }
                    msg
                }
                Err(err) => return Err(err.to_string()),
            };
            write_stdout(&format_hook_output(host, "UserPromptSubmit", &notice));
        }
        TrackerAction::Report { mode } => {
            let msg = format!("MUSTELTAIL MODE ACTIVE — level: {mode}");
            write_stdout(&format_hook_output(host, "UserPromptSubmit", &msg));
        }
        TrackerAction::Switch { mode } => {
            let _ = set_mode(host, &mode);
            let header = format!("MUSTELTAIL MODE CHANGED — level: {mode}");
            let body = if host == Host::Codex {
                format!("{header}\n\n{}", get_instructions(&mode, None))
            } else {
                header
            };
            write_stdout(&format_hook_output(host, "UserPromptSubmit", &body));
        }
        TrackerAction::Deactivate => {
            clear_mode(host);
            write_stdout(&format_hook_output(
                host,
                "UserPromptSubmit",
                "MUSTELTAIL MODE OFF",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_commands_toggles_and_ignores_one_shot_skills() {
        assert_eq!(
            classify_prompt("/musteltail ultra", None, "full"),
            TrackerAction::Switch {
                mode: "ultra".to_string()
            }
        );
        assert_eq!(
            classify_prompt("$musteltail:musteltail lite", None, "full"),
            TrackerAction::Switch {
                mode: "lite".to_string()
            }
        );
        assert_eq!(
            classify_prompt("/musteltail", Some("ultra"), "full"),
            TrackerAction::Report {
                mode: "ultra".to_string()
            }
        );
        assert_eq!(
            classify_prompt("/musteltail", Some("off"), "off"),
            TrackerAction::Switch {
                mode: "full".to_string()
            }
        );
        assert_eq!(
            classify_prompt("/musteltail default lite", None, "full"),
            TrackerAction::SetDefault {
                mode: "lite".to_string()
            }
        );
        assert_eq!(
            classify_prompt("/musteltail-review", Some("full"), "full"),
            TrackerAction::None
        );
        assert_eq!(
            classify_prompt("/musteltail off", Some("full"), "full"),
            TrackerAction::Deactivate
        );
        assert_eq!(
            classify_prompt("stop musteltail!", Some("full"), "full"),
            TrackerAction::Deactivate
        );
        assert_eq!(
            classify_prompt("add a normal mode button", Some("full"), "full"),
            TrackerAction::None
        );
    }
}
