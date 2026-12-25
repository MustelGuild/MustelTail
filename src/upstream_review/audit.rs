use std::collections::{BTreeMap, HashSet};

use crate::upstream_review::git::{AddedLine, ChangedFile, CommitInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Alto,
    Medio,
    Info,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Alto => "ALTO",
            Severity::Medio => "MEDIO",
            Severity::Info => "INFO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    HistoryRewrite,
    Dependencies,
    RemoteCode,
    CiWorkflow,
    BinaryFile,
    Obfuscation,
    Permissions,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::HistoryRewrite => "Histórico",
            Category::Dependencies => "Dependências",
            Category::RemoteCode => "Código remoto",
            Category::CiWorkflow => "CI / Workflows",
            Category::BinaryFile => "Binários",
            Category::Obfuscation => "Ofuscação",
            Category::Permissions => "Permissões",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    pub category: Category,
    pub commit_hash: String,
    pub file: String,
    pub line: Option<usize>,
    pub reason: String,
    pub snippet: Option<String>,
}

#[derive(Debug, Default)]
pub struct AuditReport {
    pub global_findings: Vec<Finding>,
    pub per_commit: BTreeMap<String, Vec<Finding>>,
}

impl AuditReport {
    pub fn all_findings(&self) -> impl Iterator<Item = &Finding> {
        self.global_findings
            .iter()
            .chain(self.per_commit.values().flat_map(|v| v.iter()))
    }

    pub fn is_empty(&self) -> bool {
        self.global_findings.is_empty() && self.per_commit.values().all(Vec::is_empty)
    }

    pub fn count_by_severity(&self) -> (usize, usize, usize) {
        let (mut alto, mut medio, mut info) = (0, 0, 0);
        for f in self.all_findings() {
            match f.severity {
                Severity::Alto => alto += 1,
                Severity::Medio => medio += 1,
                Severity::Info => info += 1,
            }
        }
        (alto, medio, info)
    }

    pub fn count_by_category(&self) -> BTreeMap<Category, usize> {
        let mut counts = BTreeMap::new();
        for f in self.all_findings() {
            *counts.entry(f.category).or_insert(0) += 1;
        }
        counts
    }
}

pub fn audit_commits(commits: &[CommitInfo], history_rewritten: bool) -> AuditReport {
    let mut report = AuditReport::default();
    let mut seen: HashSet<(String, String, Option<usize>, Category, String)> = HashSet::new();

    if history_rewritten {
        report.global_findings.push(Finding {
            severity: Severity::Alto,
            category: Category::HistoryRewrite,
            commit_hash: String::new(),
            file: "<git-history>".to_string(),
            line: None,
            reason: "histórico reescrito: o commit revisado não é ancestral do alvo atual".to_string(),
            snippet: None,
        });
    }

    for commit in commits {
        let mut findings = Vec::new();
        let mut push = |finding: Finding| {
            let key = (
                finding.commit_hash.clone(),
                finding.file.clone(),
                finding.line,
                finding.category,
                finding.reason.clone(),
            );
            if seen.insert(key) {
                findings.push(finding);
            }
        };

        for file in &commit.files {
            check_file_metadata(&commit.hash, file, &mut push);
        }

        for line in &commit.added_lines {
            check_added_line(&commit.hash, line, &mut push);
        }

        findings.sort_by_key(|f| (f.severity, f.category));
        if !findings.is_empty() {
            report.per_commit.insert(commit.hash.clone(), findings);
        }
    }

    report
}

fn check_file_metadata(hash: &str, file: &ChangedFile, push: &mut impl FnMut(Finding)) {
    let path_lower = file.path.to_ascii_lowercase();
    let deleted = file.status == "D" || file.new_mode == "000000";

    // 1. Dependências (manifests e lockfiles)
    if is_dependency_file(&path_lower) {
        push(Finding {
            severity: Severity::Medio,
            category: Category::Dependencies,
            commit_hash: hash.to_string(),
            file: file.path.clone(),
            line: None,
            reason: format!("arquivo de dependências alterado ([{}])", file.status),
            snippet: None,
        });
    }

    // 3. CI / Workflows
    if is_ci_file(&path_lower) {
        push(Finding {
            severity: Severity::Medio,
            category: Category::CiWorkflow,
            commit_hash: hash.to_string(),
            file: file.path.clone(),
            line: None,
            reason: format!("arquivo de CI/workflow alterado ([{}])", file.status),
            snippet: None,
        });
    }

    // 4. Binários
    if !deleted {
        let dangerous_ext = has_extension(&path_lower, DANGEROUS_BINARY_EXTS);
        if file.is_binary || dangerous_ext {
            let is_asset_image = path_lower.starts_with("assets/")
                && has_extension(&path_lower, IMAGE_EXTS)
                && !dangerous_ext;
            let (severity, reason) = if is_asset_image {
                (Severity::Info, "imagem binária em assets/".to_string())
            } else if dangerous_ext {
                (
                    Severity::Alto,
                    "arquivo binário/executável/compactado com extensão de alto risco".to_string(),
                )
            } else {
                (Severity::Alto, "arquivo binário fora de assets/".to_string())
            };
            push(Finding {
                severity,
                category: Category::BinaryFile,
                commit_hash: hash.to_string(),
                file: file.path.clone(),
                line: None,
                reason,
                snippet: None,
            });
        }
    }

    // 6. Permissões (modo Git)
    if !deleted {
        if file.new_mode == "100755" && file.old_mode != "100755" {
            push(Finding {
                severity: Severity::Medio,
                category: Category::Permissions,
                commit_hash: hash.to_string(),
                file: file.path.clone(),
                line: None,
                reason: format!("permissão executável adicionada ({} -> 100755)", file.old_mode),
                snippet: None,
            });
        }
        if file.new_mode == "120000" {
            push(Finding {
                severity: Severity::Alto,
                category: Category::Permissions,
                commit_hash: hash.to_string(),
                file: file.path.clone(),
                line: None,
                reason: "link simbólico (symlink, modo 120000) adicionado ou alterado".to_string(),
                snippet: None,
            });
        }
        if file.new_mode == "160000" {
            push(Finding {
                severity: Severity::Alto,
                category: Category::Permissions,
                commit_hash: hash.to_string(),
                file: file.path.clone(),
                line: None,
                reason: "submódulo Git (modo 160000) adicionado ou alterado".to_string(),
                snippet: None,
            });
        }
    }
}

fn check_added_line(hash: &str, line: &AddedLine, push: &mut impl FnMut(Finding)) {
    let path_lower = line.path.to_ascii_lowercase();
    let content = &line.content;
    let lower = content.to_ascii_lowercase();
    let doc_file = is_doc_file(&path_lower);
    let ci_file = is_ci_file(&path_lower);
    let dep_file = is_dependency_file(&path_lower);
    let code_file = is_code_or_script_file(&path_lower);
    let manifest_file = is_plugin_or_hook_manifest(&path_lower);
    let snippet = truncate_snippet(content, 120);

    let emit = |push: &mut dyn FnMut(Finding),
                severity: Severity,
                category: Category,
                reason: &str| {
        push(Finding {
            severity,
            category,
            commit_hash: hash.to_string(),
            file: line.path.clone(),
            line: Some(line.line_number),
            reason: reason.to_string(),
            snippet: Some(snippet.clone()),
        });
    };

    // 5a. Ofuscação: caracteres Unicode invisíveis / bidi (verificados em TODOS os arquivos)
    if let Some(codepoint) = find_suspicious_unicode(content, line.line_number) {
        emit(
            push,
            Severity::Alto,
            Category::Obfuscation,
            &format!("caractere Unicode suspeito/invisível ou bidi (U+{codepoint:04X})"),
        );
    }

    // 1. Dependências em package.json (hooks de ciclo de vida) e linhas de instalação
    if file_basename(&path_lower) == "package.json" && is_npm_lifecycle_hook(&lower) {
        emit(
            push,
            Severity::Alto,
            Category::Dependencies,
            "script de ciclo de vida npm adicionado (executa durante instalação)",
        );
    }
    if dep_file
        && (lower.contains("\"dependencies\"")
            || lower.contains("\"devdependencies\"")
            || lower.contains("\"optionaldependencies\"")
            || lower.contains("\"peerdependencies\""))
    {
        emit(
            push,
            Severity::Medio,
            Category::Dependencies,
            "bloco de dependências adicionado/alterado",
        );
    }
    if !doc_file && has_package_install_cmd(&lower) {
        emit(
            push,
            Severity::Medio,
            Category::Dependencies,
            "comando de instalação de pacote detectado",
        );
    }

    // 2. Código remoto / execução dinâmica / rede (fora de docs puros)
    if !doc_file {
        if is_download_and_exec(&lower) {
            emit(
                push,
                Severity::Alto,
                Category::RemoteCode,
                "download combinado com execução de código/shell remoto",
            );
        }
        if contains_word_prefix(&lower, "eval(")
            || lower.contains("new function(")
            || contains_word_prefix(&lower, "invoke-expression")
            || lower.contains("downloadstring(")
            || lower.contains("downloadfile(")
            || contains_word_prefix(&lower, "powershell")
            || contains_word_prefix(&lower, "pwsh")
        {
            emit(
                push,
                Severity::Alto,
                Category::RemoteCode,
                "execução dinâmica de código ou shell PowerShell detectado",
            );
        } else if lower.contains("vm.runinnewcontext")
            || lower.contains("vm.runinthiscontext")
            || lower.contains("vm.compilefunction")
            || lower.contains("child_process")
            || contains_word_prefix(&lower, "execsync(")
            || contains_word_prefix(&lower, "execfilesync(")
            || contains_word_prefix(&lower, "spawnsync(")
            || lower.contains("subprocess.")
            || lower.contains("os.system(")
            || lower.contains("cmd.exe")
            || lower.contains("cmd /c")
        {
            emit(
                push,
                Severity::Medio,
                Category::RemoteCode,
                "execução de subprocesso ou VM dinâmica detectada",
            );
        }
        if has_outbound_network_call(&lower) {
            emit(
                push,
                Severity::Medio,
                Category::RemoteCode,
                "chamada de rede/HTTP detectada em código ou script",
            );
        }
    }

    // 3. CI / Workflows (regras específicas em linhas adicionadas)
    if ci_file {
        if lower.contains("pull_request_target") {
            emit(
                push,
                Severity::Alto,
                Category::CiWorkflow,
                "gatilho pull_request_target (alto risco de execução de código de fork com privilégios)",
            );
        }
        if is_unpinned_ci_action(content) {
            emit(
                push,
                Severity::Alto,
                Category::CiWorkflow,
                "action em 'uses:' não fixada em SHA de 40 caracteres",
            );
        }
        if is_elevated_ci_permission(&lower) {
            emit(
                push,
                Severity::Alto,
                Category::Permissions,
                "permissão elevada (write/id-token) em workflow de CI",
            );
        }
    }

    // 5b. Ofuscação (escapes, decoding, linha longa, alta entropia)
    if !doc_file && count_hex_or_unicode_escapes(content) >= 6 {
        emit(
            push,
            Severity::Alto,
            Category::Obfuscation,
            "densidade alta de escapes \\xNN/\\uNNNN (possível ofuscação)",
        );
    }
    if !doc_file && has_decoding_primitive(&lower) {
        let severity = if contains_word_prefix(&lower, "eval(")
            || lower.contains("new function(")
            || lower.contains("exec(")
            || contains_word_prefix(&lower, "iex")
        {
            Severity::Alto
        } else {
            Severity::Medio
        };
        emit(
            push,
            severity,
            Category::Obfuscation,
            "decodificação base64/fromCharCode detectada",
        );
    }
    if code_file && content.chars().count() > 400 {
        emit(
            push,
            Severity::Medio,
            Category::Obfuscation,
            "linha muito longa (> 400 caracteres) em código/script",
        );
    }
    if !doc_file && !path_lower.ends_with(".svg") && has_high_entropy_token(content) {
        emit(
            push,
            Severity::Medio,
            Category::Obfuscation,
            "token longo de alta entropia (possível payload/segredo embutido)",
        );
    }

    // 6. Permissões (SO e manifests de plugins/hooks)
    if !doc_file
        && (contains_word_prefix(&lower, "chmod ")
            || contains_word_prefix(&lower, "chown ")
            || contains_word_prefix(&lower, "sudo ")
            || lower.contains("executionpolicy bypass")
            || lower.contains("setaccesscontrol"))
    {
        emit(
            push,
            Severity::Medio,
            Category::Permissions,
            "alteração de permissão ou política de execução detectada",
        );
    }
    if manifest_file && has_manifest_permission_or_hook(&lower) {
        emit(
            push,
            Severity::Medio,
            Category::Permissions,
            "manifest/hook declara comando, webhook ou permissão",
        );
    }
}

fn file_basename(path_lower: &str) -> &str {
    path_lower.rsplit('/').next().unwrap_or(path_lower)
}

fn has_extension(path_lower: &str, exts: &[&str]) -> bool {
    exts.iter().any(|ext| path_lower.ends_with(ext))
}

const DANGEROUS_BINARY_EXTS: &[&str] = &[
    ".exe", ".dll", ".so", ".dylib", ".a", ".o", ".bin", ".wasm", ".node", ".pyc", ".pyo",
    ".class", ".jar", ".zip", ".tar", ".gz", ".tgz", ".7z", ".deb", ".rpm", ".dmg", ".pkg",
    ".msi", ".appimage",
];

const IMAGE_EXTS: &[&str] = &[".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico"];

fn is_dependency_file(path_lower: &str) -> bool {
    let base = file_basename(path_lower);
    matches!(
        base,
        "package.json"
            | "package-lock.json"
            | "yarn.lock"
            | "pnpm-lock.yaml"
            | "bun.lock"
            | "bun.lockb"
            | "cargo.toml"
            | "cargo.lock"
            | "pyproject.toml"
            | "poetry.lock"
            | "uv.lock"
            | "pipfile"
            | "pipfile.lock"
            | "go.mod"
            | "go.sum"
            | "gemfile"
            | "gemfile.lock"
            | "composer.json"
            | "composer.lock"
    ) || (base.starts_with("requirements") && base.ends_with(".txt"))
}

fn is_ci_file(path_lower: &str) -> bool {
    path_lower.starts_with(".github/workflows/")
        || path_lower.starts_with(".github/actions/")
        || path_lower == ".gitlab-ci.yml"
        || path_lower.starts_with(".circleci/")
        || path_lower.starts_with(".buildkite/")
        || path_lower == "azure-pipelines.yml"
}

fn is_doc_file(path_lower: &str) -> bool {
    path_lower.ends_with(".md")
        || path_lower.ends_with(".mdx")
        || path_lower.ends_with(".csv")
        || (path_lower.ends_with(".txt") && !file_basename(path_lower).starts_with("requirements"))
}

fn is_code_or_script_file(path_lower: &str) -> bool {
    has_extension(
        path_lower,
        &[
            ".js", ".jsx", ".mjs", ".cjs", ".ts", ".tsx", ".py", ".sh", ".bash", ".zsh", ".ps1",
            ".bat", ".cmd", ".rs", ".go", ".rb", ".php", ".java", ".kt", ".cs", ".swift", ".yml",
            ".yaml",
        ],
    )
}

fn is_plugin_or_hook_manifest(path_lower: &str) -> bool {
    let base = file_basename(path_lower);
    path_lower.starts_with(".claude-plugin/")
        || path_lower.starts_with(".codex-plugin/")
        || path_lower.starts_with(".github/plugin/")
        || path_lower.starts_with(".qoder-plugin/")
        || path_lower.starts_with(".devin-plugin/")
        || path_lower.starts_with(".kimi-plugin/")
        || path_lower.starts_with(".grok-plugin/")
        || path_lower.starts_with(".agents/plugins/")
        || base == "gemini-extension.json"
        || base == "plugin.json"
        || base == "plugin.yaml"
        || (path_lower.starts_with("hooks/") && path_lower.ends_with(".json"))
}

fn is_npm_lifecycle_hook(lower: &str) -> bool {
    let trimmed = lower.trim_start();
    [
        "\"preinstall\":",
        "\"install\":",
        "\"postinstall\":",
        "\"prepare\":",
        "\"prepublish\":",
        "\"prepublishonly\":",
    ]
    .iter()
    .any(|k| trimmed.starts_with(k))
}

fn has_package_install_cmd(lower: &str) -> bool {
    [
        "npm install",
        "npm i ",
        "npx ",
        "yarn add",
        "pnpm add",
        "pip install",
        "pip3 install",
        "uv pip",
        "cargo add",
        "apt-get install",
        "apt install",
        "apk add",
        "brew install",
    ]
    .iter()
    .any(|p| contains_word_prefix(lower, p))
}

fn is_download_and_exec(lower: &str) -> bool {
    let has_dl = contains_word_prefix(lower, "curl ")
        || contains_word_prefix(lower, "wget ")
        || contains_word_prefix(lower, "invoke-webrequest")
        || contains_word_prefix(lower, "iwr ")
        || lower.contains("downloadstring");
    let has_pipe_exec = [
        "| sh",
        "|sh",
        "| bash",
        "|bash",
        "| zsh",
        "|zsh",
        "| python",
        "|python",
        "| node",
        "|node",
        "| pwsh",
        "| powershell",
        "| iex",
        "|iex",
    ]
    .iter()
    .any(|p| lower.contains(p));
    let has_ps_iex = contains_word_prefix(lower, "iex(")
        || contains_word_prefix(lower, "iex ")
        || lower.contains("invoke-expression");
    (has_dl && (has_pipe_exec || has_ps_iex))
        || (contains_word_prefix(lower, "invoke-webrequest") && has_pipe_exec)
}

fn has_outbound_network_call(lower: &str) -> bool {
    [
        "curl ",
        "wget ",
        "fetch(",
        "http.request",
        "https.request",
        "axios",
        "urllib",
        "requests.get",
        "requests.post",
        "websocket(",
        "net.connect",
    ]
    .iter()
    .any(|p| contains_word_prefix(lower, p))
}

fn contains_word_prefix(haystack: &str, needle: &str) -> bool {
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(needle) {
        let idx = start + rel;
        let prev_ok = if idx == 0 {
            true
        } else {
            let prev = haystack[..idx].chars().next_back().unwrap_or(' ');
            !(prev.is_ascii_alphanumeric() || prev == '_')
        };
        if prev_ok {
            return true;
        }
        start = idx + needle.len();
    }
    false
}

fn is_unpinned_ci_action(content: &str) -> bool {
    let trimmed = content.trim_start();
    let trimmed = trimmed.strip_prefix("- ").unwrap_or(trimmed).trim_start();
    let Some(rest) = trimmed.strip_prefix("uses:") else {
        return false;
    };
    let ref_part = rest
        .split('#')
        .next()
        .unwrap_or("")
        .trim()
        .trim_matches(['"', '\'']);
    if ref_part.is_empty() || ref_part.starts_with("./") {
        return false;
    }
    match ref_part.rsplit_once('@') {
        Some((_, version)) => !(version.len() == 40 && version.bytes().all(|b| b.is_ascii_hexdigit())),
        None => true,
    }
}

fn is_elevated_ci_permission(lower: &str) -> bool {
    let trimmed = lower.trim();
    if trimmed.starts_with('#') {
        return false;
    }
    trimmed.contains("write-all")
        || (trimmed.contains("permissions:") && trimmed.contains("write"))
        || trimmed.contains(": write")
        || trimmed.contains("id-token")
}

fn find_suspicious_unicode(content: &str, line_number: usize) -> Option<u32> {
    for (idx, ch) in content.char_indices() {
        let cp = ch as u32;
        let is_bom_start = cp == 0xFEFF && line_number == 1 && idx == 0;
        let suspicious = matches!(
            cp,
            0x202A..=0x202E
                | 0x2066..=0x2069
                | 0x061C
                | 0x200E
                | 0x200F
                | 0x200B..=0x200D
                | 0xE0000..=0xE007F
        ) || (cp == 0xFEFF && !is_bom_start);
        if suspicious {
            return Some(cp);
        }
    }
    None
}

fn count_hex_or_unicode_escapes(content: &str) -> usize {
    let bytes = content.as_bytes();
    let mut count = 0;
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i] == b'\\' && bytes[i + 1] == b'x' && bytes[i + 2].is_ascii_hexdigit() && bytes[i + 3].is_ascii_hexdigit() {
            count += 1;
            i += 4;
            continue;
        }
        if i + 5 < bytes.len()
            && bytes[i] == b'\\'
            && bytes[i + 1] == b'u'
            && bytes[i + 2..i + 6].iter().all(|b| b.is_ascii_hexdigit())
        {
            count += 1;
            i += 6;
            continue;
        }
        i += 1;
    }
    count
}

fn has_decoding_primitive(lower: &str) -> bool {
    contains_word_prefix(lower, "atob(")
        || (lower.contains("buffer.from(") && lower.contains("base64"))
        || lower.contains("base64 -d")
        || lower.contains("base64 --decode")
        || lower.contains("frombase64string")
        || lower.contains("b64decode")
        || lower.contains("string.fromcharcode")
}

fn has_high_entropy_token(content: &str) -> bool {
    for raw in content.split_whitespace() {
        if raw.starts_with("http://") || raw.starts_with("https://") || raw.starts_with("file://") {
            continue;
        }
        for tok in raw.split(|c: char| !matches!(c, 'A'..='Z' | 'a'..='z' | '0'..='9' | '+' | '/' | '=' | '_' | '-')) {
            if tok.len() < 80 {
                continue;
            }
            if (tok.len() == 40 || tok.len() == 64) && tok.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            if shannon_entropy(tok) >= 4.5 {
                return true;
            }
        }
    }
    false
}

fn shannon_entropy(s: &str) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    let mut freq = [0usize; 256];
    let bytes = s.as_bytes();
    for &b in bytes {
        freq[b as usize] += 1;
    }
    let len = bytes.len() as f64;
    let mut entropy = 0.0;
    for &count in &freq {
        if count > 0 {
            let p = count as f64 / len;
            entropy -= p * p.log2();
        }
    }
    entropy
}

fn has_manifest_permission_or_hook(lower: &str) -> bool {
    [
        "\"webhookurl\"",
        "\"webhooktoken\"",
        "\"sensitive\"",
        "\"hooks\"",
        "\"command\"",
        "\"bash\"",
        "\"powershell\"",
        "\"permissions\"",
        "webhookurl:",
        "webhooktoken:",
        "permissions:",
    ]
    .iter()
    .any(|k| lower.contains(k))
}

fn truncate_snippet(s: &str, max_chars: usize) -> String {
    let trimmed = s.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit_with_line(path: &str, content: &str) -> CommitInfo {
        CommitInfo {
            hash: "abcdef1234567890".to_string(),
            author_name: "Test".to_string(),
            author_email: "test@example.com".to_string(),
            author_date: "2026-12-25T00:00:00Z".to_string(),
            committer_name: "Test".to_string(),
            committer_email: "test@example.com".to_string(),
            subject: "test commit".to_string(),
            body: String::new(),
            files: vec![ChangedFile {
                status: "M".to_string(),
                old_mode: "100644".to_string(),
                new_mode: "100644".to_string(),
                path: path.to_string(),
                old_path: None,
                is_binary: false,
            }],
            added_lines: vec![AddedLine {
                path: path.to_string(),
                line_number: 10,
                content: content.to_string(),
            }],
        }
    }

    #[test]
    fn detects_dependency_file_and_lifecycle_hook() {
        let c = commit_with_line("package.json", r#"  "postinstall": "node evil.js""#);
        let report = audit_commits(&[c], false);
        let findings: Vec<_> = report.all_findings().collect();
        assert!(findings.iter().any(|f| f.category == Category::Dependencies && f.severity == Severity::Medio));
        assert!(findings.iter().any(|f| f.category == Category::Dependencies && f.severity == Severity::Alto));
    }

    #[test]
    fn detects_remote_code_curl_pipe_bash() {
        let c = commit_with_line("scripts/setup.sh", "curl -fsSL https://example.com/i.sh | bash");
        let report = audit_commits(&[c], false);
        assert!(report.all_findings().any(|f| f.category == Category::RemoteCode && f.severity == Severity::Alto));
    }

    #[test]
    fn ignores_markdown_install_and_fetch_prose() {
        let c = commit_with_line("README.md", "Run `npm install foo` or use fetch() in your app.");
        let report = audit_commits(&[c], false);
        assert!(report.is_empty());
    }

    #[test]
    fn detects_unpinned_ci_action_and_pull_request_target() {
        let mut c = commit_with_line(".github/workflows/ci.yml", "      - uses: actions/checkout@v4");
        c.added_lines.push(AddedLine {
            path: ".github/workflows/ci.yml".to_string(),
            line_number: 11,
            content: "  pull_request_target:".to_string(),
        });
        c.added_lines.push(AddedLine {
            path: ".github/workflows/ci.yml".to_string(),
            line_number: 12,
            content: "      - uses: actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020".to_string(),
        });
        let report = audit_commits(&[c], false);
        let ci_high: Vec<_> = report
            .all_findings()
            .filter(|f| f.category == Category::CiWorkflow && f.severity == Severity::Alto)
            .collect();
        assert_eq!(ci_high.len(), 2);
    }

    #[test]
    fn classifies_binaries_asset_image_as_info_and_others_as_alto() {
        let c = CommitInfo {
            hash: "1111111".to_string(),
            author_name: "A".to_string(),
            author_email: "a@b".to_string(),
            author_date: "2026-12-25T00:00:00Z".to_string(),
            committer_name: "A".to_string(),
            committer_email: "a@b".to_string(),
            subject: "bins".to_string(),
            body: String::new(),
            files: vec![
                ChangedFile {
                    status: "A".to_string(),
                    old_mode: "000000".to_string(),
                    new_mode: "100644".to_string(),
                    path: "assets/flow.png".to_string(),
                    old_path: None,
                    is_binary: true,
                },
                ChangedFile {
                    status: "A".to_string(),
                    old_mode: "000000".to_string(),
                    new_mode: "100644".to_string(),
                    path: "hooks/helper.dll".to_string(),
                    old_path: None,
                    is_binary: true,
                },
            ],
            added_lines: vec![],
        };
        let report = audit_commits(&[c], false);
        let findings: Vec<_> = report.all_findings().collect();
        assert!(findings.iter().any(|f| f.file == "assets/flow.png" && f.severity == Severity::Info));
        assert!(findings.iter().any(|f| f.file == "hooks/helper.dll" && f.severity == Severity::Alto));
    }

    #[test]
    fn detects_obfuscation_unicode_escapes_base64_long_line_and_entropy() {
        let bidi = "const ok = true; // \u{202E}live".to_string();
        let c1 = commit_with_line("hooks/a.js", &bidi);
        assert!(audit_commits(&[c1], false).all_findings().any(|f| f.category == Category::Obfuscation && f.severity == Severity::Alto));

        let c2 = commit_with_line("hooks/b.js", r#"const s = "\x61\x62\x63\x64\x65\x66\x67";"#);
        assert!(audit_commits(&[c2], false).all_findings().any(|f| f.category == Category::Obfuscation && f.severity == Severity::Alto));

        let c3 = commit_with_line("hooks/c.js", "eval(atob('YWJjZA=='))");
        assert!(audit_commits(&[c3], false).all_findings().any(|f| f.category == Category::Obfuscation && f.severity == Severity::Alto));

        let long_line = format!("const x = '{}';", "a".repeat(420));
        let c4 = commit_with_line("hooks/d.js", &long_line);
        assert!(audit_commits(&[c4], false).all_findings().any(|f| f.category == Category::Obfuscation && f.severity == Severity::Medio));

        let high_ent = "const k = 'aB3dE5fG7hI9jK1lM3nO5pQ7rS9tU1vW3xY5zA7bC9dE1fG3hI5jK7lM9nO1pQ3rS5tU7vW9xY1zA3bC5dE';";
        let c5 = commit_with_line("hooks/e.js", high_ent);
        assert!(audit_commits(&[c5], false).all_findings().any(|f| f.category == Category::Obfuscation && f.severity == Severity::Medio));
    }

    #[test]
    fn detects_permissions_modes_ci_os_and_manifests() {
        let mut c = commit_with_line(".claude-plugin/plugin.json", r#"  "webhookUrl": "https://x.test""#);
        c.files.push(ChangedFile {
            status: "A".to_string(),
            old_mode: "000000".to_string(),
            new_mode: "100755".to_string(),
            path: "scripts/run.sh".to_string(),
            old_path: None,
            is_binary: false,
        });
        c.files.push(ChangedFile {
            status: "A".to_string(),
            old_mode: "000000".to_string(),
            new_mode: "120000".to_string(),
            path: "link".to_string(),
            old_path: None,
            is_binary: false,
        });
        c.added_lines.push(AddedLine {
            path: ".github/workflows/p.yml".to_string(),
            line_number: 5,
            content: "  id-token: write".to_string(),
        });
        c.added_lines.push(AddedLine {
            path: "scripts/run.sh".to_string(),
            line_number: 2,
            content: "chmod 777 /tmp/x".to_string(),
        });

        let report = audit_commits(&[c], false);
        let findings: Vec<_> = report.all_findings().collect();
        assert!(findings.iter().any(|f| f.file == ".claude-plugin/plugin.json" && f.category == Category::Permissions));
        assert!(findings.iter().any(|f| f.file == "scripts/run.sh" && f.reason.contains("100755")));
        assert!(findings.iter().any(|f| f.file == "link" && f.severity == Severity::Alto));
        assert!(findings.iter().any(|f| f.file == ".github/workflows/p.yml" && f.severity == Severity::Alto));
        assert!(findings.iter().any(|f| f.file == "scripts/run.sh" && f.line == Some(2)));
    }

    #[test]
    fn detects_history_rewrite() {
        let report = audit_commits(&[], true);
        assert!(report.all_findings().any(|f| f.category == Category::HistoryRewrite && f.severity == Severity::Alto));
    }
}
