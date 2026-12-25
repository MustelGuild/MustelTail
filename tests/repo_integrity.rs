use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_musteltail");

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn check_rule_copies_and_check_versions_pass_on_repo() {
    let rc = Command::new(BIN)
        .args(["check-rule-copies", "--root"])
        .arg(repo_root())
        .output()
        .unwrap();
    assert!(
        rc.status.success(),
        "check-rule-copies failed: {}",
        String::from_utf8_lossy(&rc.stderr)
    );

    let ver = Command::new(BIN)
        .args(["check-versions", "--root"])
        .arg(repo_root())
        .output()
        .unwrap();
    assert!(
        ver.status.success(),
        "check-versions failed: {}",
        String::from_utf8_lossy(&ver.stderr)
    );
}

#[test]
fn repository_layout_and_manifests_are_valid_and_clean() {
    let root = repo_root();

    // Gemini CLI auto-loads hooks/hooks.json; must not exist.
    assert!(!root.join("hooks/hooks.json").exists());
    // Band & Board explicitly excluded (D12).
    assert!(!root.join("hooks/claude-band.json").exists());
    assert!(!root.join("hooks/band").exists());

    for rel in [
        "hooks/claude-codex-hooks.json",
        "hooks/copilot-hooks.json",
        ".claude-plugin/plugin.json",
        ".claude-plugin/marketplace.json",
        ".codex-plugin/plugin.json",
        ".github/plugin/plugin.json",
        ".github/plugin/marketplace.json",
        ".agents/plugins/marketplace.json",
        "gemini-extension.json",
        "plugin.json",
        "opencode.json",
        "package.json",
        "skills/plugin.json",
    ] {
        let raw = fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let parsed: Value =
            serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{rel} invalid JSON: {e}"));
        assert!(parsed.is_object(), "{rel} must be a JSON object");
        if rel.starts_with("hooks/") {
            assert!(!raw.contains("node -e"), "{rel} must not invoke node -e");
        }
    }

    let yaml = fs::read_to_string(root.join("plugin.yaml")).unwrap();
    assert!(yaml.contains("name: musteltail"));
    assert!(yaml.contains("provides_hooks:"));
    assert!(yaml.contains("provides_commands:"));
    assert!(yaml.contains("provides_skills:"));

    let skills_count = fs::read_dir(root.join("skills"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().join("SKILL.md").is_file())
        .count();
    assert_eq!(skills_count, 7);

    let toml_count = fs::read_dir(root.join("commands"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("toml"))
        .count();
    assert_eq!(toml_count, 7);

    let oc_cmd_count = fs::read_dir(root.join(".opencode/command"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("md"))
        .count();
    assert_eq!(oc_cmd_count, 7);
}

#[cfg(unix)]
#[test]
fn install_script_syntax_help_and_version_validation() {
    let root = repo_root();
    let script = root.join("install.sh");

    let syntax = Command::new("bash")
        .args(["-n"])
        .arg(&script)
        .output()
        .unwrap();
    assert!(
        syntax.status.success(),
        "bash -n install.sh failed: {}",
        String::from_utf8_lossy(&syntax.stderr)
    );

    let help = Command::new(&script).arg("--help").output().unwrap();
    assert!(help.status.success());
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("--from-source"));
    assert!(help_text.contains("--from-release"));

    let bad_ver = Command::new(&script)
        .args(["--version", "../evil"])
        .output()
        .unwrap();
    assert!(!bad_ver.status.success());

    let conflict = Command::new(&script)
        .args(["--from-source", "--from-release"])
        .output()
        .unwrap();
    assert!(!conflict.status.success());
}
