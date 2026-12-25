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
  upstream-review   Faz fetch (opcional) do upstream e lista commits novos com análise de risco
  help              Mostra esta ajuda

Opções globais:
  -h, --help        Mostra esta ajuda
  -V, --version     Mostra a versão

Subcomandos futuros do porte completo (activate, mode-tracker, subagent, map,
statusline, cursor-hooks, uninstall, check-rule-copies, check-versions,
build-openclaw-skills, band-import, etc.) serão adicionados a este mesmo CLI.",
        env!("CARGO_PKG_VERSION")
    );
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
        Some("upstream-review") => match upstream_review::run(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("musteltail upstream-review: erro: {err}");
                ExitCode::FAILURE
            }
        },
        Some(other) => {
            eprintln!("musteltail: subcomando desconhecido '{other}'.");
            eprintln!("Use 'musteltail --help' para ver os subcomandos disponíveis.");
            ExitCode::FAILURE
        }
    }
}
