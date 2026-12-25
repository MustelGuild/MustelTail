use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_musteltail");

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!(
            "musteltail-it-{label}-{}-{stamp}",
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

fn base_cmd(tmp: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new(BIN);
    cmd.args(args)
        .env("HOME", tmp.join("home"))
        .env("USERPROFILE", tmp.join("home"))
        .env("XDG_CONFIG_HOME", tmp.join("xdg"))
        .env("CLAUDE_CONFIG_DIR", tmp.join("claude"))
        .env_remove("CLAUDE_PROJECT_DIR")
        .env_remove("PLUGIN_DATA")
        .env_remove("COPILOT_PLUGIN_DATA")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("MUSTELTAIL_DEFAULT_MODE")
        .env_remove("MUSTELTAIL_MAP")
        .env_remove("MUSTELTAIL_SUBAGENT_MATCHER")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

fn run_with_stdin(mut cmd: Command, input: &[u8]) -> (bool, String, String) {
    let mut child = cmd.spawn().expect("spawn musteltail");
    child.stdin.as_mut().unwrap().write_all(input).unwrap();
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn help_lists_all_subcommands() {
    let tmp = TempDir::new("help");
    let (ok, stdout, _) = run_with_stdin(base_cmd(&tmp.0, &["--help"]), b"");
    assert!(ok);
    for sub in [
        "upstream-review",
        "activate",
        "mode-tracker",
        "subagent",
        "map",
        "statusline",
        "check-rule-copies",
        "check-versions",
        "uninstall",
    ] {
        assert!(stdout.contains(sub), "missing subcommand '{sub}' in --help");
    }
}

#[test]
fn claude_lifecycle_roundtrip_and_uninstall() {
    let tmp = TempDir::new("claude");
    fs::create_dir_all(tmp.0.join("claude")).unwrap();

    let (ok, out, _) = run_with_stdin(
        base_cmd(&tmp.0, &["activate"]),
        br#"{"source":"startup"}"#,
    );
    assert!(ok);
    assert!(out.contains("MUSTELTAIL MODE ACTIVE"));
    assert!(out.contains("level: full"));
    assert!(out.contains("STATUSLINE SETUP NEEDED"));

    let (ok, out, _) = run_with_stdin(
        base_cmd(&tmp.0, &["mode-tracker"]),
        br#"{"prompt":"/musteltail ultra"}"#,
    );
    assert!(ok);
    assert!(out.contains("level: ultra"));

    let (ok, badge, _) = run_with_stdin(base_cmd(&tmp.0, &["statusline"]), b"");
    assert!(ok);
    assert_eq!(badge, "\x1b[38;5;173m[MUSTELTAIL:ULTRA]\x1b[0m");

    // Compaction preserves live mode instead of resetting to default.
    let (ok, out, _) = run_with_stdin(
        base_cmd(&tmp.0, &["activate"]),
        br#"{"source":"compact"}"#,
    );
    assert!(ok);
    assert!(out.contains("level: ultra"));

    let (ok, out, _) = run_with_stdin(
        base_cmd(&tmp.0, &["mode-tracker"]),
        br#"{"prompt":"/musteltail default lite"}"#,
    );
    assert!(ok);
    assert!(out.contains("MUSTELTAIL DEFAULT SET"));
    let cfg: Value = serde_json::from_str(
        &fs::read_to_string(tmp.0.join("xdg/musteltail/config.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(cfg["defaultMode"], "lite");

    let (ok, out, _) = run_with_stdin(
        base_cmd(&tmp.0, &["mode-tracker"]),
        br#"{"prompt":"stop musteltail!"}"#,
    );
    assert!(ok);
    assert_eq!(out, "MUSTELTAIL MODE OFF");

    let (ok, badge, _) = run_with_stdin(base_cmd(&tmp.0, &["statusline"]), b"");
    assert!(ok);
    assert!(badge.is_empty());

    // Uninstall preserves third-party statusLine segments.
    fs::write(
        tmp.0.join("claude/settings.json"),
        r#"{"statusLine":{"type":"command","command":"other-badge && musteltail statusline"}}"#,
    )
    .unwrap();
    let (ok, _, _) = run_with_stdin(base_cmd(&tmp.0, &["uninstall"]), b"");
    assert!(ok);
    assert!(!tmp.0.join("xdg/musteltail/config.json").exists());
    let settings: Value =
        serde_json::from_str(&fs::read_to_string(tmp.0.join("claude/settings.json")).unwrap())
            .unwrap();
    assert_eq!(settings["statusLine"]["command"], "other-badge");
}

#[test]
fn codex_and_copilot_json_contracts() {
    let tmp = TempDir::new("hosts");
    let mut codex_act = base_cmd(&tmp.0, &["activate"]);
    codex_act.env("PLUGIN_DATA", tmp.0.join("codex-data"));
    let (ok, out, _) = run_with_stdin(codex_act, br#"{"source":"startup"}"#);
    assert!(ok);
    let parsed: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(parsed["hookSpecificOutput"]["hookEventName"], "SessionStart");
    assert!(!out.contains("STATUSLINE"));

    let mut codex_sw = base_cmd(&tmp.0, &["mode-tracker"]);
    codex_sw.env("PLUGIN_DATA", tmp.0.join("codex-data"));
    let (ok, out, _) = run_with_stdin(codex_sw, br#"{"prompt":"/musteltail lite"}"#);
    assert!(ok);
    let parsed: Value = serde_json::from_str(&out).unwrap();
    assert!(parsed["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap()
        .contains("The smallest complete change"));

    let mut copilot_act = base_cmd(&tmp.0, &["activate"]);
    copilot_act.env("COPILOT_PLUGIN_DATA", tmp.0.join("copilot-data"));
    let (ok, out, _) = run_with_stdin(copilot_act, br#"{"source":"startup"}"#);
    assert!(ok);
    let parsed: Value = serde_json::from_str(&out).unwrap();
    assert!(parsed["additionalContext"].as_str().unwrap().contains("level: full"));

    let mut copilot_mt = base_cmd(&tmp.0, &["mode-tracker"]);
    copilot_mt.env("COPILOT_PLUGIN_DATA", tmp.0.join("copilot-data"));
    let (ok, out, _) = run_with_stdin(copilot_mt, br#"{"prompt":"/musteltail ultra"}"#);
    assert!(ok);
    assert_eq!(out, "{}");
}

#[test]
fn subagent_matcher_and_redos_immunity() {
    let tmp = TempDir::new("subagent");
    run_with_stdin(base_cmd(&tmp.0, &["activate"]), br#"{"source":"startup"}"#);

    let mut matched = base_cmd(&tmp.0, &["subagent"]);
    matched.env("MUSTELTAIL_SUBAGENT_MATCHER", "explore|general");
    let (ok, out, _) = run_with_stdin(matched, br#"{"agent_type":"General"}"#);
    assert!(ok);
    assert!(out.contains("MUSTELTAIL MODE ACTIVE"));

    let mut skipped = base_cmd(&tmp.0, &["subagent"]);
    skipped.env("MUSTELTAIL_SUBAGENT_MATCHER", "explore|general");
    let (ok, out, _) = run_with_stdin(skipped, br#"{"agent_type":"writer"}"#);
    assert!(ok);
    assert!(out.is_empty());

    let mut redos = base_cmd(&tmp.0, &["subagent"]);
    redos.env("MUSTELTAIL_SUBAGENT_MATCHER", "(a+)+$");
    let payload = format!(r#"{{"agent_type":"{}!"}}"#, "a".repeat(35));
    let start = Instant::now();
    let (ok, out, _) = run_with_stdin(redos, payload.as_bytes());
    assert!(ok);
    assert!(out.is_empty());
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn chunked_utf8_stdin_is_decoded_without_corruption() {
    let tmp = TempDir::new("utf8");
    let mut cmd = base_cmd(&tmp.0, &["mode-tracker"]);
    let mut child = cmd.spawn().unwrap();
    let payload = "\u{FEFF}{\"prompt\":\"/musteltail lite\"}".as_bytes();
    let stdin = child.stdin.as_mut().unwrap();
    for chunk in payload.chunks(3) {
        stdin.write_all(chunk).unwrap();
        stdin.flush().unwrap();
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("level: lite"));
}

#[test]
fn opencode_and_hermes_thin_adapters_delegate_to_cli() {
    let tmp = TempDir::new("adapters");
    let bin_dir = Path::new(BIN).parent().unwrap();
    let existing_path = env::var_os("PATH").unwrap_or_default();
    let path_env = env::join_paths(
        std::iter::once(bin_dir.to_path_buf()).chain(env::split_paths(&existing_path)),
    )
    .unwrap();

    let node_script = r#"
import plugin from './.opencode/plugins/musteltail.mjs';
const srv = await plugin.server();
const cfg = {};
await srv.config(cfg);
if (!cfg.command?.musteltail || !cfg.command?.['musteltail-review']) {
  throw new Error('missing commands');
}
const out = { system: [] };
await srv['experimental.chat.system.transform']({}, out);
if (!out.system.join('\n').includes('MUSTELTAIL MODE ACTIVE')) {
  throw new Error('missing ruleset');
}
console.log('opencode-ok');
"#;
    let node_out = Command::new("node")
        .args(["--input-type=module", "-e", node_script])
        .env("PATH", &path_env)
        .env("HOME", tmp.0.join("home"))
        .env("USERPROFILE", tmp.0.join("home"))
        .env("XDG_CONFIG_HOME", tmp.0.join("xdg"))
        .output()
        .unwrap();
    assert!(
        node_out.status.success(),
        "node stderr: {}",
        String::from_utf8_lossy(&node_out.stderr)
    );
    assert!(String::from_utf8_lossy(&node_out.stdout).contains("opencode-ok"));

    let py_script = r#"
import importlib.util, types
spec = importlib.util.spec_from_file_location('mt', '__init__.py')
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
ctx = types.SimpleNamespace(
    skills=[], hooks=[], cmds=[],
    register_skill=lambda n, p: ctx.skills.append(n),
    register_hook=lambda n, f: ctx.hooks.append(n),
    register_command=lambda n, f, **kw: ctx.cmds.append(n),
)
mod.register(ctx)
assert len(ctx.skills) == 7, ctx.skills
assert 'musteltail' in ctx.cmds and 'musteltail-task-to-pr' in ctx.cmds
assert 'pre_llm_call' in ctx.hooks and 'pre_gateway_dispatch' in ctx.hooks
text = mod.build_injected_context('ultra')
assert 'level: ultra' in text
rw = mod.rewrite_gateway_command(types.SimpleNamespace(text='/musteltail-review staged'))
assert rw and rw['action'] == 'rewrite'
print('hermes-ok')
"#;
    let python = if cfg!(windows) { "python" } else { "python3" };
    let py_out = Command::new(python)
        .args(["-B", "-c", py_script])
        .env("PATH", &path_env)
        .env("HOME", tmp.0.join("home"))
        .env("USERPROFILE", tmp.0.join("home"))
        .env("XDG_CONFIG_HOME", tmp.0.join("xdg"))
        .output()
        .unwrap();
    assert!(
        py_out.status.success(),
        "python stderr: {}",
        String::from_utf8_lossy(&py_out.stderr)
    );
    assert!(String::from_utf8_lossy(&py_out.stdout).contains("hermes-ok"));
}
