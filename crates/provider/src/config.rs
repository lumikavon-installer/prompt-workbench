//! The only credential persistence boundary. No Debug/Serialize on credential-bearing types.
//! YAML values are round-tripped (comments/formatting are not retained). No backups are made.
//! Legacy keyring entries are intentionally left untouched: users must re-enter their key.
use crate::{err, Result, Settings};
use fs2::FileExt;
use serde_yaml::{Mapping, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_CONFIG: u64 = 1024 * 1024;
#[cfg(test)]
type AfterStagingHook = Box<dyn FnOnce(&Path, Option<&Path>)>;
pub(crate) struct Document {
    pub settings: Settings,
    pub key: String,
    root: Value,
    flat: bool,
    original: Option<Vec<u8>>,
    #[cfg(test)]
    after_staging: std::cell::RefCell<Option<AfterStagingHook>>,
}
fn invalid() -> crate::ProviderError {
    err(
        "INVALID_SETTINGS",
        "AI configuration must be valid YAML with string base_url, api_key and model fields",
    )
}
fn storage() -> crate::ProviderError {
    err("STORAGE_ERROR", "Cannot access AI configuration safely")
}
pub(crate) fn default_path() -> Result<PathBuf> {
    directories::UserDirs::new()
        .map(|u| u.home_dir().join(".config").join("ai.yml"))
        .ok_or_else(|| err("STORAGE_ERROR", "No user home directory available"))
}
fn safe_path(path: &Path) -> Result<()> {
    for ancestor in path.ancestors() {
        if ancestor.as_os_str().is_empty() {
            continue;
        }
        match fs::symlink_metadata(ancestor) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(err(
                    "UNSAFE_PATH",
                    "AI configuration paths must not be symbolic links",
                ))
            }
            Ok(_) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Err(storage()),
        }
    }
    Ok(())
}
fn read_bytes(path: &Path) -> Result<Option<Vec<u8>>> {
    safe_path(path)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = match options.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(storage()),
    };
    let meta = file.metadata().map_err(|_| storage())?;
    if !meta.is_file() || meta.len() > MAX_CONFIG {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    file.take(MAX_CONFIG + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| storage())?;
    if bytes.len() as u64 > MAX_CONFIG {
        return Err(invalid());
    }
    Ok(Some(bytes))
}
fn section(root: &Value, flat: bool) -> Result<&Mapping> {
    if flat {
        root.as_mapping().ok_or_else(invalid)
    } else {
        root.get("ai")
            .and_then(|v| v.get("openai"))
            .and_then(Value::as_mapping)
            .ok_or_else(invalid)
    }
}
impl Document {
    pub fn load(path: &Path) -> Result<Self> {
        let original = read_bytes(path)?;
        let mut root: Value = match &original {
            Some(bytes) => serde_yaml::from_slice(bytes).map_err(|_| invalid())?,
            None => serde_yaml::from_str("ai:\n  openai: {}\n").map_err(|_| invalid())?,
        };
        let mapping = root.as_mapping().ok_or_else(invalid)?;
        // ai always takes precedence; reject malformed nested shapes rather than clobbering.
        let flat = !mapping.contains_key(Value::String("ai".into()))
            && ["base_url", "api_key", "model"]
                .iter()
                .any(|k| mapping.contains_key(Value::String((*k).into())));
        if !flat {
            let root_map = root.as_mapping_mut().ok_or_else(invalid)?;
            let ai = root_map
                .entry(Value::String("ai".into()))
                .or_insert_with(|| Value::Mapping(Mapping::new()));
            let ai_map = ai.as_mapping_mut().ok_or_else(invalid)?;
            let openai = ai_map
                .entry(Value::String("openai".into()))
                .or_insert_with(|| Value::Mapping(Mapping::new()));
            if !openai.is_mapping() {
                return Err(invalid());
            }
        }
        let fields = section(&root, flat)?;
        let defaults = Settings::default();
        let field = |name: &str, fallback: &str| -> Result<String> {
            match fields.get(Value::String(name.into())) {
                Some(Value::String(s)) => Ok(s.clone()),
                None => Ok(fallback.into()),
                _ => Err(invalid()),
            }
        };
        let mut settings = defaults.clone();
        settings.base_url = field("base_url", &defaults.base_url)?
            .trim()
            .trim_end_matches('/')
            .into();
        settings.model = field("model", &defaults.model)?;
        let key = field("api_key", "")?;
        crate::validate_settings(&settings).map_err(|_| invalid())?;
        validate_key(&key).map_err(|_| invalid())?;
        Ok(Self {
            settings,
            key,
            root,
            flat,
            original,
            #[cfg(test)]
            after_staging: std::cell::RefCell::new(None),
        })
    }
    pub fn bytes(&mut self) -> Result<Vec<u8>> {
        let fields = if self.flat {
            self.root.as_mapping_mut().ok_or_else(invalid)?
        } else {
            self.root
                .get_mut("ai")
                .and_then(|v| v.get_mut("openai"))
                .and_then(Value::as_mapping_mut)
                .ok_or_else(invalid)?
        };
        for (name, value) in [
            ("base_url", &self.settings.base_url),
            ("api_key", &self.key),
            ("model", &self.settings.model),
        ] {
            fields.insert(Value::String(name.into()), Value::String(value.clone()));
        }
        let bytes = serde_yaml::to_string(&self.root)
            .map(String::into_bytes)
            .map_err(|_| storage())?;
        if bytes.len() as u64 > MAX_CONFIG {
            return Err(err(
                "INVALID_SETTINGS",
                "AI configuration exceeds the size limit",
            ));
        }
        Ok(bytes)
    }
    #[cfg(test)]
    pub(super) fn set_after_staging_hook(
        &mut self,
        hook: impl FnOnce(&Path, Option<&Path>) + 'static,
    ) {
        *self.after_staging.get_mut() = Some(Box::new(hook));
    }
    #[cfg(test)]
    fn after_staging(&self, path: &Path, staged: Option<&Path>) {
        if let Some(hook) = self.after_staging.borrow_mut().take() {
            hook(path, staged);
        }
    }
    pub fn persist(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        let staged = stage_write(path, bytes)?;
        #[cfg(test)]
        self.after_staging(path, Some(staged.path()));
        // Stage and sync first, then compare immediately before replacement. The fs2 lock
        // serializes cooperating writers only: compare -> rename is not an atomic CAS
        // against arbitrary external editors. The same limitation applies to rollback.
        if read_bytes(path)? != self.original {
            return Err(err(
                "CONFIG_CONFLICT",
                "AI configuration changed externally; reload and retry",
            ));
        }
        replace(path, staged)
    }
    pub fn restore(&self, path: &Path, written: &[u8]) -> Result<()> {
        let staged = self
            .original
            .as_deref()
            .map(|bytes| stage_write(path, bytes))
            .transpose()?;
        #[cfg(test)]
        self.after_staging(path, staged.as_ref().map(|tmp| tmp.path()));
        // For an originally absent file, compare immediately before removal instead.
        if read_bytes(path)?.as_deref() != Some(written) {
            return Err(err(
                "CONFIG_RECOVERY_REQUIRED",
                "AI configuration changed during rollback; review configuration before retrying",
            ));
        }
        match staged {
            Some(tmp) => replace(path, tmp),
            None => fs::remove_file(path).map_err(|_| storage()),
        }
    }
}
pub(crate) fn validate_key(key: &str) -> Result<()> {
    if key.len() > 8192 || key.chars().any(char::is_control) {
        return Err(err("INVALID_INPUT", "API key is malformed"));
    }
    Ok(())
}

/// AI Config Manager consumes this durable marker when automatic AI sync is enabled.
pub(crate) fn mark_manager_dirty(path: &Path) -> Result<()> {
    let mut marker = path.as_os_str().to_os_string();
    marker.push(".dirty");
    let marker = PathBuf::from(marker);
    let staged = stage_write(&marker, b"1")?;
    replace(&marker, staged)
}

pub(crate) fn lock(path: &Path) -> Result<File> {
    safe_path(path)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(storage)?;
    if !parent.exists() {
        fs::create_dir_all(parent).map_err(|_| storage())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
                .map_err(|_| storage())?;
        }
    }
    let lock_path = path.with_extension("yml.lock");
    safe_path(&lock_path)?;
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(lock_path).map_err(|_| storage())?;
    if !file.metadata().map_err(|_| storage())?.is_file() {
        return Err(storage());
    }
    file.lock_exclusive().map_err(|_| storage())?;
    Ok(file)
}
fn stage_write(path: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile> {
    safe_path(path)?;
    // tempfile is 0600 on Unix. On Windows the new file inherits the config directory's
    // ACL (the default path is inside the current user's profile); no permissive ACL is set.
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or_else(storage)?)
        .map_err(|_| storage())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tmp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|_| storage())?;
    }
    tmp.write_all(bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| storage())?;
    Ok(tmp)
}
fn replace(path: &Path, staged: tempfile::NamedTempFile) -> Result<()> {
    staged.persist(path).map_err(|_| storage())?;
    #[cfg(unix)]
    {
        // Rename is the commit point; directory sync is best-effort (some filesystems reject it).
        if let Ok(dir) = File::open(path.parent().ok_or_else(storage)?) {
            let _ = dir.sync_all();
        }
    }
    Ok(())
}
