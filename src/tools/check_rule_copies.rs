use std::env;
use std::fs;
use std::path::{Path, PathBuf};

const RULE_COPIES: &[&str] = &[
    ".agents/rules/musteltail.md",
    ".github/copilot-instructions.md",
];

const INVARIANTS: &[&str] = &[
    "in this codebase",
    "grep every caller",
    "never about the change itself",
    "shortcut: <the limit>, <when to upgrade>",
    "correct on edge cases",
    "Lazy code without its check is unfinished",
    "validation at trust boundaries",
    "prevents data loss",
    "security",
    "accessibility",
];

pub fn print_help() {
    println!(
        "\
Uso: musteltail check-rule-copies [--root <dir>]

Valida que as cópias de regras (.agents/rules/musteltail.md e
.github/copilot-instructions.md) coincidem com o corpo canônico de AGENTS.md e
que as invariantes essenciais estão presentes em AGENTS.md e
skills/musteltail/SKILL.md."
    );
}

fn read_normalized(root: &Path, rel: &str) -> Result<String, String> {
    let path = root.join(rel);
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("falha ao ler '{}': {e}", path.display()))?;
    Ok(raw.replace("\r\n", "\n").trim().to_string())
}

fn strip_frontmatter(text: &str) -> &str {
    if let Some(rest) = text.strip_prefix("---\n")
        && let Some(end) = rest.find("\n---")
    {
        return rest[end + 4..].trim_start();
    }
    text
}

fn canonical_body(agents: &str) -> &str {
    const SELF_NOTE: &str = "\n\n(Yes, this file also applies";
    match agents.rfind(SELF_NOTE) {
        Some(idx) => agents[..idx].trim(),
        None => agents.trim(),
    }
}

pub fn check_root(root: &Path) -> Result<String, Vec<String>> {
    let mut errors = Vec::new();
    let agents = match read_normalized(root, "AGENTS.md") {
        Ok(text) => text,
        Err(err) => return Err(vec![err]),
    };
    let canonical = canonical_body(&agents);

    for rel in RULE_COPIES {
        match read_normalized(root, rel) {
            Ok(text) => {
                let actual = strip_frontmatter(&text).trim();
                if actual != canonical {
                    errors.push(format!("{rel} divergiu de AGENTS.md"));
                }
            }
            Err(err) => errors.push(err),
        }
    }

    let skill = match read_normalized(root, "skills/musteltail/SKILL.md") {
        Ok(text) => text,
        Err(err) => {
            errors.push(err);
            return Err(errors);
        }
    };

    for phrase in INVARIANTS {
        for (label, text) in [
            ("skills/musteltail/SKILL.md", skill.as_str()),
            ("AGENTS.md", agents.as_str()),
        ] {
            if !text.contains(phrase) {
                errors.push(format!("{label} está sem a invariante: \"{phrase}\""));
            }
        }
    }

    if errors.is_empty() {
        Ok(format!(
            "Cópias de regras coincidem com AGENTS.md ({} arquivos); {} invariantes presentes em SKILL.md e AGENTS.md.",
            RULE_COPIES.len(),
            INVARIANTS.len()
        ))
    } else {
        Err(errors)
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    let mut root: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            "--root" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| "a opção '--root' exige um diretório".to_string())?;
                root = Some(PathBuf::from(value));
            }
            other => return Err(format!("opção desconhecida: '{other}'")),
        }
        i += 1;
    }

    let root = match root {
        Some(p) => p,
        None => env::current_dir().map_err(|e| format!("falha ao obter diretório atual: {e}"))?,
    };

    match check_root(&root) {
        Ok(msg) => {
            println!("{msg}");
            Ok(())
        }
        Err(errs) => Err(errs.join("\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = env::temp_dir().join(format!(
                "musteltail-rules-{label}-{}-{stamp}",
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

    fn write_fixture(root: &Path, agents: &str, copy: &str, skill: &str) {
        fs::write(root.join("AGENTS.md"), agents).unwrap();
        for rel in RULE_COPIES {
            let path = root.join(rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, copy).unwrap();
        }
        let skill_path = root.join("skills/musteltail/SKILL.md");
        fs::create_dir_all(skill_path.parent().unwrap()).unwrap();
        fs::write(skill_path, skill).unwrap();
    }

    #[test]
    fn accepts_matching_copies_and_invariants() {
        let tmp = TempDir::new("ok");
        let body = INVARIANTS.join("\n");
        let agents = format!("{body}\n\n(Yes, this file also applies to MustelTail.)");
        let copy = format!("---\ndescription: test\n---\n\n{body}\n");
        write_fixture(&tmp.0, &agents, &copy, &body);
        assert!(check_root(&tmp.0).is_ok());
    }

    #[test]
    fn rejects_drifted_copy_and_missing_invariant() {
        let tmp = TempDir::new("bad");
        let body = INVARIANTS.join("\n");
        let skill = body.replace("accessibility", "");
        write_fixture(&tmp.0, &body, "divergent text", &skill);
        let errs = check_root(&tmp.0).unwrap_err();
        assert!(errs.iter().any(|e| e.contains(".agents/rules/musteltail.md")));
        assert!(errs.iter().any(|e| e.contains(".github/copilot-instructions.md")));
        assert!(errs.iter().any(|e| e.contains("accessibility")));
    }
}
