use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use regex::Regex;

const DEFAULT_BUDGET: usize = 2000;
const MAX_FILES: usize = 4000;
const MAX_READ_BYTES: usize = 65_536;

pub fn print_help() {
    println!(
        "\
Uso: musteltail map [dir]

Lista funções, classes e exports de nível superior do projeto (uma linha por
pasta) dentro do orçamento de caracteres definido por MUSTELTAIL_MAP_CHARS
(padrão: 2000)."
    );
}

fn budget() -> usize {
    env::var("MUSTELTAIL_MAP_CHARS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_BUDGET)
}

fn list_files(root: &Path, skip_dir: &Regex) -> Vec<String> {
    if let Ok(out) = Command::new("git")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.quotePath=false",
            "-C",
        ])
        .arg(root)
        .arg("ls-files")
        .output()
        && out.status.success()
    {
        let tracked: Vec<String> = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| !l.is_empty())
            .take(MAX_FILES * 5)
            .map(ToString::to_string)
            .collect();
        if !tracked.is_empty() {
            return tracked;
        }
    }

    let mut out = Vec::new();
    walk_dir(root, root, 0, skip_dir, &mut out);
    out
}

fn walk_dir(root: &Path, dir: &Path, depth: usize, skip_dir: &Regex, out: &mut Vec<String>) {
    if depth > 6 || out.len() > MAX_FILES * 5 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for ent in entries.flatten() {
        let name = ent.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') {
            continue;
        }
        let path = ent.path();
        let Ok(rel_path) = path.strip_prefix(root) else {
            continue;
        };
        let rel = rel_path.to_string_lossy().replace('\\', "/");
        let Ok(ft) = ent.file_type() else {
            continue;
        };
        if ft.is_dir() {
            if !skip_dir.is_match(&format!("{rel}/")) {
                walk_dir(root, &path, depth + 1, skip_dir, out);
            }
        } else if ft.is_file() {
            out.push(rel);
        }
    }
}

fn lang_for_ext(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension()?.to_str()?;
    match ext {
        "py" => Some("py"),
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" => Some("js"),
        "go" => Some("go"),
        "rs" => Some("rs"),
        "rb" => Some("rb"),
        "java" | "kt" | "swift" | "cs" | "php" => Some("jvm"),
        _ => None,
    }
}

struct Patterns {
    py: Vec<Regex>,
    js: Vec<Regex>,
    go: Vec<Regex>,
    rs: Vec<Regex>,
    rb: Vec<Regex>,
    jvm: Vec<Regex>,
    name: Regex,
}

impl Patterns {
    fn compile() -> Self {
        let m = |p: &str| Regex::new(p).expect("static regex");
        Self {
            py: vec![
                m(r"(?m)^(?:async\s+)?def\s+([A-Za-z]\w*)"),
                m(r"(?m)^class\s+([A-Za-z]\w*)"),
            ],
            js: vec![
                m(r"(?m)^export\s+(?:default\s+)?(?:async\s+)?(?:function\*?|class|const|let|var|interface|type|enum)\s+([A-Za-z_$][\w$]*)"),
                m(r"(?m)^export\s*\{([^}]*)\}"),
            ],
            go: vec![
                m(r"(?m)^func\s+(?:\([^)]*\)\s*)?([A-Z]\w*)"),
                m(r"(?m)^type\s+([A-Z]\w*)"),
            ],
            rs: vec![m(r"(?m)^pub\s+(?:async\s+)?(?:fn|struct|enum|trait|type)\s+(\w+)")],
            rb: vec![m(r"(?m)^\s*(?:def|class|module)\s+([A-Za-z][\w.]*)")],
            jvm: vec![m(r"(?m)^\s*(?:public\s+)?(?:static\s+)?(?:final\s+)?(?:class|interface|enum|record)\s+(\w+)")],
            name: m(r"^(?:type\s+)?(?:[\w$]+\s+as\s+)?([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)?)$"),
        }
    }

    fn for_lang(&self, lang: &str) -> &[Regex] {
        match lang {
            "py" => &self.py,
            "js" => &self.js,
            "go" => &self.go,
            "rs" => &self.rs,
            "rb" => &self.rb,
            "jvm" => &self.jvm,
            _ => &[],
        }
    }
}

fn names_in(file: &str, text: &str, patterns: &Patterns) -> Vec<String> {
    let Some(lang) = lang_for_ext(file) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for re in patterns.for_lang(lang) {
        for cap in re.captures_iter(text) {
            let Some(m) = cap.get(1) else {
                continue;
            };
            for part in m.as_str().split(',') {
                if let Some(ncap) = patterns.name.captures(part.trim())
                    && let Some(nm) = ncap.get(1)
                {
                    let val = nm.as_str();
                    if !val.starts_with('_') && !names.iter().any(|existing| existing == val) {
                        names.push(val.to_string());
                    }
                }
            }
        }
    }
    names
}

fn read_prefix_utf8(path: &Path) -> Option<String> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut file = fs::File::open(path).ok()?;
    let mut buf = vec![0u8; MAX_READ_BYTES];
    let n = file.read(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf[..n]).into_owned())
}

// shortcut: regex, não AST — ignora definições aninhadas ou dinâmicas; tree-sitter é o upgrade se precisar exatidão.
pub fn build_map(root: &Path) -> String {
    build_map_with_budget(root, budget())
}

pub fn build_map_with_budget(root: &Path, max_chars: usize) -> String {
    let src = Regex::new(r"\.(py|js|jsx|mjs|cjs|ts|tsx|go|rs|rb|java|kt|php|swift|cs)$").unwrap();
    let skip_dir = Regex::new(
        r"(^|/)(node_modules|\.git|dist|build|out|vendor|venv|\.venv|__pycache__|coverage|\.next|target|migrations|versions|fixtures|tests?|__tests__|spec)(/|$)",
    )
    .unwrap();
    let skip_file =
        Regex::new(r"(^|/)(test_[^/]*|[^/]*(_test|\.test|\.spec|\.gen|\.min|\.d)\.[a-z]+)$")
            .unwrap();
    let safe_path = Regex::new(r"^[\w.@+$()\[\]/-]+$").unwrap();
    let shared = Regex::new(r"(?i)(util|helper|lib|common|shared|service|component|hook|core|model|schema|api)").unwrap();
    let patterns = Patterns::compile();

    let mut files: Vec<String> = list_files(root, &skip_dir)
        .into_iter()
        .filter(|f| {
            safe_path.is_match(f)
                && src.is_match(f)
                && !skip_dir.is_match(f)
                && !skip_file.is_match(f)
        })
        .take(MAX_FILES)
        .collect();
    files.sort_by(|a, b| shared.is_match(b).cmp(&shared.is_match(a)).then_with(|| a.cmp(b)));

    let mut dirs: Vec<(String, Vec<Vec<String>>)> = Vec::new();
    let mut index_by_dir: BTreeMap<String, usize> = BTreeMap::new();

    for rel in files {
        let Some(text) = read_prefix_utf8(&root.join(&rel)) else {
            continue;
        };
        let names = names_in(&rel, &text, &patterns);
        if names.is_empty() {
            continue;
        }
        let dir = match Path::new(&rel).parent() {
            Some(p) if !p.as_os_str().is_empty() => p.to_string_lossy().replace('\\', "/"),
            _ => ".".to_string(),
        };
        if let Some(&idx) = index_by_dir.get(&dir) {
            dirs[idx].1.push(names);
        } else {
            index_by_dir.insert(dir.clone(), dirs.len());
            dirs.push((dir, vec![names]));
        }
    }

    let mut lines = Vec::new();
    let mut used = 0usize;
    let mut skipped = 0usize;

    for (dir, per_file) in dirs {
        let cap_per_file = if per_file.len() > 8 { 1 } else { 3 };
        let mut names = Vec::new();
        for list in per_file {
            for n in list.into_iter().take(cap_per_file) {
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
        let suffix = if names.len() > 30 { ", ..." } else { "" };
        let shown: Vec<&str> = names.iter().take(30).map(String::as_str).collect();
        let line = format!("{dir}/: {}{suffix}", shown.join(", "));
        if used + line.len() > max_chars {
            skipped += 1;
            continue;
        }
        used += line.len() + 1;
        lines.push(line);
    }

    if lines.is_empty() {
        return String::new();
    }
    let tail = if skipped > 0 {
        format!("\n({skipped} more folders not listed)")
    } else {
        String::new()
    };
    format!(
        "Codebase map (what already exists; reuse it, read a file only when you need its details):\n{}{tail}",
        lines.join("\n")
    )
}

pub fn run(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return Ok(());
    }
    let root = match args.first() {
        Some(p) => PathBuf::from(p),
        None => env::current_dir().map_err(|e| format!("falha ao obter diretório atual: {e}"))?,
    };
    let map = build_map(&root);
    if !map.is_empty() {
        println!("{map}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = env::temp_dir().join(format!(
                "musteltail-map-{label}-{}-{stamp}",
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

    #[test]
    fn walks_non_git_dir_prioritizes_shared_skips_tests_and_respects_budget() {
        let tmp = TempDir::new("walk");
        fs::create_dir_all(tmp.0.join("src/core")).unwrap();
        fs::create_dir_all(tmp.0.join("src/app")).unwrap();
        fs::create_dir_all(tmp.0.join("tests")).unwrap();
        fs::create_dir_all(tmp.0.join("target")).unwrap();

        fs::write(
            tmp.0.join("src/core/config.rs"),
            "pub fn load_config() {}\npub struct Config {}\n",
        )
        .unwrap();
        fs::write(tmp.0.join("src/app/main.rs"), "pub fn run_app() {}\n").unwrap();
        fs::write(tmp.0.join("tests/sample.rs"), "pub fn should_skip() {}\n").unwrap();
        fs::write(tmp.0.join("target/gen.rs"), "pub fn gen_skip() {}\n").unwrap();

        let map = build_map_with_budget(&tmp.0, 2000);
        assert!(map.contains("src/core/: load_config, Config"));
        assert!(map.contains("src/app/: run_app"));
        assert!(!map.contains("should_skip"));
        assert!(!map.contains("gen_skip"));
        assert!(map.find("src/core/").unwrap() < map.find("src/app/").unwrap());

        let tight = build_map_with_budget(&tmp.0, 35);
        assert!(tight.contains("src/core/"));
        assert!(tight.contains("more folders not listed"));
    }
}
