use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::config::{DEFAULT_MODE, normalize_mode, normalize_persisted_mode};

const INDEPENDENT_MODES: &[&str] = &["review"];
const BUNDLED_SKILL: &str = include_str!("../../skills/musteltail/SKILL.md");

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
    let effective = normalize_mode(mode).unwrap_or(DEFAULT_MODE);
    format!(
        "MUSTELTAIL MODE ACTIVE — level: {effective}\n\n{}",
        filter_skill_body_for_mode(BUNDLED_SKILL, effective)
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
        assert!(fb.contains("Also question the request"));
        assert!(!fb.contains("Build what was asked"));
        assert!(!fb.contains("name: musteltail"));
    }
}
