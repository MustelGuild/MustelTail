use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub const DEFAULT_MIRROR_DIR: &str = ".upstream/ponytail.git";

#[derive(Debug, Clone)]
pub struct RepoTarget {
    pub repo_root: PathBuf,
    pub git_dir: Option<PathBuf>,
    pub is_mirror: bool,
    pub remote: String,
    pub branch: String,
    pub upstream_url: Option<String>,
}

impl RepoTarget {
    pub fn manual_git_prefix(&self) -> String {
        match &self.git_dir {
            Some(dir) => {
                let shown = dir
                    .strip_prefix(&self.repo_root)
                    .unwrap_or(dir)
                    .display();
                format!("git --git-dir={shown}")
            }
            None => "git".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub status: String,
    pub old_mode: String,
    pub new_mode: String,
    pub path: String,
    pub old_path: Option<String>,
    pub is_binary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedLine {
    pub path: String,
    pub line_number: usize,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub hash: String,
    pub author_name: String,
    pub author_email: String,
    pub author_date: String,
    pub committer_name: String,
    pub committer_email: String,
    pub subject: String,
    pub body: String,
    pub files: Vec<ChangedFile>,
    pub added_lines: Vec<AddedLine>,
}

fn base_git_cmd() -> Command {
    let mut cmd = Command::new("git");
    cmd.args([
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.quotePath=false",
    ]);
    cmd
}

fn target_git_cmd(target: &RepoTarget) -> Command {
    let mut cmd = base_git_cmd();
    match &target.git_dir {
        Some(dir) => {
            cmd.arg(format!("--git-dir={}", dir.display()));
        }
        None => {
            cmd.arg("-C").arg(&target.repo_root);
        }
    }
    cmd
}

fn run_checked(mut cmd: Command, context: &str) -> Result<Output, String> {
    let output = cmd
        .output()
        .map_err(|e| format!("falha ao executar git ({context}): {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("código {:?}", output.status.code())
        } else {
            stderr
        };
        return Err(format!("git falhou ({context}): {detail}"));
    }
    Ok(output)
}

fn ensure_safe_arg(value: &str, label: &str) -> Result<(), String> {
    if value.is_empty() || value.starts_with('-') {
        return Err(format!("valor inválido para {label}: '{value}'"));
    }
    Ok(())
}

pub fn repo_object_format(repo_root: &Path) -> Result<String, String> {
    let mut cmd = base_git_cmd();
    cmd.arg("-C")
        .arg(repo_root)
        .args(["rev-parse", "--show-object-format"]);
    let out = run_checked(cmd, "rev-parse --show-object-format")?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn remote_url(repo_root: &Path, remote: &str) -> Option<String> {
    if ensure_safe_arg(remote, "remote").is_err() {
        return None;
    }
    let mut cmd = base_git_cmd();
    cmd.arg("-C")
        .arg(repo_root)
        .args(["remote", "get-url", "--", remote]);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if url.is_empty() { None } else { Some(url) }
}

fn mirror_remote_url(mirror_dir: &Path, remote: &str) -> Option<String> {
    let mut cmd = base_git_cmd();
    cmd.arg(format!("--git-dir={}", mirror_dir.display()))
        .args(["remote", "get-url", "--", remote]);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let url = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if url.is_empty() { None } else { Some(url) }
}

fn configure_mirror_remote(mirror_dir: &Path, remote: &str, url: &str) -> Result<(), String> {
    let existing = mirror_remote_url(mirror_dir, remote);
    match existing {
        None => {
            let mut cmd = base_git_cmd();
            cmd.arg(format!("--git-dir={}", mirror_dir.display()))
                .args(["remote", "add", "--", remote, url]);
            run_checked(cmd, "remote add no espelho")?;
        }
        Some(current) if current != url => {
            let mut cmd = base_git_cmd();
            cmd.arg(format!("--git-dir={}", mirror_dir.display()))
                .args(["remote", "set-url", "--", remote, url]);
            run_checked(cmd, "remote set-url no espelho")?;
        }
        Some(_) => {}
    }

    let mut push_cmd = base_git_cmd();
    push_cmd
        .arg(format!("--git-dir={}", mirror_dir.display()))
        .args(["remote", "set-url", "--push", "--", remote, "no_push"]);
    run_checked(push_cmd, "bloquear push no espelho")?;

    let mut tag_cmd = base_git_cmd();
    tag_cmd
        .arg(format!("--git-dir={}", mirror_dir.display()))
        .args(["config", &format!("remote.{remote}.tagOpt"), "--no-tags"]);
    run_checked(tag_cmd, "desabilitar tags no espelho")?;
    Ok(())
}

pub fn prepare_target(
    repo_root: &Path,
    remote: &str,
    branch: &str,
    fallback_url: Option<&str>,
    mirror_dir_override: Option<&Path>,
    no_fetch: bool,
) -> Result<RepoTarget, String> {
    ensure_safe_arg(remote, "remote")?;
    ensure_safe_arg(branch, "branch")?;

    let format = repo_object_format(repo_root)?;
    let url = remote_url(repo_root, remote).or_else(|| fallback_url.map(String::from));

    match format.as_str() {
        "sha1" => Ok(RepoTarget {
            repo_root: repo_root.to_path_buf(),
            git_dir: None,
            is_mirror: false,
            remote: remote.to_string(),
            branch: branch.to_string(),
            upstream_url: url,
        }),
        "sha256" => {
            let mirror_dir = match mirror_dir_override {
                Some(p) if p.is_absolute() => p.to_path_buf(),
                Some(p) => repo_root.join(p),
                None => repo_root.join(DEFAULT_MIRROR_DIR),
            };
            let initialized = mirror_dir.join("HEAD").is_file();
            if !initialized {
                if no_fetch {
                    return Err(format!(
                        "repositório local usa SHA-256 e o espelho bare SHA-1 '{}' ainda não existe; execute uma vez sem --no-fetch para inicializá-lo",
                        mirror_dir.display()
                    ));
                }
                let url = url.as_deref().ok_or_else(|| {
                    format!(
                        "não foi possível determinar a URL do remoto '{remote}' nem no Git nem no UPSTREAM.md"
                    )
                })?;
                if let Some(parent) = mirror_dir.parent() {
                    fs::create_dir_all(parent).map_err(|e| {
                        format!(
                            "falha ao criar diretório pai '{}': {e}",
                            parent.display()
                        )
                    })?;
                }
                let mut init_cmd = base_git_cmd();
                init_cmd.args(["init", "--bare", "--object-format=sha1", "--"]).arg(&mirror_dir);
                run_checked(init_cmd, "init --bare --object-format=sha1")?;

                for (key, value) in [
                    ("core.hooksPath", "/dev/null"),
                    ("core.fsmonitor", "false"),
                ] {
                    let mut cfg_cmd = base_git_cmd();
                    cfg_cmd
                        .arg(format!("--git-dir={}", mirror_dir.display()))
                        .args(["config", key, value]);
                    run_checked(cfg_cmd, &format!("config {key} no espelho"))?;
                }

                configure_mirror_remote(&mirror_dir, remote, url)?;
            }

            Ok(RepoTarget {
                repo_root: repo_root.to_path_buf(),
                git_dir: Some(mirror_dir),
                is_mirror: true,
                remote: remote.to_string(),
                branch: branch.to_string(),
                upstream_url: url,
            })
        }
        other => Err(format!("formato de objeto Git não suportado: '{other}'")),
    }
}

pub fn fetch(target: &RepoTarget) -> Result<(), String> {
    if target.is_mirror
        && let (Some(mirror_dir), Some(url)) = (&target.git_dir, &target.upstream_url)
    {
        configure_mirror_remote(mirror_dir, &target.remote, url)?;
    }

    let mut cmd = target_git_cmd(target);
    cmd.args(["fetch", "--no-tags", "--", &target.remote]);
    run_checked(cmd, &format!("fetch {}", target.remote))?;
    Ok(())
}

pub fn resolve_commit(target: &RepoTarget, rev: &str) -> Result<String, String> {
    ensure_safe_arg(rev, "revisão")?;
    let mut cmd = target_git_cmd(target);
    cmd.args(["rev-parse", "--verify", &format!("{rev}^{{commit}}")]);
    let out = run_checked(cmd, &format!("rev-parse {rev}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

pub fn is_ancestor(target: &RepoTarget, from: &str, to: &str) -> Result<bool, String> {
    ensure_safe_arg(from, "commit base")?;
    ensure_safe_arg(to, "commit alvo")?;
    let mut cmd = target_git_cmd(target);
    cmd.args(["merge-base", "--is-ancestor", from, to]);
    let output = cmd
        .output()
        .map_err(|e| format!("falha ao executar git (merge-base --is-ancestor): {e}"))?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(format!("git falhou (merge-base --is-ancestor): {stderr}"))
        }
    }
}

pub fn list_commits(target: &RepoTarget, from: &str, to: &str) -> Result<Vec<CommitInfo>, String> {
    ensure_safe_arg(from, "commit base")?;
    ensure_safe_arg(to, "commit alvo")?;
    if from == to {
        return Ok(Vec::new());
    }

    let mut cmd = target_git_cmd(target);
    cmd.args([
        "log",
        "--reverse",
        "--first-parent",
        "--format=%x1e%H%x1f%an%x1f%ae%x1f%aI%x1f%cn%x1f%ce%x1f%s%x1f%b%x1e",
        &format!("{from}..{to}"),
    ]);
    let out = run_checked(cmd, "git log")?;
    let text = String::from_utf8_lossy(&out.stdout);

    let mut commits = Vec::new();
    for raw_record in text.split('\x1e') {
        let trimmed = raw_record.trim_matches(|c| c == '\n' || c == '\r');
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\x1f').collect();
        if parts.len() < 8 {
            continue;
        }
        let hash = parts[0].trim().to_string();
        if hash.is_empty() {
            continue;
        }

        let mut files = diff_tree_raw(target, &hash)?;
        let binaries = diff_tree_numstat_binaries(target, &hash)?;
        for file in &mut files {
            if binaries.contains(&file.path) {
                file.is_binary = true;
            }
        }
        for bin_path in binaries {
            if !files.iter().any(|f| f.path == bin_path) {
                files.push(ChangedFile {
                    status: "M".to_string(),
                    old_mode: "000000".to_string(),
                    new_mode: "000000".to_string(),
                    path: bin_path,
                    old_path: None,
                    is_binary: true,
                });
            }
        }
        let added_lines = diff_tree_added_lines(target, &hash)?;

        commits.push(CommitInfo {
            hash,
            author_name: parts[1].to_string(),
            author_email: parts[2].to_string(),
            author_date: parts[3].to_string(),
            committer_name: parts[4].to_string(),
            committer_email: parts[5].to_string(),
            subject: parts[6].to_string(),
            body: parts[7].trim().to_string(),
            files,
            added_lines,
        });
    }

    Ok(commits)
}

fn diff_tree_raw(target: &RepoTarget, hash: &str) -> Result<Vec<ChangedFile>, String> {
    let mut cmd = target_git_cmd(target);
    cmd.args([
        "diff-tree",
        "--no-commit-id",
        "-r",
        "-m",
        "--first-parent",
        "--root",
        "--raw",
        "-z",
        hash,
    ]);
    let out = run_checked(cmd, &format!("diff-tree --raw {hash}"))?;
    Ok(parse_raw_z(&out.stdout))
}

fn parse_raw_z(bytes: &[u8]) -> Vec<ChangedFile> {
    let mut files = Vec::new();
    let tokens: Vec<&[u8]> = bytes.split(|&b| b == 0).collect();
    let mut i = 0;
    while i < tokens.len() {
        let token = String::from_utf8_lossy(tokens[i]);
        if !token.starts_with(':') {
            i += 1;
            continue;
        }
        let header: Vec<&str> = token[1..].split_whitespace().collect();
        if header.len() < 5 {
            i += 1;
            continue;
        }
        let old_mode = header[0].to_string();
        let new_mode = header[1].to_string();
        let status = header[4].to_string();
        let is_rename_or_copy = status.starts_with('R') || status.starts_with('C');
        i += 1;
        if i >= tokens.len() {
            break;
        }
        if is_rename_or_copy {
            let old_path = String::from_utf8_lossy(tokens[i]).to_string();
            i += 1;
            if i >= tokens.len() {
                break;
            }
            let new_path = String::from_utf8_lossy(tokens[i]).to_string();
            i += 1;
            files.push(ChangedFile {
                status,
                old_mode,
                new_mode,
                path: new_path,
                old_path: Some(old_path),
                is_binary: false,
            });
        } else {
            let path = String::from_utf8_lossy(tokens[i]).to_string();
            i += 1;
            files.push(ChangedFile {
                status,
                old_mode,
                new_mode,
                path,
                old_path: None,
                is_binary: false,
            });
        }
    }
    files
}

fn diff_tree_numstat_binaries(target: &RepoTarget, hash: &str) -> Result<HashSet<String>, String> {
    let mut cmd = target_git_cmd(target);
    cmd.args([
        "diff-tree",
        "--no-commit-id",
        "-r",
        "-m",
        "--first-parent",
        "--root",
        "--numstat",
        "-z",
        hash,
    ]);
    let out = run_checked(cmd, &format!("diff-tree --numstat {hash}"))?;
    Ok(parse_numstat_binaries_z(&out.stdout))
}

fn parse_numstat_binaries_z(bytes: &[u8]) -> HashSet<String> {
    let mut binaries = HashSet::new();
    let tokens: Vec<&[u8]> = bytes.split(|&b| b == 0).collect();
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i].is_empty() {
            i += 1;
            continue;
        }
        let token = String::from_utf8_lossy(tokens[i]);
        let mut parts = token.splitn(3, '\t');
        let (Some(add), Some(del), Some(path_part)) = (parts.next(), parts.next(), parts.next())
        else {
            i += 1;
            continue;
        };
        let is_bin = add == "-" && del == "-";
        if path_part.is_empty() {
            // Formato de rename/copy com -z: "<add>\t<del>\t\0<old>\0<new>\0"
            if i + 2 < tokens.len() {
                let new_path = String::from_utf8_lossy(tokens[i + 2]).to_string();
                if is_bin && !new_path.is_empty() {
                    binaries.insert(new_path);
                }
                i += 3;
            } else {
                break;
            }
        } else {
            if is_bin {
                binaries.insert(path_part.to_string());
            }
            i += 1;
        }
    }
    binaries
}

fn diff_tree_added_lines(target: &RepoTarget, hash: &str) -> Result<Vec<AddedLine>, String> {
    let mut cmd = target_git_cmd(target);
    cmd.args([
        "diff-tree",
        "--no-commit-id",
        "-p",
        "-m",
        "--first-parent",
        "--root",
        "-U0",
        "--no-color",
        hash,
    ]);
    let out = run_checked(cmd, &format!("diff-tree -p {hash}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(parse_added_lines(&text))
}

fn parse_hunk_new_start(header: &str) -> Option<usize> {
    let after_plus = header.split('+').nth(1)?;
    let num_part = after_plus
        .split([',', ' '])
        .next()?;
    num_part.parse::<usize>().ok()
}

fn parse_added_lines(diff: &str) -> Vec<AddedLine> {
    let mut added = Vec::new();
    let mut current_file: Option<String> = None;
    let mut next_line: usize = 0;
    let mut in_hunk = false;

    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            in_hunk = false;
            current_file = rest
                .rsplit(" b/")
                .next()
                .map(|p| p.trim_matches('"').to_string());
            continue;
        }
        if let Some(path) = line.strip_prefix("+++ ") {
            in_hunk = false;
            if path == "/dev/null" {
                current_file = None;
            } else {
                let clean = path.strip_prefix("b/").unwrap_or(path);
                current_file = Some(clean.trim_matches('"').to_string());
            }
            continue;
        }
        if line.starts_with("--- ") {
            in_hunk = false;
            continue;
        }
        if line.starts_with("@@ ") {
            if let Some(start) = parse_hunk_new_start(line) {
                next_line = start;
                in_hunk = true;
            } else {
                in_hunk = false;
            }
            continue;
        }
        if in_hunk
            && let Some(content) = line.strip_prefix('+')
            && let Some(file) = &current_file
        {
            added.push(AddedLine {
                path: file.clone(),
                line_number: next_line,
                content: content.to_string(),
            });
            next_line += 1;
        }
    }

    added
}
