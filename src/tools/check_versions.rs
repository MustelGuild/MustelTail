use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::Value;

const JSON_VERSION_FILES: &[&str] = &[
    ".claude-plugin/plugin.json",
    ".codex-plugin/plugin.json",
    ".github/plugin/plugin.json",
    "gemini-extension.json",
    "package.json",
];

pub fn print_help() {
    println!(
        "\
Uso: musteltail check-versions [--root <dir>]

Valida que Cargo.toml, plugin.yaml e os manifests JSON dos hosts compartilham a
mesma versão semver X.Y.Z fixada. Quando GITHUB_REF_TYPE=tag, exige também que
GITHUB_REF_NAME (sem prefixo 'v') coincida com essa versão."
    );
}

fn read_toml_package_version(path: &Path) -> Result<String, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("{}: falha ao ler: {e}", path.display()))?;
    let clean = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    let mut in_package = false;
    for line in clean.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package
            && let Some(rest) = trimmed.strip_prefix("version")
            && let Some(val) = rest.trim_start().strip_prefix('=')
        {
            return Ok(val.trim().trim_matches(['"', '\'']).to_string());
        }
    }
    Err(format!("{}: campo [package].version não encontrado", path.display()))
}

fn read_yaml_version(path: &Path) -> Result<String, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("{}: falha ao ler: {e}", path.display()))?;
    let clean = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    for line in clean.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("version:") {
            return Ok(rest.trim().trim_matches(['"', '\'']).to_string());
        }
    }
    Err(format!("{}: campo version não encontrado", path.display()))
}

fn read_json_version(path: &Path) -> Result<String, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("{}: falha ao ler: {e}", path.display()))?;
    let clean = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
    let val: Value = serde_json::from_str(clean)
        .map_err(|e| format!("{}: JSON inválido: {e}", path.display()))?;
    val.get("version")
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .ok_or_else(|| format!("{}: campo version ausente ou não é string", path.display()))
}

pub fn check_root(
    root: &Path,
    ref_type: Option<&str>,
    ref_name: Option<&str>,
) -> Result<String, Vec<String>> {
    let semver_re = Regex::new(r"^\d+\.\d+\.\d+$").unwrap();
    let mut entries: Vec<(&str, String)> = Vec::new();
    let mut errors = Vec::new();

    match read_toml_package_version(&root.join("Cargo.toml")) {
        Ok(v) => entries.push(("Cargo.toml", v)),
        Err(e) => errors.push(e),
    }
    match read_yaml_version(&root.join("plugin.yaml")) {
        Ok(v) => entries.push(("plugin.yaml", v)),
        Err(e) => errors.push(e),
    }
    for rel in JSON_VERSION_FILES {
        match read_json_version(&root.join(rel)) {
            Ok(v) => entries.push((rel, v)),
            Err(e) => errors.push(e),
        }
    }

    for (rel, version) in &entries {
        if !semver_re.is_match(version) {
            errors.push(format!(
                "{rel}: versão deve ser semver fixada X.Y.Z, obtido '{version}'"
            ));
        }
    }

    let distinct: BTreeSet<&str> = entries.iter().map(|(_, v)| v.as_str()).collect();
    if distinct.len() > 1 {
        let mut msg = String::from("Divergência de versão entre manifests:");
        for (rel, v) in &entries {
            msg.push_str(&format!("\n  {v}\t{rel}"));
        }
        errors.push(msg);
    }

    if distinct.len() == 1
        && ref_type == Some("tag")
        && let Some(shared) = distinct.iter().next()
    {
        let tag = ref_name.unwrap_or("");
        let tag_version = tag.strip_prefix('v').unwrap_or(tag);
        if semver_re.is_match(tag_version) && tag_version != *shared {
            errors.push(format!(
                "tag de release '{tag}' não coincide com a versão '{shared}'"
            ));
        }
    }

    if errors.is_empty() {
        let shared = distinct.iter().next().copied().unwrap_or("");
        Ok(format!(
            "Todos os {} arquivos de versão estão fixados em {shared}.",
            entries.len()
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
    let ref_type = env::var("GITHUB_REF_TYPE").ok();
    let ref_name = env::var("GITHUB_REF_NAME").ok();

    match check_root(&root, ref_type.as_deref(), ref_name.as_deref()) {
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
                "musteltail-ver-{label}-{}-{stamp}",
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

    fn seed(root: &Path, version: &str) {
        fs::write(
            root.join("Cargo.toml"),
            format!("[package]\nname = \"musteltail\"\nversion = \"{version}\"\n"),
        )
        .unwrap();
        fs::write(
            root.join("plugin.yaml"),
            format!("name: musteltail\nversion: {version}\n"),
        )
        .unwrap();
        for rel in JSON_VERSION_FILES {
            let p = root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, format!("{{\"version\":\"{version}\"}}")).unwrap();
        }
    }

    #[test]
    fn accepts_consistent_versions_and_matching_tag() {
        let tmp = TempDir::new("ok");
        seed(&tmp.0, "0.1.0");
        assert!(check_root(&tmp.0, Some("tag"), Some("v0.1.0")).is_ok());
    }

    #[test]
    fn rejects_mismatch_unpinned_and_wrong_tag() {
        let tmp = TempDir::new("bad");
        seed(&tmp.0, "0.1.0");
        assert!(check_root(&tmp.0, Some("tag"), Some("v0.2.0")).is_err());

        fs::write(tmp.0.join("plugin.yaml"), "name: musteltail\nversion: 0.2.0\n").unwrap();
        assert!(check_root(&tmp.0, None, None).is_err());

        seed(&tmp.0, "0.1.0-beta.1");
        assert!(check_root(&tmp.0, None, None).is_err());
    }
}
