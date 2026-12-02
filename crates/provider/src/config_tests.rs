use super::*;
use std::fs;

fn fixture() -> (tempfile::TempDir, Provider) {
    let dir = tempfile::tempdir().unwrap();
    let provider = Provider::with_config_path(dir.path(), dir.path().join("ai.yml")).unwrap();
    (dir, provider)
}
fn get(p: &Provider) -> Value {
    p.dispatch("provider.get", json!({})).unwrap()
}
fn yaml(path: &Path) -> serde_yaml::Value {
    serde_yaml::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[test]
fn ai_saves_leave_a_manager_sync_marker_even_when_manager_is_offline() {
    let (dir, provider) = fixture();
    let marker = dir.path().join("ai.yml.dirty");
    provider
        .dispatch("provider.set", json!({"timeoutMs":7000}))
        .unwrap();
    assert!(!marker.exists());
    let result = provider
        .dispatch("provider.set", json!({"model":"example"}))
        .unwrap();
    assert_eq!(fs::read(marker).unwrap(), b"1");
    assert!(result.get("syncNotificationError").is_none());
}

#[cfg(unix)]
#[test]
fn marker_failure_reports_that_the_configuration_was_saved() {
    let (dir, provider) = fixture();
    std::os::unix::fs::symlink(
        dir.path().join("elsewhere"),
        dir.path().join("ai.yml.dirty"),
    )
    .unwrap();
    let result = provider
        .dispatch("provider.set", json!({"model":"example"}))
        .unwrap();
    assert_eq!(result["syncNotificationError"], true);
    assert_eq!(get(&provider)["model"], "example");
}

#[test]
fn nested_and_flat_roundtrip_preserve_unknown_values_and_never_expose_key() {
    for text in [
        "root_extra: [one, two]\nai:\n  other: {enabled: true}\n  openai:\n    base_url: https://example.com/v1\n    api_key: fixture-secret\n    model: old\n    extra: {temperature: 0.5}\n",
        "base_url: https://example.com/v1\napi_key: fixture-secret\nmodel: old\nextra: {temperature: 0.5}\n",
    ] {
        let (_dir, p) = fixture();
        fs::write(&p.path, text).unwrap();
        let before = yaml(&p.path);
        let result = p.dispatch("provider.set", json!({"model":"new", "apiKey":"  "})).unwrap();
        assert_eq!(result["model"], "new");
        assert_eq!(result["hasApiKey"], true);
        assert!(result.get("apiKey").is_none());
        assert!(!result.to_string().contains("fixture-secret"));
        let after = yaml(&p.path);
        let (before_fields, after_fields) = if before.get("ai").is_some() {
            assert_eq!(before["root_extra"], after["root_extra"]);
            assert_eq!(before["ai"]["other"], after["ai"]["other"]);
            (&before["ai"]["openai"], &after["ai"]["openai"])
        } else { assert!(after.get("ai").is_none()); (&before, &after) };
        assert_eq!(before_fields["extra"], after_fields["extra"]);
        assert!(after_fields["api_key"].as_str().is_some_and(|s| s == "fixture-secret"));
        assert_eq!(after_fields["model"].as_str(), Some("new"));
        let bytes = fs::read(&p.path).unwrap();
        for patch in [json!({"baseUrl":"https://elsewhere.example/v1"}), json!({"baseUrl":"https://elsewhere.example/v1","apiKey":" "})] {
            assert_eq!(p.dispatch("provider.set", patch).unwrap_err().code, "NEW_KEY_REQUIRED");
            assert_eq!(fs::read(&p.path).unwrap(), bytes);
        }
        p.dispatch("provider.set", json!({"baseUrl":"https://elsewhere.example/v1","apiKey":"replacement-token"})).unwrap();
        p.dispatch("provider.set", json!({"baseUrl":"https://third.example/v1","clearApiKey":true})).unwrap();
        assert_eq!(get(&p)["configured"], false);
    }
}
#[test]
fn new_shape_clear_save_and_external_edits_are_live() {
    let (_dir, p) = fixture();
    assert_eq!(get(&p)["hasApiKey"], false);
    assert!(!p.path.exists());
    p.dispatch(
        "provider.set",
        json!({"apiKey":"fixture-token", "imageModel":"custom-image", "timeoutMs":7000}),
    )
    .unwrap();
    let value = yaml(&p.path);
    assert!(value["ai"]["openai"]["api_key"]
        .as_str()
        .is_some_and(|s| s == "fixture-token"));
    assert!(value["ai"]["openai"].get("imageModel").is_none());
    assert_eq!(p.engine.settings().unwrap().image_model, "custom-image");
    p.engine
        .dispatch("settings.set", json!({"timeoutMs":3000}))
        .unwrap();
    assert_eq!(get(&p)["timeoutMs"], 3000);
    fs::write(&p.path, "ai:\n  openai:\n    base_url: https://external.example/v1\n    api_key: ''\n    model: external\n").unwrap();
    assert_eq!(get(&p)["baseUrl"], "https://external.example/v1");
    assert_eq!(get(&p)["model"], "external");
    assert_eq!(
        p.dispatch("provider.check", json!({"consent":true}))
            .unwrap_err()
            .code,
        "PROVIDER_NOT_CONFIGURED"
    );
    p.dispatch("provider.set", json!({"apiKey":"replacement"}))
        .unwrap();
    p.dispatch("provider.set", json!({"apiKey":""})).unwrap();
    assert_eq!(get(&p)["hasApiKey"], true);
    p.dispatch("provider.set", json!({"clearApiKey":true}))
        .unwrap();
    assert_eq!(get(&p)["hasApiKey"], false);
}
#[test]
fn invalid_yaml_types_and_shapes_are_never_overwritten_or_echoed() {
    let (_dir, p) = fixture();
    for text in [
        "api_key: [fixture-secret",
        "ai: fixture-secret",
        "ai: {openai: fixture-secret}",
        "ai: {openai: {api_key: [fixture-secret]}}",
        "ai: {openai: {base_url: 'https://u:fixture-secret@host/v1'}}",
        "api_key: fixture-secret\napi_key: duplicate",
        "---\nai: {}\n---\nai: {}",
    ] {
        fs::write(&p.path, text).unwrap();
        for method in ["provider.get", "provider.set", "provider.check"] {
            let error = p
                .dispatch(method, json!({"consent":true,"model":"new"}))
                .unwrap_err();
            assert!(!format!("{error:?}").contains("fixture-secret"));
        }
        assert_eq!(fs::read(&p.path).unwrap(), text.as_bytes());
    }
}
#[test]
fn adds_nested_ai_without_losing_other_providers() {
    let (_dir, p) = fixture();
    fs::write(&p.path, "other: yes\nai:\n  another: {model: retained}\n").unwrap();
    p.dispatch("provider.set", json!({"model":"new"})).unwrap();
    assert_eq!(
        yaml(&p.path)["ai"]["another"]["model"].as_str(),
        Some("retained")
    );
}
#[test]
fn external_conflict_and_rollback_do_not_destroy_newer_content() {
    let (_dir, p) = fixture();
    p.dispatch("provider.set", json!({"apiKey":"old-token"}))
        .unwrap();
    let old_bytes = fs::read(&p.path).unwrap();
    let mut doc = config::Document::load(&p.path).unwrap();
    doc.key = "new-token".into();
    let replacement = doc.bytes().unwrap();
    doc.persist(&p.path, &replacement).unwrap();
    doc.restore(&p.path, &replacement).unwrap();
    assert_eq!(fs::read(&p.path).unwrap(), old_bytes);
    fs::write(&p.path, "model: external\napi_key: other-token\n").unwrap();
    let external = fs::read(&p.path).unwrap();
    assert_eq!(
        doc.persist(&p.path, &replacement).unwrap_err().code,
        "CONFIG_CONFLICT"
    );
    assert!(doc.restore(&p.path, &replacement).is_err());
    assert_eq!(fs::read(&p.path).unwrap(), external);
}
#[test]
fn external_edit_after_staging_conflicts_without_overwriting_or_leaking_temp() {
    for original in [None, Some(b"model: old\napi_key: old-token\n".as_slice())] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ai.yml");
        let _lock = config::lock(&path).unwrap();
        if let Some(bytes) = original {
            fs::write(&path, bytes).unwrap();
        }
        let mut doc = config::Document::load(&path).unwrap();
        doc.key = "replacement-token".into();
        let replacement = doc.bytes().unwrap();
        let staged_bytes = replacement.clone();
        let external = b"model: external\napi_key: external-token\n";
        doc.set_after_staging_hook(move |target, staged| {
            // The replacement is fully staged while the destination is still untouched.
            assert_eq!(fs::read(staged.unwrap()).unwrap(), staged_bytes);
            assert_eq!(fs::read(target).ok().as_deref(), original);
            // Ignore the cooperative lock just as a noncooperating editor would.
            fs::write(target, external).unwrap();
        });
        let error = doc.persist(&path, &replacement).unwrap_err();
        assert_eq!(error.code, "CONFIG_CONFLICT");
        assert!(!format!("{error:?}").contains("token"));
        assert_eq!(fs::read(&path).unwrap(), external);
        // Only the config and cooperative lock remain; staged credentials were removed.
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}
#[test]
fn external_edit_after_rollback_staging_preserves_newer_bytes() {
    for original in [None, Some(b"model: old\napi_key: old-token\n".as_slice())] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ai.yml");
        let _lock = config::lock(&path).unwrap();
        if let Some(bytes) = original {
            fs::write(&path, bytes).unwrap();
        }
        let mut doc = config::Document::load(&path).unwrap();
        doc.key = "replacement-token".into();
        let replacement = doc.bytes().unwrap();
        doc.persist(&path, &replacement).unwrap();
        let written = replacement.clone();
        let external = b"model: external\napi_key: external-token\n";
        doc.set_after_staging_hook(move |target, staged| {
            match original {
                Some(bytes) => assert_eq!(fs::read(staged.unwrap()).unwrap(), bytes),
                None => assert!(staged.is_none()), // Restoring absence needs no temp file.
            }
            assert_eq!(fs::read(target).unwrap(), written);
            fs::write(target, external).unwrap();
        });
        let error = doc.restore(&path, &replacement).unwrap_err();
        assert_eq!(error.code, "CONFIG_RECOVERY_REQUIRED");
        assert!(!format!("{error:?}").contains("token"));
        assert_eq!(fs::read(&path).unwrap(), external);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }
}
#[test]
fn migrates_only_valid_non_ai_legacy_preferences_once() {
    let dir = tempfile::tempdir().unwrap();
    let legacy_path = dir.path().join("provider-settings.json");
    fs::write(&legacy_path, json!({"baseUrl":"https://legacy.example/v1","model":"legacy", "apiKey":"legacy-token", "imageModel":"legacy-image", "timeoutMs":4500,"maxRetries":100,"locale":"en"}).to_string()).unwrap();
    let config_path = dir.path().join("ai.yml");
    fs::write(
        &config_path,
        "ai:\n  openai:\n    model: yaml-model\n    api_key: yaml-token\n",
    )
    .unwrap();
    let yaml_before = fs::read(&config_path).unwrap();
    let p = Provider::with_config_path(dir.path(), &config_path).unwrap();
    let public = get(&p);
    assert_eq!(public["model"], "yaml-model");
    assert_eq!(public["baseUrl"], "https://api.openai.com/v1");
    assert_eq!(public["imageModel"], "legacy-image");
    assert_eq!(public["timeoutMs"], 4500);
    assert_eq!(public["maxRetries"], 1);
    assert_eq!(p.engine.settings().unwrap().locale, "en");
    assert_eq!(fs::read(&config_path).unwrap(), yaml_before);
    p.engine
        .dispatch("settings.set", json!({"imageModel":"sqlite-image"}))
        .unwrap();
    drop(p);
    let p = Provider::with_config_path(dir.path(), &config_path).unwrap();
    assert_eq!(get(&p)["imageModel"], "sqlite-image");
    let bytes = fs::read(dir.path().join("prompts.sqlite3")).unwrap();
    assert!(!bytes
        .windows(b"legacy-token".len())
        .any(|w| w == b"legacy-token"));
    assert!(!bytes
        .windows(b"yaml-token".len())
        .any(|w| w == b"yaml-token"));
}
#[test]
fn sqlite_commit_failure_restores_yaml_and_rolls_back_preferences() {
    let (dir, p) = fixture();
    p.dispatch("provider.set", json!({"apiKey":"old-token"}))
        .unwrap();
    let original = fs::read(&p.path).unwrap();
    let db = rusqlite::Connection::open(dir.path().join("prompts.sqlite3")).unwrap();
    db.execute_batch("CREATE TABLE rollback_parent(id INTEGER PRIMARY KEY);
        CREATE TABLE rollback_child(id INTEGER REFERENCES rollback_parent(id) DEFERRABLE INITIALLY DEFERRED);
        CREATE TRIGGER fail_settings_commit AFTER UPDATE ON app_settings BEGIN
            INSERT INTO rollback_child VALUES(1);
        END;").unwrap();
    for patch in [
        json!({"apiKey":"new-token","timeoutMs":5000}),
        json!({"clearApiKey":true,"imageModel":"new-image"}),
    ] {
        assert_eq!(
            p.dispatch("provider.set", patch).unwrap_err().code,
            "STORAGE_ERROR"
        );
        assert_eq!(fs::read(&p.path).unwrap(), original);
        assert_eq!(p.engine.settings().unwrap().timeout_ms, 60_000);
        assert_eq!(p.engine.settings().unwrap().image_model, "gpt-image-1");
    }
    // Also restore absence when the failed operation would have created a new config.
    fs::remove_file(&p.path).unwrap();
    assert!(p
        .dispatch("provider.set", json!({"apiKey":"new-token"}))
        .is_err());
    assert!(!p.path.exists());
}
#[cfg(unix)]
#[test]
fn writes_mode_0600_and_rejects_symlinks() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let (dir, p) = fixture();
    p.dispatch("provider.set", json!({"apiKey":"fixture-token"}))
        .unwrap();
    assert_eq!(
        fs::metadata(&p.path).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let target = dir.path().join("target.yml");
    fs::rename(&p.path, &target).unwrap();
    symlink(&target, &p.path).unwrap();
    assert_eq!(
        p.dispatch("provider.get", json!({})).unwrap_err().code,
        "UNSAFE_PATH"
    );
    assert!(p
        .dispatch("provider.set", json!({"clearApiKey":true}))
        .is_err());
    assert!(fs::read_to_string(target)
        .unwrap()
        .contains("fixture-token"));
}
