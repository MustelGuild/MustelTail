use std::env;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

pub const DEFAULT_MODE: &str = "full";
pub const RUNTIME_MODES: &[&str] = &["off", "lite", "full", "ultra"];
pub const VALID_MODES: &[&str] = &["off", "lite", "full", "ultra", "review"];
pub const MAX_MODE_BYTES: u64 = 64;

#[derive(Debug)]
pub enum WriteConfigError {
    #[cfg_attr(not(unix), allow(dead_code))]
    HardLink(String),
    InvalidJson(String),
    Io(String),
}

impl fmt::Display for WriteConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteConfigError::HardLink(msg)
            | WriteConfigError::InvalidJson(msg)
            | WriteConfigError::Io(msg) => f.write_str(msg),
        }
    }
}

pub fn normalize_mode(mode: &str) -> Option<&'static str> {
    let lower = mode.trim().to_ascii_lowercase();
    RUNTIME_MODES.iter().copied().find(|&m| m == lower)
}

pub fn normalize_config_mode(mode: &str) -> Option<&'static str> {
    let lower = mode.trim().to_ascii_lowercase();
    VALID_MODES.iter().copied().find(|&m| m == lower)
}

pub fn normalize_persisted_mode(mode: &str) -> Option<&'static str> {
    normalize_mode(mode).or_else(|| normalize_config_mode(mode))
}

pub fn is_deactivation_command(text: &str) -> bool {
    let trimmed = text
        .trim()
        .to_ascii_lowercase()
        .trim_end_matches(|c: char| matches!(c, '.' | '!' | '?') || c.is_whitespace())
        .to_string();
    trimmed == "stop musteltail" || trimmed == "normal mode"
}

// Allowlist para evitar metacaracteres de shell ao exibir/embutir caminhos.
pub fn is_shell_safe(path: &str) -> bool {
    !path.is_empty()
        && path.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b' ' | b'_' | b'.' | b'-' | b':' | b'/' | b'\\' | b'~')
        })
}

pub fn home_dir() -> PathBuf {
    if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home);
    }
    if let Some(profile) = env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
        return PathBuf::from(profile);
    }
    PathBuf::from(".")
}

pub fn config_dir() -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("musteltail");
    }
    if cfg!(windows)
        && let Some(appdata) = env::var_os("APPDATA").filter(|v| !v.is_empty())
    {
        return PathBuf::from(appdata).join("musteltail");
    }
    home_dir().join(".config").join("musteltail")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.json")
}

pub fn claude_dir() -> PathBuf {
    if let Some(dir) = env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    home_dir().join(".claude")
}

pub fn opencode_dir() -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("opencode");
    }
    home_dir().join(".config").join("opencode")
}

pub fn default_mode() -> &'static str {
    if let Ok(env_val) = env::var("MUSTELTAIL_DEFAULT_MODE")
        && let Some(mode) = normalize_mode(&env_val)
    {
        return mode;
    }

    if let Ok(raw) = fs::read_to_string(config_path()) {
        let clean = raw.strip_prefix('\u{FEFF}').unwrap_or(&raw);
        if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(clean)
            && let Some(Value::String(m)) = map.get("defaultMode")
            && let Some(mode) = normalize_mode(m)
        {
            return mode;
        }
    }

    DEFAULT_MODE
}

#[cfg(all(any(target_os = "linux", target_os = "android"), target_arch = "aarch64"))]
const OPEN_NOFOLLOW_NONBLOCK: i32 = 0o100000 | 0o4000;
#[cfg(all(
    any(target_os = "linux", target_os = "android"),
    not(target_arch = "aarch64")
))]
const OPEN_NOFOLLOW_NONBLOCK: i32 = 0o400000 | 0o4000;
#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
const OPEN_NOFOLLOW_NONBLOCK: i32 = 0x0100 | 0x0004;

pub fn read_mode_flag(file: &Path) -> Option<&'static str> {
    let entry = fs::symlink_metadata(file).ok()?;
    if !entry.is_file() || entry.len() > MAX_MODE_BYTES {
        return None;
    }

    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(OPEN_NOFOLLOW_NONBLOCK);
    }

    let mut handle = opts.open(file).ok()?;
    let opened = handle.metadata().ok()?;
    if !opened.is_file() || opened.len() > MAX_MODE_BYTES {
        return None;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if entry.dev() != opened.dev() || entry.ino() != opened.ino() {
            return None;
        }
    }
    #[cfg(not(unix))]
    {
        let _ = entry;
    }

    let mut buf = vec![0u8; (MAX_MODE_BYTES + 1) as usize];
    let mut total = 0usize;
    loop {
        if total >= buf.len() {
            return None;
        }
        match handle.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
    if total as u64 > MAX_MODE_BYTES || total as u64 != opened.len() {
        return None;
    }
    let text = std::str::from_utf8(&buf[..total]).ok()?;
    normalize_persisted_mode(text)
}

fn unique_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{nanos}", std::process::id())
}

pub fn write_mode_flag(file: &Path, mode: &str) -> Result<(), String> {
    let parent = file
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|e| format!("falha ao criar diretório '{}': {e}", parent.display()))?;

    let name = file
        .file_name()
        .ok_or_else(|| format!("caminho de flag inválido: '{}'", file.display()))?
        .to_string_lossy();
    let temp = parent.join(format!(".{name}.{}.tmp", unique_suffix()));

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }

    let write_res = (|| -> Result<(), String> {
        let mut f = opts
            .open(&temp)
            .map_err(|e| format!("falha ao criar flag temporária: {e}"))?;
        f.write_all(mode.as_bytes())
            .map_err(|e| format!("falha ao gravar flag temporária: {e}"))?;
        f.sync_all().ok();
        drop(f);
        fs::rename(&temp, file).map_err(|e| format!("falha ao publicar flag: {e}"))
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&temp);
    }
    write_res
}

fn resolve_write_target(file: &Path) -> Result<PathBuf, WriteConfigError> {
    if let Ok(real) = fs::canonicalize(file) {
        return Ok(real);
    }

    let mut current = file.to_path_buf();
    for _ in 0..40 {
        match fs::read_link(&current) {
            Ok(target) => {
                current = if target.is_absolute() {
                    target
                } else {
                    current
                        .parent()
                        .unwrap_or_else(|| Path::new("."))
                        .join(target)
                };
                if let Ok(real) = fs::canonicalize(&current) {
                    return Ok(real);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let parent = current
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or_else(|| Path::new("."));
                let leaf = current.file_name().ok_or_else(|| {
                    WriteConfigError::Io("caminho de configuração inválido".to_string())
                })?;
                let real_parent = fs::canonicalize(parent).map_err(|err| {
                    WriteConfigError::Io(format!("falha ao resolver diretório pai: {err}"))
                })?;
                return Ok(real_parent.join(leaf));
            }
            Err(e) if e.kind() == std::io::ErrorKind::InvalidInput => {
                return Ok(current);
            }
            Err(e) => {
                return Err(WriteConfigError::Io(format!(
                    "falha ao resolver link de configuração: {e}"
                )));
            }
        }
    }
    Err(WriteConfigError::Io(
        "excesso de links simbólicos ao resolver config.json".to_string(),
    ))
}

fn check_replaceable(file: &Path) -> Result<Option<fs::Metadata>, WriteConfigError> {
    let meta = match fs::metadata(file) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(WriteConfigError::Io(format!(
                "falha ao inspecionar config.json: {e}"
            )));
        }
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if meta.is_file() && meta.nlink() > 1 {
            return Err(WriteConfigError::HardLink(
                "Não foi possível salvar defaultMode porque config.json possui múltiplos hard links."
                    .to_string(),
            ));
        }
    }
    Ok(Some(meta))
}

#[cfg(unix)]
fn stage_existing_config(
    source: &Path,
    staged: &Path,
    prior: &fs::Metadata,
) -> Result<(), WriteConfigError> {
    use std::os::unix::fs::MetadataExt;
    let cp = if Path::new("/bin/cp").exists() {
        "/bin/cp"
    } else {
        "cp"
    };
    let status = Command::new(cp)
        .args(["-p", "--"])
        .arg(source)
        .arg(staged)
        .status()
        .map_err(|e| WriteConfigError::Io(format!("falha ao preservar permissões: {e}")))?;
    if !status.success() {
        return Err(WriteConfigError::Io(
            "falha ao copiar permissões/ACLs de config.json".to_string(),
        ));
    }
    let copied = fs::metadata(staged)
        .map_err(|e| WriteConfigError::Io(format!("falha ao inspecionar cópia: {e}")))?;
    if copied.uid() != prior.uid() || copied.gid() != prior.gid() || copied.mode() != prior.mode() {
        return Err(WriteConfigError::Io(
            "não foi possível preservar dono ou permissões de config.json".to_string(),
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn stage_existing_config(
    source: &Path,
    staged: &Path,
    _prior: &fs::Metadata,
) -> Result<(), WriteConfigError> {
    File::options()
        .write(true)
        .create_new(true)
        .open(staged)
        .map_err(|e| WriteConfigError::Io(format!("falha ao criar arquivo temporário: {e}")))?;
    let script = [
        "$ErrorActionPreference = 'Stop'",
        "$sections = [Security.AccessControl.AccessControlSections]'Owner,Group,Access'",
        "$stage = $env:MUSTELTAIL_CONFIG_STAGE",
        "$expected = [IO.File]::GetAccessControl($env:MUSTELTAIL_CONFIG_SOURCE, $sections).GetSecurityDescriptorSddlForm($sections)",
        "$copy = [IO.File]::GetAccessControl($stage, $sections)",
        "if ($copy.GetSecurityDescriptorSddlForm($sections) -cne $expected) {",
        "  $copy.SetSecurityDescriptorSddlForm($expected, $sections)",
        "  [IO.File]::SetAccessControl($stage, $copy)",
        "  if ([IO.File]::GetAccessControl($stage, $sections).GetSecurityDescriptorSddlForm($sections) -cne $expected) { throw 'ACL mismatch' }",
        "}",
    ]
    .join("\n");
    let root = env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let ps = Path::new(&root)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    fn strip_verbatim(path: &Path) -> String {
        let s = path.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{rest}")
        } else if let Some(rest) = s.strip_prefix(r"\\?\") {
            rest.to_string()
        } else {
            s.into_owned()
        }
    }
    let status = Command::new(ps)
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("MUSTELTAIL_CONFIG_SOURCE", strip_verbatim(source))
        .env("MUSTELTAIL_CONFIG_STAGE", strip_verbatim(staged))
        .status()
        .map_err(|e| WriteConfigError::Io(format!("falha ao executar PowerShell: {e}")))?;
    if !status.success() {
        return Err(WriteConfigError::Io(
            "não foi possível preservar ACLs de config.json".to_string(),
        ));
    }
    Ok(())
}

pub fn write_default_mode(mode: &str) -> Result<Option<&'static str>, WriteConfigError> {
    write_default_mode_at(&config_path(), mode)
}

pub fn write_default_mode_at(
    cfg_path: &Path,
    mode: &str,
) -> Result<Option<&'static str>, WriteConfigError> {
    let Some(normalized) = normalize_mode(mode) else {
        return Ok(None);
    };

    let parent = cfg_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|e| WriteConfigError::Io(format!("falha ao criar diretório de config: {e}")))?;

    let target = resolve_write_target(cfg_path)?;
    let existing = check_replaceable(&target)?;

    let mut map: Map<String, Value> = match fs::read(&target) {
        Ok(bytes) => {
            // Mensagem fixa para nunca vazar valores privados de config.json em logs de hook.
            let text = String::from_utf8(bytes).map_err(|_| {
                WriteConfigError::InvalidJson(
                    "config.json deve conter um objeto JSON válido codificado em UTF-8.".to_string(),
                )
            })?;
            let clean = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
            match serde_json::from_str::<Value>(clean) {
                Ok(Value::Object(obj)) => obj,
                _ => {
                    return Err(WriteConfigError::InvalidJson(
                        "config.json deve conter um objeto JSON válido codificado em UTF-8."
                            .to_string(),
                    ));
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => {
            return Err(WriteConfigError::Io(format!(
                "falha ao ler config.json: {e}"
            )));
        }
    };

    map.insert(
        "defaultMode".to_string(),
        Value::String(normalized.to_string()),
    );
    let serialized = serde_json::to_string_pretty(&Value::Object(map))
        .map_err(|e| WriteConfigError::Io(format!("falha ao serializar JSON: {e}")))?;

    if existing.is_some() {
        OpenOptions::new()
            .write(true)
            .open(&target)
            .map_err(|e| WriteConfigError::Io(format!("config.json sem permissão de escrita: {e}")))?;
    }

    let target_parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let stage_dir = target_parent.join(format!(".musteltail-config-{}", unique_suffix()));
    fs::create_dir(&stage_dir)
        .map_err(|e| WriteConfigError::Io(format!("falha ao criar diretório temporário: {e}")))?;
    let stage_file = stage_dir.join("config.json");

    let result = (|| -> Result<(), WriteConfigError> {
        if let Some(ref prior) = existing {
            stage_existing_config(&target, &stage_file, prior)?;
            let mut f = File::create(&stage_file)
                .map_err(|e| WriteConfigError::Io(format!("falha ao gravar estágio: {e}")))?;
            f.write_all(serialized.as_bytes())
                .map_err(|e| WriteConfigError::Io(format!("falha ao gravar estágio: {e}")))?;
            f.sync_all().ok();
        } else {
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&stage_file)
                .map_err(|e| WriteConfigError::Io(format!("falha ao criar estágio: {e}")))?;
            f.write_all(serialized.as_bytes())
                .map_err(|e| WriteConfigError::Io(format!("falha ao gravar estágio: {e}")))?;
            f.sync_all().ok();
        }

        check_replaceable(&target)?;
        fs::rename(&stage_file, &target)
            .map_err(|e| WriteConfigError::Io(format!("falha ao substituir config.json: {e}")))
    })();

    if result.is_err() {
        let _ = fs::remove_file(&stage_file);
    }
    let _ = fs::remove_dir(&stage_dir);

    result.map(|()| Some(normalized))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let path = env::temp_dir().join(format!("musteltail-cfg-{label}-{}", unique_suffix()));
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
    fn normalizes_modes_and_commands() {
        assert_eq!(normalize_mode("  ULTRA "), Some("ultra"));
        assert_eq!(normalize_mode("review"), None);
        assert_eq!(normalize_config_mode("REVIEW"), Some("review"));
        assert!(is_deactivation_command("Stop MustelTail!"));
        assert!(is_deactivation_command("normal mode."));
        assert!(!is_deactivation_command("add a normal mode toggle"));
        assert!(is_shell_safe("/home/user/.cargo/bin/musteltail"));
        assert!(!is_shell_safe("/tmp/$(evil)"));
    }

    #[test]
    fn read_mode_flag_rejects_oversized_and_symlink() {
        let tmp = TempDir::new("flag");
        let good = tmp.0.join(".musteltail-active");
        write_mode_flag(&good, "ultra").unwrap();
        assert_eq!(read_mode_flag(&good), Some("ultra"));

        let huge = tmp.0.join(".huge");
        fs::write(&huge, "a".repeat(100)).unwrap();
        assert_eq!(read_mode_flag(&huge), None);

        #[cfg(unix)]
        {
            let link = tmp.0.join(".link");
            std::os::unix::fs::symlink(&good, &link).unwrap();
            assert_eq!(read_mode_flag(&link), None);
        }
    }

    #[test]
    fn write_default_mode_preserves_unknown_keys_and_permissions() {
        let tmp = TempDir::new("atomic");
        let cfg = tmp.0.join("config.json");
        fs::write(&cfg, "\u{FEFF}{\"defaultMode\":\"lite\",\"customSetting\":42}\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&cfg).unwrap().permissions();
            perms.set_mode(0o600);
            fs::set_permissions(&cfg, perms).unwrap();
        }

        assert_eq!(write_default_mode_at(&cfg, "review").unwrap(), None);
        assert_eq!(write_default_mode_at(&cfg, "ultra").unwrap(), Some("ultra"));

        let parsed: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(parsed["defaultMode"], "ultra");
        assert_eq!(parsed["customSetting"], 42);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&cfg).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn write_default_mode_rejects_invalid_json_and_hardlinks() {
        let tmp = TempDir::new("reject");
        let bad = tmp.0.join("bad.json");
        fs::write(&bad, "{secret-token-not-json").unwrap();
        let err = write_default_mode_at(&bad, "lite").unwrap_err();
        assert!(matches!(err, WriteConfigError::InvalidJson(_)));
        assert!(!err.to_string().contains("secret-token"));
        assert_eq!(fs::read_to_string(&bad).unwrap(), "{secret-token-not-json");

        #[cfg(unix)]
        {
            let target = tmp.0.join("orig.json");
            let linked = tmp.0.join("hardlink.json");
            fs::write(&target, "{\"defaultMode\":\"full\"}").unwrap();
            fs::hard_link(&target, &linked).unwrap();
            let err = write_default_mode_at(&target, "ultra").unwrap_err();
            assert!(matches!(err, WriteConfigError::HardLink(_)));
        }
    }
}
