use std::fs;
use std::path::Path;

use regex::Regex;
use serde_json::Value;

use crate::core::config::{claude_dir, config_path, opencode_dir};

pub fn print_help() {
    println!(
        "\
Uso: musteltail uninstall

Remove o estado gravado pelo MustelTail fora dos arquivos do plugin: flags de
modo (Claude Code e OpenCode), config.json, flag de aviso da statusline e apenas
o segmento próprio de statusLine em settings.json (preservando comandos de
outros plugins)."
    );
}

fn remove_file_if_exists(path: &Path, label: &str, out: &mut Vec<String>) -> Result<(), String> {
    match fs::remove_file(path) {
        Ok(()) => {
            out.push(format!("Removido {label}: {}", path.display()));
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("falha ao remover '{}': {e}", path.display())),
    }
}

fn remove_dir_if_exists(path: &Path, label: &str, out: &mut Vec<String>) -> Result<(), String> {
    if path.exists() {
        fs::remove_dir_all(path)
            .map_err(|e| format!("falha ao remover diretório '{}': {e}", path.display()))?;
        out.push(format!("Removido {label}: {}", path.display()));
    }
    Ok(())
}

pub fn uninstall_in(
    claude_cfg: &Path,
    opencode_cfg: &Path,
    cfg_file: &Path,
) -> Result<(Vec<String>, Vec<String>), String> {
    let mut logs = Vec::new();
    let mut warnings = Vec::new();

    remove_file_if_exists(&claude_cfg.join(".musteltail-active"), "flag de modo", &mut logs)?;
    remove_file_if_exists(
        &claude_cfg.join(".musteltail-statusline-nudged"),
        "flag de aviso da statusline",
        &mut logs,
    )?;
    remove_dir_if_exists(
        &claude_cfg.join("musteltail-modes"),
        "flags de modo por projeto",
        &mut logs,
    )?;
    remove_file_if_exists(
        &opencode_cfg.join(".musteltail-active"),
        "flag de modo do OpenCode",
        &mut logs,
    )?;
    remove_file_if_exists(cfg_file, "arquivo de configuração", &mut logs)?;

    let settings_path = claude_cfg.join("settings.json");
    if let Ok(raw) = fs::read_to_string(&settings_path) {
        let clean = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
        match serde_json::from_str::<Value>(clean) {
            Ok(Value::Object(mut settings)) => {
                let cmd_opt = settings
                    .get("statusLine")
                    .and_then(Value::as_object)
                    .and_then(|sl| sl.get("command"))
                    .and_then(Value::as_str)
                    .map(ToString::to_string);

                let own_re = Regex::new(
                    r#"(?:^|[\s"'\\/])(?:musteltail\s+statusline|musteltail-statusline\.(?:sh|ps1))(?:$|[\s"'])"#,
                )
                .unwrap();

                if let Some(cmd) = cmd_opt
                    && own_re.is_match(&cmd)
                {
                    let sep_re = Regex::new(r"&&|;").unwrap();
                    let others: Vec<&str> = sep_re
                        .split(&cmd)
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !own_re.is_match(s))
                        .collect();

                    if others.is_empty() {
                        settings.remove("statusLine");
                        logs.push(format!(
                            "Removida entrada statusLine do MustelTail em {}",
                            settings_path.display()
                        ));
                    } else {
                        if let Some(sl) = settings
                            .get_mut("statusLine")
                            .and_then(Value::as_object_mut)
                        {
                            sl.insert("command".to_string(), Value::String(others.join(" && ")));
                        }
                        logs.push(format!(
                            "Removido segmento statusLine do MustelTail em {}",
                            settings_path.display()
                        ));
                    }
                    let serialized = serde_json::to_string_pretty(&Value::Object(settings))
                        .map_err(|e| format!("falha ao serializar settings.json: {e}"))?;
                    fs::write(&settings_path, format!("{serialized}\n"))
                        .map_err(|e| format!("falha ao gravar settings.json: {e}"))?;
                }
            }
            Ok(_) | Err(_) => {
                warnings.push(format!(
                    "settings.json malformado — não foi possível remover a entrada statusLine do MustelTail. Remova manualmente em: {}",
                    settings_path.display()
                ));
            }
        }
    }

    Ok((logs, warnings))
}

pub fn run(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return Ok(());
    }
    let (logs, warnings) = uninstall_in(&claude_dir(), &opencode_dir(), &config_path())?;
    for line in logs {
        println!("{line}");
    }
    for warn in warnings {
        eprintln!("aviso: {warn}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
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
                "musteltail-uninstall-{label}-{}-{stamp}",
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
    fn removes_only_musteltail_state_and_preserves_other_statusline() {
        let tmp = TempDir::new("preserve");
        let claude = tmp.0.join("claude");
        let opencode = tmp.0.join("opencode");
        let cfg = tmp.0.join("musteltail/config.json");
        fs::create_dir_all(claude.join("musteltail-modes")).unwrap();
        fs::create_dir_all(&opencode).unwrap();
        fs::create_dir_all(cfg.parent().unwrap()).unwrap();

        fs::write(claude.join(".musteltail-active"), "full").unwrap();
        fs::write(claude.join(".musteltail-statusline-nudged"), "").unwrap();
        fs::write(claude.join("musteltail-modes/abc"), "ultra").unwrap();
        fs::write(opencode.join(".musteltail-active"), "lite").unwrap();
        fs::write(&cfg, "{}").unwrap();
        fs::write(
            claude.join("settings.json"),
            r#"{"statusLine":{"type":"command","command":"other-tool && musteltail statusline"},"theme":"dark"}"#,
        )
        .unwrap();

        let (logs, warnings) = uninstall_in(&claude, &opencode, &cfg).unwrap();
        assert!(warnings.is_empty());
        assert!(!logs.is_empty());
        assert!(!claude.join(".musteltail-active").exists());
        assert!(!claude.join("musteltail-modes").exists());
        assert!(!opencode.join(".musteltail-active").exists());
        assert!(!cfg.exists());

        let settings: Value =
            serde_json::from_str(&fs::read_to_string(claude.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(settings["statusLine"]["command"], "other-tool");
        assert_eq!(settings["theme"], "dark");
    }

    #[test]
    fn warns_and_leaves_malformed_settings_untouched() {
        let tmp = TempDir::new("malformed");
        let settings = tmp.0.join("settings.json");
        fs::write(&settings, "{broken").unwrap();
        let (_, warnings) =
            uninstall_in(&tmp.0, &tmp.0.join("oc"), &tmp.0.join("cfg.json")).unwrap();
        assert_eq!(warnings.len(), 1);
        assert_eq!(fs::read_to_string(&settings).unwrap(), "{broken");
    }
}
