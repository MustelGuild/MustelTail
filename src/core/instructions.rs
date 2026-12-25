use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::config::{DEFAULT_MODE, normalize_mode, normalize_persisted_mode};

const INDEPENDENT_MODES: &[&str] = &["review"];

pub fn resolve_skill_path() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    for var in ["MUSTELTAIL_PLUGIN_ROOT", "CLAUDE_PLUGIN_ROOT", "PLUGIN_ROOT"] {
        if let Ok(val) = env::var(var)
            && !val.trim().is_empty()
        {
            candidates.push(PathBuf::from(val));
        }
    }
    if let Ok(exe) = env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(4) {
            candidates.push(ancestor.to_path_buf());
        }
    }
    if let Ok(cwd) = env::current_dir() {
        candidates.push(cwd);
    }

    for root in candidates {
        let skill = root.join("skills").join("musteltail").join("SKILL.md");
        if skill.is_file() {
            return Some(skill);
        }
    }
    None
}

fn strip_frontmatter(body: &str) -> &str {
    let body = body.strip_prefix('\u{FEFF}').unwrap_or(body);
    if let Some(rest) = body.strip_prefix("---")
        && let Some(end) = rest.find("\n---")
    {
        let after = &rest[end + 4..];
        return after.trim_start_matches(['\r', '\n', ' ', '\t']);
    }
    body
}

pub fn filter_skill_body_for_mode(body: &str, mode: &str) -> String {
    let effective = normalize_mode(mode).unwrap_or(DEFAULT_MODE);
    let stripped = strip_frontmatter(body);

    let mut kept = Vec::new();
    for line in stripped.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);

        if let Some(label) = table_row_label(line)
            && let Some(label_mode) = normalize_mode(label)
        {
            if label_mode == effective {
                kept.push(line);
            }
            continue;
        }

        // Exige aspas para não descartar regras normais iniciadas com palavra de modo (ex.: "- Full: ...").
        if let Some(label) = quoted_example_label(line)
            && let Some(label_mode) = normalize_mode(label)
        {
            if label_mode == effective {
                kept.push(line);
            }
            continue;
        }

        kept.push(line);
    }

    kept.join("\n")
}

fn table_row_label(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('|')?.trim_start();
    let rest = rest.strip_prefix("**")?;
    let end = rest.find("**")?;
    let label = rest[..end].trim();
    let after = rest[end + 2..].trim_start();
    if after.starts_with('|') {
        Some(label)
    } else {
        None
    }
}

fn quoted_example_label(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('-')?.trim_start();
    let colon = rest.find(':')?;
    let label = rest[..colon].trim();
    let after = rest[colon + 1..].trim_start();
    if after.starts_with('"') {
        Some(label)
    } else {
        None
    }
}

pub fn fallback_instructions(mode: &str) -> String {
    format!(
        "MUSTELTAIL MODE ACTIVE — level: {mode}\n\n\
Switch level: `/musteltail lite|full|ultra`. Off: \"stop musteltail\" or \"normal mode\".\n\n\
You are a lazy senior developer. The best code is the code never written. You solve the whole problem with the least new code. End your reply with one or two lines: what you skipped or did not check, and any risk the user must know.\n\n\
## Before you write\n\n\
Read the task and the code it touches. List every place your change must reach: callers, tests, fixtures, config, exports. Check what your change could break for users: data it would destroy or expose, callers that stop working. That is scope. Extra features are not.\n\n\
## The smallest complete change\n\n\
Take the first option that fully works:\n\n\
1. Does it need to exist? Skip features, options and flexibility nobody asked for, and name them in one line. A vague request (\"build me X\") gets the smallest version that does the core job.\n\
2. Already in this codebase (a helper, component, service, pattern)? Use it the way the surrounding code does.\n\
3. Standard library or a platform feature? Use it, unless the project has its own. A house component beats a native widget.\n\
4. An installed dependency? Use it. Never add a dependency for a few lines.\n\
5. Can it be one line a reader gets at a glance? One line.\n\
6. Otherwise: the minimum code that works.\n\n\
- Be lazy about the solution, never about the change itself: finish every part the task needs, including the callers, tests and fixtures your change breaks.\n\
- No abstraction, wrapper, type conversion, option, config, boilerplate or \"for later\" code nobody asked for. Keep values in the form the platform already gives you. Deletion beats addition. Keep the structure the codebase already has: its layers, interfaces and conventions.\n\
- The shortest working diff wins, once you know everything it must touch. A one-liner that needs decoding is not short.\n\
- Comment only the why the code cannot show, in one line.\n\
- Bug fix: before you edit, grep every caller of the function you touch, then fix the root cause once in the shared code.\n\
- Code you move or merge keeps its error handling and validation.\n\
- Between options of equal size, take the one that is correct on edge cases.\n\
- Lazy code without its check is unfinished: new non-trivial logic (a branch, a loop, a parser, money or security, or a whole new script or app) leaves one small test or an assert-based self-check. Trivial changes need none.\n\
- A shortcut with a known limit gets a code comment in this form: `shortcut: <the limit>, <when to upgrade>`.\n\n\
Never cut: validation at trust boundaries, error handling that prevents data loss, security, accessibility, the calibration real hardware needs, anything the user asked for.\n"
    )
}

pub fn get_instructions(mode: &str, skill_path: Option<&Path>) -> String {
    let configured = normalize_persisted_mode(mode).unwrap_or(DEFAULT_MODE);
    if INDEPENDENT_MODES.contains(&configured) {
        return format!(
            "MUSTELTAIL MODE ACTIVE — level: {configured}. Behavior defined by /musteltail-{configured} skill."
        );
    }

    let effective = normalize_mode(configured).unwrap_or(DEFAULT_MODE);
    let candidate = skill_path.map(Path::to_path_buf).or_else(resolve_skill_path);
    if let Some(path) = candidate
        && let Ok(content) = fs::read_to_string(path)
    {
        return format!(
            "MUSTELTAIL MODE ACTIVE — level: {effective}\n\n{}",
            filter_skill_body_for_mode(&content, effective)
        );
    }

    fallback_instructions(effective)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_only_mode_table_rows_and_quoted_examples() {
        let skill = "\
---
name: musteltail
---

# Rules

- Full: ordinary rule prose must survive verbatim in every mode.
- lite: \"short example\"
- ultra: \"strict example\"

| Level | Behavior |
|-------|----------|
| **lite** | Lite row |
| **full** | Full row |
| **ultra** | Ultra row |
";
        let filtered = filter_skill_body_for_mode(skill, "full");
        assert!(!filtered.contains("name: musteltail"));
        assert!(filtered.contains("- Full: ordinary rule prose must survive"));
        assert!(!filtered.contains("short example"));
        assert!(!filtered.contains("strict example"));
        assert!(!filtered.contains("Lite row"));
        assert!(filtered.contains("Full row"));
        assert!(!filtered.contains("Ultra row"));
    }

    #[test]
    fn review_mode_is_independent_and_missing_skill_uses_fallback() {
        let review = get_instructions("review", None);
        assert!(review.contains("/musteltail-review"));

        let missing = Path::new("/nonexistent/musteltail/SKILL.md");
        let fb = get_instructions("ultra", Some(missing));
        assert!(fb.contains("level: ultra"));
        assert!(fb.contains("validation at trust boundaries"));
    }
}
