use crate::core::config::{claude_dir, read_mode_flag};
use crate::core::runtime::{shared_state_path, write_stdout};

pub fn print_help() {
    println!(
        "\
Uso: musteltail statusline

Imprime o badge ANSI do modo ativo do MustelTail ([MUSTELTAIL] ou
[MUSTELTAIL:<NIVEL>]) lendo a flag compartilhada em $CLAUDE_CONFIG_DIR."
    );
}

pub fn format_badge(mode: &str) -> String {
    let color = if mode == "ultra" { "173" } else { "108" };
    if mode.is_empty() || mode == "full" {
        format!("\x1b[38;5;{color}m[MUSTELTAIL]\x1b[0m")
    } else {
        format!(
            "\x1b[38;5;{color}m[MUSTELTAIL:{}]\x1b[0m",
            mode.to_ascii_uppercase()
        )
    }
}

pub fn run(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return Ok(());
    }
    let flag = shared_state_path(&claude_dir());
    if let Some(mode) = read_mode_flag(&flag) {
        write_stdout(&format_badge(mode));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_ansi_badges() {
        assert_eq!(format_badge("full"), "\x1b[38;5;108m[MUSTELTAIL]\x1b[0m");
        assert_eq!(
            format_badge("lite"),
            "\x1b[38;5;108m[MUSTELTAIL:LITE]\x1b[0m"
        );
        assert_eq!(
            format_badge("ultra"),
            "\x1b[38;5;173m[MUSTELTAIL:ULTRA]\x1b[0m"
        );
    }
}
