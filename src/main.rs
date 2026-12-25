mod core;
mod hooks;
mod tools;
mod upstream_review;

use std::env;
use std::process::ExitCode;

fn print_help() {
    println!(
        "\
musteltail {} — porte em Rust do Ponytail com revisão manual do upstream

Uso:
  musteltail <subcomando> [opções]

Subcomandos disponíveis:
  upstream-review     Faz fetch (opcional) do upstream e lista commits novos com análise de risco
  activate            Hook SessionStart (ativa modo, injeta regras e mapa do repo)
  mode-tracker        Hook UserPromptSubmit (interpreta /musteltail e desativação)
  subagent            Hook SubagentStart (injeta regras em subagentes com filtro regex)
  map                 Gera mapa compacto dos exports/símbolos do projeto
  statusline          Imprime badge ANSI do modo ativo
  check-rule-copies   Valida cópias sincronizadas de regras e invariantes em SKILL.md / AGENTS.md
  check-versions      Valida consistência de semver entre Cargo.toml, plugin.yaml e manifests JSON
  uninstall           Remove flags, config e statusLine próprios do MustelTail
  help                Mostra esta ajuda

Opções globais:
  -h, --help          Mostra esta ajuda
  -V, --version       Mostra a versão",
        env!("CARGO_PKG_VERSION")
    );
}

fn dispatch(name: &str, args: &[String]) -> Result<(), String> {
    match name {
        "upstream-review" => upstream_review::run(args),
        "activate" => hooks::activate::run(args),
        "mode-tracker" => hooks::mode_tracker::run(args),
        "subagent" => hooks::subagent::run(args),
        "map" => hooks::map::run(args),
        "statusline" => hooks::statusline::run(args),
        "check-rule-copies" => tools::check_rule_copies::run(args),
        "check-versions" => tools::check_versions::run(args),
        "uninstall" => tools::uninstall::run(args),
        other => Err(format!(
            "subcomando desconhecido '{other}'. Use 'musteltail --help' para listar opções."
        )),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    match args.first().map(String::as_str) {
        None | Some("help") | Some("--help") | Some("-h") => {
            print_help();
            ExitCode::SUCCESS
        }
        Some("--version") | Some("-V") => {
            println!("musteltail {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(cmd) => match dispatch(cmd, &args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("musteltail {cmd}: erro: {err}");
                ExitCode::FAILURE
            }
        },
    }
}
