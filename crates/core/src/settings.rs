//! Shared SQLite preferences. AI endpoints and credentials never belong here.
use crate::{err, Engine, Result};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AppSettings {
    pub locale: String,
    pub global_shortcut: String,
    pub auto_start: bool,
    pub silent_start: bool,
    #[serde(default = "default_close_to_tray")]
    pub close_to_tray: bool,
    pub image_model: String,
    pub timeout_ms: u64,
    pub max_retries: u32,
}
fn default_close_to_tray() -> bool {
    true
}
impl Default for AppSettings {
    fn default() -> Self {
        Self {
            locale: "zh-CN".into(),
            global_shortcut: "Alt+Shift+P".into(),
            auto_start: false,
            silent_start: false,
            close_to_tray: true,
            image_model: "gpt-image-1".into(),
            timeout_ms: 60_000,
            max_retries: 1,
        }
    }
}
impl AppSettings {
    pub fn patched(&self, patch: &Value) -> Result<Self> {
        let object = patch
            .as_object()
            .ok_or_else(|| err("validation", "Settings must be an object"))?;
        let mut value = serde_json::to_value(self)?;
        for (key, val) in object {
            value[key] = val.clone();
        }
        // Deliberately withhold deserializer diagnostics: unknown input may contain secrets.
        let settings: Self = serde_json::from_value(value)
            .map_err(|_| err("validation", "Invalid or unknown setting fields/types"))?;
        settings.validate()?;
        Ok(settings)
    }
    fn validate(&self) -> Result<()> {
        if !["zh-CN", "en"].contains(&self.locale.as_str()) {
            return Err(err("validation", "locale must be zh-CN or en"));
        }
        if self.global_shortcut.trim().is_empty()
            || self.global_shortcut.len() > 128
            || self.global_shortcut.chars().any(char::is_control)
        {
            return Err(err(
                "validation",
                "globalShortcut must contain 1–128 printable bytes",
            ));
        }
        if self.image_model.trim().is_empty()
            || self.image_model.len() > 256
            || self.image_model.chars().any(char::is_control)
        {
            return Err(err(
                "validation",
                "imageModel must contain 1–256 printable bytes",
            ));
        }
        if !(1000..=180_000).contains(&self.timeout_ms) || self.max_retries > 2 {
            return Err(err(
                "validation",
                "timeoutMs must be 1000–180000 and maxRetries 0–2",
            ));
        }
        Ok(())
    }
}
pub(crate) fn get(db: &Connection) -> Result<AppSettings> {
    let raw: Option<String> = db
        .query_row("SELECT data FROM app_settings WHERE id=1", [], |r| r.get(0))
        .optional()?;
    let settings = match raw {
        Some(raw) => serde_json::from_str::<AppSettings>(&raw)
            .map_err(|_| err("invalid_settings", "Stored app settings are invalid"))?,
        None => AppSettings::default(),
    };
    settings.validate()?;
    Ok(settings)
}
pub(crate) fn set(db: &mut Connection, patch: &Value) -> Result<AppSettings> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let settings = get(&tx)?.patched(patch)?;
    save(&tx, &settings)?;
    tx.commit()?;
    Ok(settings)
}
fn save(db: &Connection, settings: &AppSettings) -> Result<()> {
    db.execute("INSERT INTO app_settings(id,data) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET data=excluded.data", [serde_json::to_string(settings)?])?;
    Ok(())
}
impl Engine {
    pub fn portable_settings(&self) -> ai_config_sync::Result<Value> {
        let settings = self.settings().map_err(|_| "SYNC_CONFIG".to_string())?;
        portable(&settings)
    }
    pub fn apply_portable_settings(
        &self,
        value: Value,
        expected: &str,
    ) -> ai_config_sync::Result<Value> {
        let keys = [
            "locale",
            "silentStart",
            "closeToTray",
            "imageModel",
            "timeoutMs",
            "maxRetries",
        ];
        value
            .as_object()
            .filter(|v| v.len() == keys.len() && v.keys().all(|k| keys.contains(&k.as_str())))
            .ok_or("SYNC_CONFIG")?;
        let mut db = self.db.lock().map_err(|_| "SYNC_CONFIG".to_string())?;
        let mut apply = || -> Result<Value> {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let current = get(&tx)?;
            // Comparison and commit share the ordinary settings SQLite write lock.
            if ai_config_sync::digest(
                &portable(&current).map_err(|_| err("SYNC_CONFIG", "SYNC_CONFIG"))?,
            )
            .map_err(|_| err("SYNC_CONFIG", "SYNC_CONFIG"))?
                != expected
            {
                return Err(err("SYNC_LOCAL_CHANGED", "SYNC_LOCAL_CHANGED"));
            }
            let updated = current.patched(&value)?;
            save(&tx, &updated)?;
            tx.commit()?;
            Ok(serde_json::to_value(updated)?)
        };
        apply().map_err(|e| {
            if e.code == "SYNC_LOCAL_CHANGED" {
                "SYNC_LOCAL_CHANGED"
            } else {
                "SYNC_CONFIG"
            }
            .into()
        })
    }
    pub fn settings(&self) -> Result<AppSettings> {
        let db = self
            .db
            .lock()
            .map_err(|_| err("internal", "Database lock unavailable"))?;
        get(&db)
    }
    /// Holds the SQLite write transaction while an atomic config replacement is prepared.
    /// The caller must restore its external file if SQLite commit subsequently fails.
    pub fn update_settings_with(
        &self,
        patch: &Value,
        persist: impl FnOnce() -> Result<()>,
    ) -> Result<AppSettings> {
        let mut db = self
            .db
            .lock()
            .map_err(|_| err("internal", "Database lock unavailable"))?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let settings = get(&tx)?.patched(patch)?;
        save(&tx, &settings)?;
        persist()?;
        tx.commit()?;
        Ok(settings)
    }
    /// Import only allowlisted non-AI preferences once; never copy endpoint, model or key.
    /// Legacy OS-keyring secrets are intentionally not accessed or migrated.
    pub fn migrate_legacy_settings(&self, path: &Path) -> Result<()> {
        let mut db = self
            .db
            .lock()
            .map_err(|_| err("internal", "Database lock unavailable"))?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let done: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM settings_migrations WHERE name='provider-json')",
            [],
            |r| r.get(0),
        )?;
        if done {
            return Ok(());
        }
        let mut patch = serde_json::Map::new();
        // Legacy corruption does not prevent offline startup and is never overwritten.
        if let Ok(meta) = std::fs::symlink_metadata(path) {
            if meta.is_file() && !meta.file_type().is_symlink() && meta.len() <= 65536 {
                if let Ok(bytes) = std::fs::read(path) {
                    if let Ok(Value::Object(old)) = serde_json::from_slice::<Value>(&bytes) {
                        for key in [
                            "locale",
                            "globalShortcut",
                            "autoStart",
                            "silentStart",
                            "imageModel",
                            "timeoutMs",
                            "maxRetries",
                        ] {
                            if let Some(value) = old.get(key) {
                                let candidate = serde_json::json!({key: value});
                                if AppSettings::default().patched(&candidate).is_ok() {
                                    patch.insert(key.into(), value.clone());
                                }
                            }
                        }
                    }
                }
            }
        }
        // Existing SQLite values always win, including explicit defaults.
        let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM app_settings)", [], |r| {
            r.get(0)
        })?;
        if !exists && !patch.is_empty() {
            save(&tx, &AppSettings::default().patched(&Value::Object(patch))?)?;
        }
        tx.execute(
            "INSERT INTO settings_migrations(name) VALUES(?1)",
            params!["provider-json"],
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn portable(settings: &AppSettings) -> ai_config_sync::Result<Value> {
    let all = serde_json::to_value(settings).map_err(|_| "SYNC_CONFIG".to_string())?;
    Ok(Value::Object(
        [
            "locale",
            "silentStart",
            "closeToTray",
            "imageModel",
            "timeoutMs",
            "maxRetries",
        ]
        .into_iter()
        .map(|k| (k.into(), all[k].clone()))
        .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn sync_cas_and_local_preferences_are_preserved() {
        let e = Engine::open(":memory:").unwrap();
        e.dispatch(
            "settings.set",
            json!({"autoStart":true,"globalShortcut":"Alt+Q"}),
        )
        .unwrap();
        let mut value = e.portable_settings().unwrap();
        assert_eq!(value.as_object().unwrap().len(), 6);
        let digest = ai_config_sync::digest(&value).unwrap();
        value["locale"] = json!("en");
        value["timeoutMs"] = json!(10000);
        e.apply_portable_settings(value.clone(), &digest).unwrap();
        let saved = e.settings().unwrap();
        assert!(saved.auto_start);
        assert_eq!(saved.global_shortcut, "Alt+Q");
        assert_eq!(saved.timeout_ms, 10000);
        assert_eq!(
            e.apply_portable_settings(value.clone(), &digest)
                .unwrap_err(),
            "SYNC_LOCAL_CHANGED"
        );
        let fresh = ai_config_sync::digest(&value).unwrap();
        value["maxRetries"] = json!(3);
        assert_eq!(
            e.apply_portable_settings(value, &fresh).unwrap_err(),
            "SYNC_CONFIG"
        );
        assert_eq!(e.settings().unwrap(), saved);
        let mut value = e.portable_settings().unwrap();
        value["autoStart"] = json!(false);
        assert_eq!(
            e.apply_portable_settings(value, &fresh).unwrap_err(),
            "SYNC_CONFIG"
        );
    }
    #[test]
    fn defaults_partial_updates_validation_and_rollback() {
        let e = Engine::open(":memory:").unwrap();
        assert_eq!(
            e.dispatch("settings.get", json!({})).unwrap(),
            json!(AppSettings::default())
        );
        let changed = e
            .dispatch("settings.set", json!({"locale":"en","autoStart":true}))
            .unwrap();
        assert_eq!(changed["locale"], "en");
        assert_eq!(changed["timeoutMs"], 60000);
        for bad in [
            json!({"locale":"fr"}),
            json!({"autoStart":1}),
            json!({"silentStart":null}),
            json!({"closeToTray":null}),
            json!({"globalShortcut":" "}),
            json!({"globalShortcut":"a".repeat(129)}),
            json!({"imageModel":""}),
            json!({"timeoutMs":999}),
            json!({"maxRetries":3}),
            json!({"apiKey":"never-store"}),
        ] {
            assert!(e.dispatch("settings.set", bad).is_err());
            assert_eq!(e.dispatch("settings.get", json!({})).unwrap(), changed);
        }
        assert!(e
            .update_settings_with(&json!({"locale":"zh-CN"}), || Err(err("test", "fail")))
            .is_err());
        assert_eq!(e.dispatch("settings.get", json!({})).unwrap(), changed);
    }
    #[test]
    fn existing_settings_default_to_tray_and_persist_close_preference() {
        let e = Engine::open(":memory:").unwrap();
        let mut legacy = serde_json::to_value(AppSettings::default()).unwrap();
        legacy.as_object_mut().unwrap().remove("closeToTray");
        {
            let db = e.db.lock().unwrap();
            db.execute(
                "INSERT INTO app_settings(id,data) VALUES(1,?1)",
                [legacy.to_string()],
            )
            .unwrap();
        }
        assert!(e.settings().unwrap().close_to_tray);
        e.dispatch("settings.set", json!({"closeToTray":false}))
            .unwrap();
        assert!(!e.settings().unwrap().close_to_tray);
        e.dispatch("settings.set", json!({"locale":"en"})).unwrap();
        assert!(!e.settings().unwrap().close_to_tray);
    }
    #[test]
    fn migrates_v3_schema_without_changing_prompts() {
        let mut db = Connection::open_in_memory().unwrap();
        crate::schema::initialize(&mut db).unwrap();
        db.execute_batch(crate::schema::REMOVE_ORDER_COLUMNS)
            .unwrap();
        db.execute_batch(
            "DROP TABLE app_settings; DROP TABLE settings_migrations; PRAGMA user_version=3;",
        )
        .unwrap();
        crate::schema::initialize(&mut db).unwrap();
        assert_eq!(get(&db).unwrap(), AppSettings::default());
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            5
        );
        crate::schema::initialize(&mut db).unwrap();
    }
}
