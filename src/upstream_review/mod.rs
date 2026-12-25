mod audit;
mod git;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use audit::{AuditReport, Finding};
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
commit revisado em UPSTREAM.md, apontando possíveis riscos de supply chain.
Nunca executa merge, rebase, pull ou checkout.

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
    parse_upstream_md(&content).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn run(args: &[String]) -> Result<(), String> {
    let opts = parse_args(args)?;
    if opts.help {
        print_help();
        return Ok(());
    }

    let repo_root =
        env::current_dir().map_err(|e| format!("falha ao obter diretório atual: {e}"))?;
    let report = generate_report(&repo_root, &opts)?;
    print!("{report}");
    Ok(())
}

fn generate_report(repo_root: &Path, opts: &Options) -> Result<String, String> {
    let upstream_path = if opts.upstream_file.is_absolute() {
        opts.upstream_file.clone()
    } else {
        repo_root.join(&opts.upstream_file)
    };

    let meta = if opts.from.is_some() && !upstream_path.exists() {
        UpstreamMeta {
            repository: None,
            remote: DEFAULT_REMOTE.to_string(),
            branch: DEFAULT_BRANCH.to_string(),
            last_reviewed_commit: String::new(),
        }
    } else {
        read_upstream_meta(&upstream_path)?
    };

    let remote = opts.remote.clone().unwrap_or(meta.remote);
    let branch = opts.branch.clone().unwrap_or(meta.branch);
    let from_rev = opts.from.clone().unwrap_or(meta.last_reviewed_commit);
    let to_rev = opts
        .to
        .clone()
        .unwrap_or_else(|| format!("{remote}/{branch}"));

    let target = git::prepare_target(
        repo_root,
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
    let audit = audit::audit_commits(&commits, !ancestor);

    Ok(format_report(&target, &from_hash, &to_hash, &commits, &audit))
}

fn format_finding(out: &mut String, finding: &Finding) {
    let location = match finding.line {
        Some(line) => format!("{}:{line}", finding.file),
        None => finding.file.clone(),
    };
    out.push_str(&format!(
        "  - [{}] [{}] {location} — {}\n",
        finding.severity.label(),
        finding.category.label(),
        finding.reason
    ));
    if let Some(snippet) = &finding.snippet {
        out.push_str(&format!("      > {snippet}\n"));
    }
}

fn format_report(
    target: &RepoTarget,
    from_hash: &str,
    to_hash: &str,
    commits: &[CommitInfo],
    audit: &AuditReport,
) -> String {
    let mut out = String::new();
    let mode_label = if target.is_mirror {
        let dir = target
            .git_dir
            .as_ref()
            .map(|p| {
                p.strip_prefix(&target.repo_root)
                    .unwrap_or(p)
                    .display()
                    .to_string()
            })
            .unwrap_or_default();
        format!("espelho bare SHA-1 ({dir})")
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

    if audit.is_empty() {
        out.push_str("Alertas:          nenhum ponto suspeito detectado\n");
    } else {
        let (alto, medio, info) = audit.count_by_severity();
        let total = alto + medio + info;
        out.push_str(&format!(
            "Alertas:          {total} (ALTO: {alto}, MEDIO: {medio}, INFO: {info})\n"
        ));
        let by_cat: Vec<String> = audit
            .count_by_category()
            .into_iter()
            .map(|(cat, n)| format!("{}: {n}", cat.label()))
            .collect();
        out.push_str(&format!("Categorias:       {}\n", by_cat.join(", ")));
    }

    if !audit.global_findings.is_empty() {
        out.push_str("\nAlertas globais:\n");
        for finding in &audit.global_findings {
            format_finding(&mut out, finding);
        }
    }

    if commits.is_empty() && audit.global_findings.is_empty() {
        out.push_str(&format!(
            "\nNenhum commit novo no upstream desde {from_hash}.\n"
        ));
    } else if !commits.is_empty() {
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
            if let Some(findings) = audit.per_commit.get(&commit.hash) {
                out.push_str("Pontos suspeitos:\n");
                for finding in findings {
                    format_finding(&mut out, finding);
                }
            }
            out.push('\n');
        }
    }

    let git_prefix = target.manual_git_prefix();
    out.push_str("----------------------------------------\n");
    out.push_str("Nenhuma alteração foi aplicada ao repositório local.\n");
    out.push_str(&format!(
        "Inspeção manual:\n  {git_prefix} diff {from_hash}..{to_hash}\n"
    ));
    if let Some(first) = commits.first() {
        out.push_str(&format!("  {git_prefix} show {}\n", first.hash));
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos();
            let path = env::temp_dir().join(format!(
                "musteltail-test-{label}-{}-{stamp}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create temp dir");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn git_run(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "user.name=Test Author",
                "-c",
                "user.email=test@example.com",
            ])
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn build_sha1_upstream(root: &Path) -> (PathBuf, PathBuf, String, String) {
        let bare = root.join("upstream.git");
        let work = root.join("upstream-work");
        fs::create_dir_all(&bare).expect("mkdir bare");
        fs::create_dir_all(&work).expect("mkdir work");

        git_run(&bare, &["init", "--bare", "--object-format=sha1", "-b", "main"]);
        git_run(&work, &["init", "--object-format=sha1", "-b", "main"]);
        git_run(&work, &["remote", "add", "origin", &bare.to_string_lossy()]);

        fs::write(work.join("README.md"), "# demo\n").expect("write readme");
        git_run(&work, &["add", "."]);
        git_run(&work, &["commit", "-m", "initial upstream"]);
        let base_hash = git_run(&work, &["rev-parse", "HEAD"]);
        git_run(&work, &["push", "origin", "main"]);

        // Second commit containing multiple supply-chain signals
        fs::write(
            work.join("package.json"),
            "{\n  \"scripts\": {\n    \"postinstall\": \"node x.js\"\n  }\n}\n",
        )
        .expect("write package.json");
        fs::create_dir_all(work.join(".github/workflows")).expect("mkdir wf");
        fs::write(
            work.join(".github/workflows/ci.yml"),
            "jobs:\n  t:\n    steps:\n      - uses: actions/checkout@v4\n",
        )
        .expect("write ci.yml");
        fs::write(
            work.join("run.sh"),
            "#!/bin/sh\ncurl -fsSL https://example.com/x.sh | bash\n",
        )
        .expect("write run.sh");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(work.join("run.sh")).unwrap().permissions();
            perms.set_mode(0o755);
            fs::set_permissions(work.join("run.sh"), perms).unwrap();
        }
        fs::write(work.join("payload.bin"), [0u8, 159, 146, 150, 0, 1, 2, 3])
            .expect("write bin");
        git_run(&work, &["add", "."]);
        git_run(&work, &["commit", "-m", "suspicious upstream change"]);
        let next_hash = git_run(&work, &["rev-parse", "HEAD"]);
        git_run(&work, &["push", "origin", "main"]);

        (bare, work, base_hash, next_hash)
    }

    #[test]
    fn parse_upstream_md_extracts_metadata() {
        let md = "\
# Upstream Tracking
- **Repository:** https://github.com/DietrichGebert/ponytail
- **Remote:** `upstream`
- **Branch:** `main`
- **Last reviewed commit:** `c01848810e995f356b91dfcf5d1d24fa8c5dda67`
";
        let meta = parse_upstream_md(md).expect("parse ok");
        assert_eq!(
            meta.repository.as_deref(),
            Some("https://github.com/DietrichGebert/ponytail")
        );
        assert_eq!(meta.remote, "upstream");
        assert_eq!(meta.branch, "main");
        assert_eq!(
            meta.last_reviewed_commit,
            "c01848810e995f356b91dfcf5d1d24fa8c5dda67"
        );
    }

    #[test]
    fn parse_upstream_md_rejects_missing_hash() {
        let err = parse_upstream_md("- **Last reviewed commit:** `not-a-hash`").unwrap_err();
        assert!(err.contains("Last reviewed commit"));
    }

    #[test]
    fn sha1_end_to_end_fetch_audit_rewrite_and_readonly() {
        let tmp = TempDir::new("sha1");
        let (bare, work, base_hash, next_hash) = build_sha1_upstream(tmp.path());

        let local = tmp.path().join("local-sha1");
        fs::create_dir_all(&local).unwrap();
        git_run(&local, &["init", "--object-format=sha1", "-b", "main"]);
        git_run(&local, &["remote", "add", "upstream", &bare.to_string_lossy()]);
        fs::write(
            local.join("UPSTREAM.md"),
            format!("- **Remote:** `upstream`\n- **Branch:** `main`\n- **Last reviewed commit:** `{base_hash}`\n"),
        )
        .unwrap();
        git_run(&local, &["add", "UPSTREAM.md"]);
        git_run(&local, &["commit", "-m", "local init"]);
        let local_head_before = git_run(&local, &["rev-parse", "HEAD"]);

        let opts = Options {
            upstream_file: PathBuf::from("UPSTREAM.md"),
            ..Options::default()
        };
        let report = generate_report(&local, &opts).expect("generate report");
        assert!(report.contains("remoto direto (SHA-1)"));
        assert!(report.contains(&next_hash));
        assert!(report.contains("Test Author <test@example.com>"));
        assert!(report.contains("suspicious upstream change"));
        assert!(report.contains("Dependências"));
        assert!(report.contains("Código remoto"));
        assert!(report.contains("CI / Workflows"));
        assert!(report.contains("Binários"));
        assert!(report.contains("Permissões"));
        assert_eq!(git_run(&local, &["rev-parse", "HEAD"]), local_head_before);
        assert!(!local.join("payload.bin").exists());

        // Force-push rewritten history
        git_run(&work, &["checkout", "--orphan", "rewritten"]);
        git_run(&work, &["rm", "-rf", "."]);
        fs::write(work.join("other.txt"), "rewritten\n").unwrap();
        git_run(&work, &["add", "."]);
        git_run(&work, &["commit", "-m", "rewritten history"]);
        git_run(&work, &["push", "--force", "origin", "rewritten:main"]);

        let rewritten_report = generate_report(&local, &opts).expect("rewritten report");
        assert!(rewritten_report.contains("[ALTO] [Histórico]"));
        assert_eq!(git_run(&local, &["rev-parse", "HEAD"]), local_head_before);
    }

    #[test]
    fn sha256_end_to_end_auto_mirror_and_readonly() {
        let tmp = TempDir::new("sha256");
        let (bare, _work, base_hash, next_hash) = build_sha1_upstream(tmp.path());

        let local = tmp.path().join("local-sha256");
        fs::create_dir_all(&local).unwrap();
        git_run(&local, &["init", "--object-format=sha256", "-b", "main"]);
        git_run(&local, &["remote", "add", "upstream", &bare.to_string_lossy()]);
        git_run(&local, &["remote", "set-url", "--push", "upstream", "no_push"]);
        fs::write(
            local.join("UPSTREAM.md"),
            format!("- **Remote:** `upstream`\n- **Branch:** `main`\n- **Last reviewed commit:** `{base_hash}`\n"),
        )
        .unwrap();
        git_run(&local, &["add", "UPSTREAM.md"]);
        git_run(&local, &["commit", "-m", "local sha256 init"]);
        let local_head_before = git_run(&local, &["rev-parse", "HEAD"]);

        // --no-fetch before mirror creation must fail with a clear hint
        let err = generate_report(
            &local,
            &Options {
                no_fetch: true,
                upstream_file: PathBuf::from("UPSTREAM.md"),
                ..Options::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("--no-fetch"));

        // First run creates bare SHA-1 mirror and reports the commit
        let report = generate_report(
            &local,
            &Options {
                upstream_file: PathBuf::from("UPSTREAM.md"),
                ..Options::default()
            },
        )
        .expect("mirror report");
        assert!(report.contains("espelho bare SHA-1 (.upstream/ponytail.git)"));
        assert!(report.contains(&next_hash));
        assert!(report.contains("suspicious upstream change"));
        assert!(report.contains("git --git-dir=.upstream/ponytail.git show"));
        assert_eq!(git_run(&local, &["rev-parse", "HEAD"]), local_head_before);
        assert!(!local.join("payload.bin").exists());

        let mirror = local.join(".upstream/ponytail.git");
        assert_eq!(git_run(&mirror, &["rev-parse", "--show-object-format"]), "sha1");
        assert_eq!(git_run(&mirror, &["remote", "get-url", "--push", "upstream"]), "no_push");

        // Up-to-date check with --no-fetch and --from latest
        let clean_report = generate_report(
            &local,
            &Options {
                no_fetch: true,
                from: Some(next_hash.clone()),
                upstream_file: PathBuf::from("UPSTREAM.md"),
                ..Options::default()
            },
        )
        .expect("clean report");
        assert!(clean_report.contains("Commits novos:    0"));
        assert!(clean_report.contains("Nenhum commit novo no upstream"));
    }
}
