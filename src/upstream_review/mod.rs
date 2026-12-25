mod git;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use git::{CommitInfo, RepoTarget};

const DEFAULT_UPSTREAM_FILE: &str = "UPSTREAM.md";
const DEFAULT_REMOTE: &str = "upstream";
const DEFAULT_BRANCH: &str = "main";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpstreamMeta {
    pub repository: Option<String>,
    pub remote: String,
    pub branch: String,
    pub last_reviewed_commit: String,
}

#[derive(Debug, Default)]
struct Options {
    no_fetch: bool,
    remote: Option<String>,
    branch: Option<String>,
    from: Option<String>,
    to: Option<String>,
    upstream_file: PathBuf,
    mirror_dir: Option<PathBuf>,
    help: bool,
}

pub fn print_help() {
    println!(
        "\
Uso: musteltail upstream-review [opções]

Faz fetch somente leitura do upstream e lista os commits novos desde o último
commit revisado em UPSTREAM.md. Nunca executa merge, rebase, pull ou checkout.

Opções:
  --no-fetch              Não executa git fetch antes de listar commits
  --remote <nome>         Sobrescreve o remoto (padrão: UPSTREAM.md ou 'upstream')
  --branch <nome>         Sobrescreve a branch (padrão: UPSTREAM.md ou 'main')
  --from <rev>            Sobrescreve o commit base revisado
  --to <rev>              Sobrescreve a ref alvo (padrão: <remote>/<branch>)
  --upstream-file <path>  Caminho do arquivo UPSTREAM.md (padrão: UPSTREAM.md)
  --mirror-dir <path>     Caminho do espelho bare SHA-1 em repos SHA-256
                          (padrão: .upstream/ponytail.git)
  -h, --help              Mostra esta ajuda"
    );
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        upstream_file: PathBuf::from(DEFAULT_UPSTREAM_FILE),
        ..Options::default()
    };

    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "-h" | "--help" => {
                opts.help = true;
                return Ok(opts);
            }
            "--no-fetch" => opts.no_fetch = true,
            "--remote" => opts.remote = Some(next_value(args, &mut i, "--remote")?),
            "--branch" => opts.branch = Some(next_value(args, &mut i, "--branch")?),
            "--from" => opts.from = Some(next_value(args, &mut i, "--from")?),
            "--to" => opts.to = Some(next_value(args, &mut i, "--to")?),
            "--upstream-file" => {
                opts.upstream_file = PathBuf::from(next_value(args, &mut i, "--upstream-file")?);
            }
            "--mirror-dir" => {
                opts.mirror_dir = Some(PathBuf::from(next_value(args, &mut i, "--mirror-dir")?));
            }
            other => return Err(format!("opção desconhecida: '{other}'")),
        }
        i += 1;
    }

    Ok(opts)
}

fn next_value(args: &[String], i: &mut usize, flag: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("a opção '{flag}' exige um valor"))
}

fn extract_field_value(line: &str, key: &str) -> Option<String> {
    let trimmed = line.trim().trim_start_matches(['-', '*', ' ']);
    let lower = trimmed.to_ascii_lowercase();
    let needle = format!("{key}:");
    let pos = lower.find(&needle)?;
    let prefix = lower[..pos].trim_matches(['*', ' ', '_']);
    if !prefix.is_empty() {
        return None;
    }
    let raw = trimmed[pos + needle.len()..].trim();
    let cleaned = raw.trim_matches(['*', '`', ' ']).trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

fn is_hex_hash(value: &str) -> bool {
    (7..=40).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn parse_upstream_md(content: &str) -> Result<UpstreamMeta, String> {
    let mut repository = None;
    let mut remote = None;
    let mut branch = None;
    let mut last_reviewed_commit = None;

    for line in content.lines() {
        if repository.is_none()
            && let Some(v) = extract_field_value(line, "repository")
        {
            repository = Some(v);
        }
        if remote.is_none()
            && let Some(v) = extract_field_value(line, "remote")
        {
            remote = Some(v);
        }
        if branch.is_none()
            && let Some(v) = extract_field_value(line, "branch")
        {
            branch = Some(v);
        }
        if last_reviewed_commit.is_none()
            && let Some(v) = extract_field_value(line, "last reviewed commit")
        {
            let token = v.split_whitespace().next().unwrap_or("").trim_matches('`');
            if is_hex_hash(token) {
                last_reviewed_commit = Some(token.to_string());
            }
        }
    }

    let last_reviewed_commit = last_reviewed_commit.ok_or_else(|| {
        "não foi possível encontrar um hash hexadecimal válido em 'Last reviewed commit:' no UPSTREAM.md".to_string()
    })?;

    Ok(UpstreamMeta {
        repository,
        remote: remote.unwrap_or_else(|| DEFAULT_REMOTE.to_string()),
        branch: branch.unwrap_or_else(|| DEFAULT_BRANCH.to_string()),
        last_reviewed_commit,
    })
}

fn read_upstream_meta(path: &Path) -> Result<UpstreamMeta, String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("falha ao ler '{}': {e}", path.display()))?;
    parse_upstream_meta_or_err(&content, path)
}

fn parse_upstream_meta_or_err(content: &str, path: &Path) -> Result<UpstreamMeta, String> {
    parse_upstream_md(content).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn run(args: &[String]) -> Result<(), String> {
    let opts = parse_args(args)?;
    if opts.help {
        print_help();
        return Ok(());
    }

    let repo_root =
        env::current_dir().map_err(|e| format!("falha ao obter diretório atual: {e}"))?;

    let meta = if opts.from.is_some() && !opts.upstream_file.exists() {
        UpstreamMeta {
            repository: None,
            remote: DEFAULT_REMOTE.to_string(),
            branch: DEFAULT_BRANCH.to_string(),
            last_reviewed_commit: String::new(),
        }
    } else {
        read_upstream_meta(&opts.upstream_file)?
    };

    let remote = opts.remote.unwrap_or(meta.remote);
    let branch = opts.branch.unwrap_or(meta.branch);
    let from_rev = opts.from.unwrap_or(meta.last_reviewed_commit);
    let to_rev = opts.to.unwrap_or_else(|| format!("{remote}/{branch}"));

    let target = git::prepare_target(
        &repo_root,
        &remote,
        &branch,
        meta.repository.as_deref(),
        opts.mirror_dir.as_deref(),
        opts.no_fetch,
    )?;

    if !opts.no_fetch {
        git::fetch(&target)?;
    }

    let from_hash = git::resolve_commit(&target, &from_rev)?;
    let to_hash = git::resolve_commit(&target, &to_rev)?;
    let ancestor = git::is_ancestor(&target, &from_hash, &to_hash)?;
    let commits = git::list_commits(&target, &from_hash, &to_hash)?;

    let report = format_report(&target, &from_hash, &to_hash, !ancestor, &commits);
    print!("{report}");
    Ok(())
}

fn format_report(
    target: &RepoTarget,
    from_hash: &str,
    to_hash: &str,
    history_rewritten: bool,
    commits: &[CommitInfo],
) -> String {
    let mut out = String::new();
    let mode_label = if target.is_mirror {
        format!("espelho bare SHA-1 ({})", target.git_dir.as_ref().map(|p| {
            p.strip_prefix(&target.repo_root).unwrap_or(p).display().to_string()
        }).unwrap_or_default())
    } else {
        "remoto direto (SHA-1)".to_string()
    };

    out.push_str("=== Relatório de revisão do upstream ===\n");
    out.push_str(&format!("Remoto:           {}\n", target.remote));
    out.push_str(&format!("Branch:           {}\n", target.branch));
    out.push_str(&format!("Modo de acesso:   {mode_label}\n"));
    out.push_str(&format!("Último revisado:  {from_hash}\n"));
    out.push_str(&format!("Alvo atual:       {to_hash}\n"));
    out.push_str(&format!("Commits novos:    {}\n", commits.len()));

    if history_rewritten {
        out.push_str(
            "\n[ALERTA ALTO] Histórico reescrito: o commit revisado não é ancestral do alvo atual!\n",
        );
    }

    if commits.is_empty() && !history_rewritten {
        out.push_str(&format!(
            "\nNenhum commit novo no upstream desde {from_hash}.\n"
        ));
    } else {
        out.push('\n');
        for commit in commits {
            out.push_str(&format!("commit {}\n", commit.hash));
            out.push_str(&format!(
                "Autor:     {} <{}>\n",
                commit.author_name, commit.author_email
            ));
            if commit.committer_name != commit.author_name
                || commit.committer_email != commit.author_email
            {
                out.push_str(&format!(
                    "Committer: {} <{}>\n",
                    commit.committer_name, commit.committer_email
                ));
            }
            out.push_str(&format!("Data:      {}\n", commit.author_date));
            out.push_str(&format!("Mensagem:  {}\n", commit.subject));
            if !commit.body.is_empty() {
                for line in commit.body.lines() {
                    out.push_str(&format!("           {line}\n"));
                }
            }
            if !commit.files.is_empty() {
                out.push_str("Arquivos alterados:\n");
                for file in &commit.files {
                    let mut tags = Vec::new();
                    if file.is_binary {
                        tags.push("binário".to_string());
                    }
                    if file.old_mode != file.new_mode
                        && file.old_mode != "000000"
                        && file.new_mode != "000000"
                    {
                        tags.push(format!("modo {} -> {}", file.old_mode, file.new_mode));
                    } else if file.old_mode == "000000"
                        && (file.new_mode == "100755"
                            || file.new_mode == "120000"
                            || file.new_mode == "160000")
                    {
                        tags.push(format!("modo {}", file.new_mode));
                    }
                    let path_display = match &file.old_path {
                        Some(old) => format!("{old} -> {}", file.path),
                        None => file.path.clone(),
                    };
                    if tags.is_empty() {
                        out.push_str(&format!("  [{}] {}\n", file.status, path_display));
                    } else {
                        out.push_str(&format!(
                            "  [{}] {} ({})\n",
                            file.status,
                            path_display,
                            tags.join(", ")
                        ));
                    }
                }
            }
            out.push('\n');
        }
    }

    let git_prefix = target.manual_git_prefix();
    out.push_str("----------------------------------------\n");
    out.push_str("Nenhuma alteração foi aplicada ao repositório local.\n");
    out.push_str(&format!("Inspeção manual:\n  {git_prefix} diff {from_hash}..{to_hash}\n"));
    if let Some(first) = commits.first() {
        out.push_str(&format!("  {git_prefix} show {}\n", first.hash));
    }

    out
}
