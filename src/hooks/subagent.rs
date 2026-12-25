use std::env;
use std::time::Duration;

use regex::{Regex, RegexBuilder};
use serde_json::Value;

use crate::core::instructions::get_instructions;
use crate::core::runtime::{detect_host, format_hook_output, read_mode, read_stdin_with_timeout, write_stdout};

pub fn print_help() {
    println!(
        "\
Uso: musteltail subagent

Hook SubagentStart: injeta as instruções do modo ativo em subagentes.
Usa MUSTELTAIL_SUBAGENT_MATCHER (regex linear, case-insensitive) para filtrar
por agent_type; regex inválida ou payload ausente fazem fail-open (injetam)."
    );
}

pub fn compile_matcher(pattern: Option<&str>) -> Option<Regex> {
    let raw = pattern?.trim();
    if raw.is_empty() {
        return None;
    }
    RegexBuilder::new(raw).case_insensitive(true).build().ok()
}

pub fn should_inject_for_input(matcher: Option<&Regex>, stdin_json: &str) -> bool {
    let Some(re) = matcher else {
        return true;
    };
    let agent_type = serde_json::from_str::<Value>(stdin_json)
        .ok()
        .and_then(|v| v.get("agent_type").and_then(Value::as_str).map(str::trim).map(ToString::to_string))
        .unwrap_or_default();
    if agent_type.is_empty() {
        return true;
    }
    re.is_match(&agent_type)
}

pub fn run(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return Ok(());
    }

    let host = detect_host();
    let Some(mode) = read_mode(host).filter(|&m| m != "off") else {
        return Ok(());
    };

    let matcher_env = env::var("MUSTELTAIL_SUBAGENT_MATCHER").ok();
    let matcher = compile_matcher(matcher_env.as_deref());

    // Sem matcher válido, evita ler stdin para nunca bloquear spawn de subagente.
    if let Some(ref re) = matcher {
        let input = read_stdin_with_timeout(Duration::from_secs(1));
        if !should_inject_for_input(Some(re), &input) {
            return Ok(());
        }
    }

    let instructions = get_instructions(mode, None);
    write_stdout(&format_hook_output(host, "SubagentStart", &instructions));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn matches_case_insensitively_and_fails_open() {
        let re = compile_matcher(Some("explore|general")).unwrap();
        assert!(should_inject_for_input(Some(&re), r#"{"agent_type":"General"}"#));
        assert!(!should_inject_for_input(Some(&re), r#"{"agent_type":"coder"}"#));
        assert!(should_inject_for_input(Some(&re), "not-json"));
        assert!(should_inject_for_input(Some(&re), r#"{"agent_type":""}"#));
        assert!(compile_matcher(Some("[unclosed")).is_none());
    }

    #[test]
    fn resists_catastrophic_backtracking_redos() {
        let re = compile_matcher(Some("(a+)+$")).unwrap();
        let payload = format!(r#"{{"agent_type":"{}!"}}"#, "a".repeat(40));
        let start = Instant::now();
        assert!(!should_inject_for_input(Some(&re), &payload));
        assert!(start.elapsed() < Duration::from_millis(200));
    }
}
