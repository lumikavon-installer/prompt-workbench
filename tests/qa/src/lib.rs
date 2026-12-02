//! Independent acceptance tests. No sockets, GUI, keyring writes or network calls.
#[cfg(test)]
mod acceptance {
    use prompt_core::{render_template, Engine};
    use prompt_transport::{read_frame, validate_request, Request, MAX_FRAME};
    use serde_json::{json, Value};
    fn engine() -> Engine {
        Engine::open(":memory:").unwrap()
    }
    fn create(e: &Engine, body: &str) -> Value {
        e.dispatch("prompts.create",json!({"title":"QA 测试","body":body,"category":"QA","tags":["独立","独立","  test  "]})).unwrap()
    }
    fn get(e: &Engine, p: &Value) -> Value {
        e.dispatch("prompts.get", json!({"id":p["id"]})).unwrap()
    }
    #[test]
    fn empty_database_has_no_demo_records() {
        assert_eq!(
            engine().dispatch("prompts.list", json!({})).unwrap()["total"],
            0
        );
    }
    #[test]
    fn literal_variables_unicode_and_missing() {
        let v =
            render_template("{{ 名称 }} / {{x}} / {{ 名称 }}", &json!({"名称":"{{x}}"})).unwrap();
        assert_eq!(v["text"], "{{x}} / {{x}} / {{x}}");
        assert_eq!(v["missing"], json!(["x"]));
        assert!(render_template("{{x}}", &json!({"x":[]})).is_err());
    }
    #[test]
    fn invalid_patch_rolls_back_snapshot_and_data() {
        let e = engine();
        let p = create(&e, "body");
        assert!(e
            .dispatch(
                "prompts.update",
                json!({"id":p["id"],"revision":1,"title":"new","tags":[false]})
            )
            .is_err());
        assert_eq!(get(&e, &p), p);
        assert_eq!(
            e.dispatch("versions.list", json!({"id":p["id"]})).unwrap()["items"],
            json!([])
        );
    }
    #[test]
    fn duplicate_is_independent_and_archive_reversible() {
        let e = engine();
        let p = create(&e, "body");
        let d = e
            .dispatch("prompts.duplicate", json!({"id":p["id"]}))
            .unwrap();
        assert_ne!(d["id"], p["id"]);
        assert_eq!(d["body"], p["body"]);
        let a = e
            .dispatch("prompts.archive", json!({"id":p["id"],"revision":1}))
            .unwrap();
        assert_eq!(
            e.dispatch("prompts.list", json!({"archived":true}))
                .unwrap()["total"],
            1
        );
        e.dispatch(
            "prompts.restore",
            json!({"id":p["id"],"revision":a["revision"]}),
        )
        .unwrap();
        assert_eq!(e.dispatch("prompts.list", json!({})).unwrap()["total"], 2);
    }
    #[test]
    fn restore_adds_history_and_cannot_cross_prompt() {
        let e = engine();
        let p = create(&e, "original");
        let q = create(&e, "other");
        e.dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":1,"body":"edited"}),
        )
        .unwrap();
        let v = e.dispatch("versions.list", json!({"id":p["id"]})).unwrap()["items"][0].clone();
        assert!(e
            .dispatch(
                "versions.restore",
                json!({"id":q["id"],"revision":1,"version_id":v["id"]})
            )
            .is_err());
        let r = e
            .dispatch(
                "versions.restore",
                json!({"id":p["id"],"revision":2,"version_id":v["id"]}),
            )
            .unwrap();
        assert_eq!(r["revision"], 3);
        assert_eq!(r["body"], "original");
        assert_eq!(
            e.dispatch("versions.list", json!({"id":p["id"]})).unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            2
        );
    }
    #[test]
    fn concurrent_connections_allow_exactly_one_writer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("qa.sqlite");
        let a = Engine::open(&path).unwrap();
        let p = create(&a, "old");
        let mut handles = vec![];
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        for n in 0..2 {
            let e = Engine::open(&path).unwrap();
            let id = p["id"].clone();
            let gate = barrier.clone();
            handles.push(std::thread::spawn(move || {
                gate.wait();
                e.dispatch(
                    "prompts.update",
                    json!({"id":id,"revision":1,"body":format!("writer{n}")}),
                )
            }));
        }
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            results.iter().find_map(|r| r.as_ref().err()).unwrap().code,
            "conflict"
        );
        drop(a);
        assert_eq!(get(&Engine::open(path).unwrap(), &p)["revision"], 2);
    }
    #[test]
    fn optimization_rejects_stale_body_and_undo_after_edit() {
        let e = engine();
        let p = create(&e, "a\r\nb {{x}}");
        let op = e.dispatch("optimize", json!({"id":p["id"]})).unwrap();
        e.dispatch(
            "optimization.apply",
            json!({"id":p["id"],"revision":1,"optimization_id":op["id"]}),
        )
        .unwrap();
        e.dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":2,"body":"manual"}),
        )
        .unwrap();
        assert_eq!(
            e.dispatch("optimization.undo", json!({"id":p["id"],"revision":3}))
                .unwrap_err()
                .code,
            "conflict"
        );
        assert_eq!(get(&e, &p)["body"], "manual");
        assert_eq!(
            e.dispatch(
                "optimization.apply",
                json!({"id":p["id"],"revision":3,"optimization_id":op["id"]})
            )
            .unwrap_err()
            .code,
            "conflict"
        );
    }
    #[test]
    fn optimization_registration_protects_variable_counts() {
        let e = engine();
        assert!(e
            .dispatch(
                "optimization.register",
                json!({"original":"important instructions","optimized":"  "})
            )
            .is_err());
        assert!(e
            .dispatch(
                "optimization.register",
                json!({"original":"{{x}} {{x}}","optimized":"{{x}}"})
            )
            .is_err());
        assert!(e.dispatch("optimization.register",json!({"original":"Keep secrets. {{x}}","optimized":"{{x}}","constraints":["Keep secrets."]})).is_err());
    }
    #[test]
    fn invalid_backup_is_atomic() {
        let e = engine();
        let p = create(&e, "safe");
        let mut backup = e.dispatch("backup.export", json!({})).unwrap();
        let mut bad = p.clone();
        bad["id"] = json!("bad");
        bad["title"] = json!("");
        backup["prompts"].as_array_mut().unwrap().push(bad);
        assert!(e.dispatch("backup.import", json!({"data":backup})).is_err());
        assert_eq!(e.dispatch("prompts.list", json!({})).unwrap()["total"], 1);
        assert_eq!(get(&e, &p), p);
    }
    #[test]
    fn backup_restores_version_and_debug_history() {
        let a = engine();
        let p = create(&a, "original");
        a.dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":1,"body":"edited"}),
        )
        .unwrap();
        a.dispatch("debug.run", json!({"id":p["id"]})).unwrap();
        let backup = a.dispatch("backup.export", json!({})).unwrap();
        let b = engine();
        b.dispatch("backup.import", json!({"data":backup})).unwrap();
        assert_eq!(
            b.dispatch("versions.list", json!({"id":p["id"]})).unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            b.dispatch("debug.list", json!({"id":p["id"]})).unwrap()["items"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn malformed_braces_are_rejected_without_hidden_fields() {
        let r = render_template("literal {{a{b}} and {{}}", &json!({}));
        assert_eq!(r.unwrap_err().code, "invalid_template");
    }
    #[test]
    fn frame_boundaries_eof_and_invalid_utf8_are_safe() {
        let mut exact = vec![b'x'; MAX_FRAME];
        exact.push(b'\n');
        assert_eq!(read_frame(&mut exact.as_slice()).unwrap().len(), MAX_FRAME);
        let oversized = vec![b'x'; MAX_FRAME + 1];
        assert_eq!(
            read_frame(&mut oversized.as_slice()).unwrap_err().code,
            "FRAME_TOO_LARGE"
        );
        assert_eq!(
            read_frame(&mut &b"{}"[..]).unwrap_err().code,
            "INCOMPLETE_REQUEST"
        );
        assert!(serde_json::from_slice::<Request>(&[0xff]).is_err());
    }
    #[test]
    fn malformed_protocol_and_unknown_fields_rejected() {
        for s in [
            "null",
            "[]",
            r#"{"version":1,"id":"x","method":"prompts.list","extra":true}"#,
        ] {
            assert!(serde_json::from_str::<Request>(s).is_err());
        }
        for (version, id, method, params) in [
            (2, "x", "prompts.list", json!({})),
            (1, "", "prompts.list", json!({})),
            (1, "x\n", "prompts.list", json!({})),
            (1, "x", "PROMPTS", json!({})),
            (1, "x", "prompts.list", json!([])),
        ] {
            assert!(validate_request(&Request {
                version,
                id: id.into(),
                method: method.into(),
                params
            })
            .is_err());
        }
    }
    #[test]
    fn provider_requires_consent_before_any_external_action() {
        let dir = tempfile::tempdir().unwrap();
        let p = prompt_provider::Provider::with_config_path(dir.path(), dir.path().join("ai.yml"))
            .unwrap();
        for method in ["provider.debug", "provider.optimize", "provider.check"] {
            assert_eq!(
                p.dispatch(method, json!({"prompt":"private"}))
                    .unwrap_err()
                    .code,
                "CONSENT_REQUIRED"
            );
        }
    }
    #[test]
    fn search_filter_and_paging_do_not_overlap() {
        let e = engine();
        for i in 0..7 {
            create(&e, &format!("needle {i}"));
        }
        let a = e
            .dispatch(
                "prompts.list",
                json!({"query":"needle","tag":"独立","limit":3}),
            )
            .unwrap();
        let b = e
            .dispatch(
                "prompts.list",
                json!({"query":"needle","tag":"独立","limit":3,"offset":3}),
            )
            .unwrap();
        assert_eq!(a["total"], 7);
        assert_eq!(a["items"].as_array().unwrap().len(), 3);
        for x in a["items"].as_array().unwrap() {
            assert!(!b["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|y| x["id"] == y["id"]));
        }
    }
    #[test]
    fn touch_does_not_invalidate_editor_revision() {
        let e = engine();
        let p = create(&e, "safe");
        let touched = e.dispatch("prompts.touch", json!({"id":p["id"]})).unwrap();
        assert_eq!(touched["revision"], p["revision"]);
        assert_eq!(touched["updated_at"], p["updated_at"]);
        assert_eq!(
            e.dispatch("versions.list", json!({"id":p["id"]})).unwrap()["items"],
            json!([])
        );
        e.dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":1,"body":"editor save"}),
        )
        .unwrap();
    }
    #[test]
    fn rejects_future_schema_without_downgrade() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("future.sqlite");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch("PRAGMA user_version=999; CREATE TABLE future_only(secret TEXT);")
                .unwrap();
        }
        assert!(Engine::open(&path).is_err());
        let conn = rusqlite::Connection::open(path).unwrap();
        assert_eq!(
            conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            999
        );
    }
    #[test]
    fn duplicate_preserves_title_validation_invariant() {
        let e = engine();
        let p = e
            .dispatch(
                "prompts.create",
                json!({"title":"x".repeat(500),"body":"safe"}),
            )
            .unwrap();
        let copied = e
            .dispatch("prompts.duplicate", json!({"id":p["id"]}))
            .unwrap();
        assert!(copied["title"].as_str().unwrap().len() <= 500);
        e.dispatch(
            "prompts.update",
            json!({"id":copied["id"],"revision":1,"body":"safe edit"}),
        )
        .unwrap();
    }
    #[test]
    fn invalid_history_backup_does_not_partially_import() {
        let e = engine();
        let p = create(&e, "safe");
        let mut backup = e.dispatch("backup.export", json!({})).unwrap();
        backup["versions"] =
            json!([{"prompt_id":"wrong","snapshot":p,"revision":1,"created_at":"now"}]);
        assert!(e.dispatch("backup.import", json!({"data":backup})).is_err());
        assert_eq!(e.dispatch("prompts.list", json!({})).unwrap()["total"], 1);
    }
    #[test]
    fn backup_merge_remaps_related_history() {
        let e = engine();
        let p = create(&e, "a");
        e.dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":1,"body":"b"}),
        )
        .unwrap();
        e.dispatch("debug.run", json!({"id":p["id"]})).unwrap();
        let backup = e.dispatch("backup.export", json!({})).unwrap();
        let result = e.dispatch("backup.import", json!({"data":backup})).unwrap();
        let new_id = &result["remapped_ids"][p["id"].as_str().unwrap()];
        assert_ne!(new_id, &p["id"]);
        let versions = e.dispatch("versions.list", json!({"id":new_id})).unwrap();
        assert!(versions["items"][0].get("snapshot").is_none());
        let detail = e
            .dispatch(
                "versions.get",
                json!({"id":new_id,"version_id":versions["items"][0]["id"]}),
            )
            .unwrap();
        assert_eq!(detail["snapshot"]["id"], *new_id);
        let runs = e.dispatch("debug.list", json!({"id":new_id})).unwrap();
        assert_eq!(runs["items"].as_array().unwrap().len(), 1);
        assert_eq!(runs["items"][0]["prompt_id"], *new_id);
    }
    #[test]
    fn stale_archive_and_delete_do_not_mutate() {
        let e = engine();
        let p = create(&e, "a");
        e.dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":1,"body":"b"}),
        )
        .unwrap();
        for method in ["prompts.archive", "prompts.delete"] {
            assert_eq!(
                e.dispatch(method, json!({"id":p["id"],"revision":1}))
                    .unwrap_err()
                    .code,
                "conflict"
            );
        }
        assert_eq!(get(&e, &p)["body"], "b");
        assert_eq!(get(&e, &p)["archived"], false);
    }
    #[test]
    fn corrupt_provider_config_keeps_offline_library_available() {
        let dir = tempfile::tempdir().unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let path = dir.path().join("ai.yml");
        std::fs::write(&path, b"ai: [broken").unwrap();
        let app =
            prompt_transport::App::open_with_config_path(dir.path().to_path_buf(), path.clone())
                .unwrap();
        let created = app
            .dispatch(
                "prompts.create",
                json!({"title":"Offline","body":"Available"}),
            )
            .unwrap();
        assert_eq!(created["body"], "Available");
        assert_eq!(std::fs::read(path).unwrap(), b"ai: [broken");
    }
    #[test]
    fn yaml_ai_and_sqlite_preferences_survive_independent_reopen() {
        let (dir, app) = app_fixture();
        let yaml = dir.path().join("ai.yml");
        std::fs::write(
            &yaml,
            b"owner: keep-me\nai:\n  openai:\n    base_url: https://example.test/v1\n    model: first-model\n    api_key: QA_ONLY_FAKE_SECRET\n",
        )
        .unwrap();
        let initial = app.dispatch("provider.get", json!({})).unwrap();
        assert_eq!(initial["model"], "first-model");
        assert_eq!(initial["hasApiKey"], true);
        assert!(!initial.to_string().contains("QA_ONLY_FAKE_SECRET"));
        app.dispatch(
            "provider.set",
            json!({"model":"second-model","imageModel":"image-fixture","timeoutMs":12000,"maxRetries":2}),
        )
        .unwrap();
        app.dispatch(
            "settings.set",
            json!({"locale":"en","globalShortcut":"Alt+Shift+O","silentStart":true}),
        )
        .unwrap();
        let data = app.data_dir.clone();
        drop(app);
        let reopened =
            prompt_transport::App::open_with_config_path(data.clone(), yaml.clone()).unwrap();
        let settings = reopened.dispatch("settings.get", json!({})).unwrap();
        assert_eq!(settings["locale"], "en");
        assert_eq!(settings["silentStart"], true);
        assert_eq!(settings["autoStart"], false);
        assert_eq!(settings["globalShortcut"], "Alt+Shift+O");
        assert_eq!(settings["imageModel"], "image-fixture");
        assert_eq!(settings["timeoutMs"], 12000);
        assert_eq!(settings["maxRetries"], 2);
        let provider = reopened.dispatch("provider.get", json!({})).unwrap();
        assert_eq!(provider["model"], "second-model");
        assert_eq!(provider["hasApiKey"], true);
        assert!(!provider.to_string().contains("QA_ONLY_FAKE_SECRET"));
        let saved = std::fs::read_to_string(&yaml).unwrap();
        assert!(saved.contains("keep-me"));
        assert!(saved.contains("QA_ONLY_FAKE_SECRET"));
        for forbidden in [
            "imageModel",
            "image_model",
            "timeoutMs",
            "maxRetries",
            "globalShortcut",
            "locale",
        ] {
            assert!(!saved.contains(forbidden));
        }
        let backup = reopened
            .dispatch("backup.export", json!({}))
            .unwrap()
            .to_string();
        assert!(!backup.contains("QA_ONLY_FAKE_SECRET"));
        drop(reopened);
        for path in [
            data.join("prompts.sqlite3"),
            data.join("prompts.sqlite3-wal"),
        ] {
            if let Ok(bytes) = std::fs::read(path) {
                assert!(!bytes
                    .windows(b"QA_ONLY_FAKE_SECRET".len())
                    .any(|w| w == b"QA_ONLY_FAKE_SECRET"));
                assert!(!bytes
                    .windows(b"example.test".len())
                    .any(|w| w == b"example.test"));
            }
        }
        assert!(!data.join("provider-settings.json").exists());
    }

    #[test]
    fn provider_refreshes_external_yaml_without_exposing_the_key() {
        let (dir, app) = app_fixture();
        let yaml = dir.path().join("ai.yml");
        for model in ["external-one", "external-two"] {
            std::fs::write(
                &yaml,
                format!("base_url: https://example.test/v1\nmodel: {model}\napi_key: QA_EXTERNAL_FAKE_KEY\n"),
            )
            .unwrap();
            let value = app.dispatch("provider.get", json!({})).unwrap();
            assert_eq!(value["model"], model);
            assert_eq!(value["hasApiKey"], true);
            assert!(!value.to_string().contains("QA_EXTERNAL_FAKE_KEY"));
        }
        let original = std::fs::read(&yaml).unwrap();
        assert!(app
            .dispatch(
                "provider.set",
                json!({"baseUrl":"https://different.test/v1"})
            )
            .is_err());
        assert_eq!(std::fs::read(&yaml).unwrap(), original);
        app.dispatch("provider.set", json!({"clearApiKey":true}))
            .unwrap();
        assert_eq!(
            app.dispatch("provider.get", json!({})).unwrap()["hasApiKey"],
            false
        );
    }

    #[test]
    fn draft_provider_test_routes_safely_without_mutating_saved_data() {
        let (dir, app) = app_fixture();
        let path = dir.path().join("ai.yml");
        let original = b"ai:\n  openai:\n    base_url: https://saved.example/v1\n    model: saved-model\n    api_key: QA_DRAFT_TEST_CANARY\n";
        std::fs::write(&path, original).unwrap();
        let preferences = app.dispatch("settings.get", json!({})).unwrap();
        let cases = [
            (
                json!({"baseUrl":"https://draft.example/v1","model":"draft-model"}),
                "CONSENT_REQUIRED",
            ),
            (
                json!({"consent":true,"baseUrl":"https://draft.example/v1"}),
                "INVALID_INPUT",
            ),
            (
                json!({"consent":true,"baseUrl":"https://draft.example/v1","model":"draft-model"}),
                "NEW_KEY_REQUIRED",
            ),
            (
                json!({"consent":true,"baseUrl":"https://saved.example/v1","model":"draft-model","apiKey":"bad\nkey"}),
                "INVALID_INPUT",
            ),
            (
                json!({"consent":true,"baseUrl":"https://saved.example/v1","model":"draft-model","clearApiKey":true}),
                "PROVIDER_NOT_CONFIGURED",
            ),
            (
                json!({"consent":true,"baseUrl":"https://saved.example/v1","model":"draft-model","unrecognized":"QA_DRAFT_TEST_CANARY"}),
                "INVALID_INPUT",
            ),
        ];
        for (params, code) in cases {
            let error = app.dispatch("provider.test", params).unwrap_err();
            assert_eq!(error.code, code);
            assert!(!error.message.contains("QA_DRAFT_TEST_CANARY"));
            assert_eq!(std::fs::read(&path).unwrap(), original);
            assert_eq!(
                app.dispatch("settings.get", json!({})).unwrap(),
                preferences
            );
        }
        let provider = app.dispatch("provider.get", json!({})).unwrap();
        assert_eq!(provider["model"], "saved-model");
        assert_eq!(provider["baseUrl"], "https://saved.example/v1");
        assert_eq!(provider["hasApiKey"], true);
        assert!(!provider.to_string().contains("QA_DRAFT_TEST_CANARY"));
        let db = rusqlite::Connection::open(app.data_dir.join("prompts.sqlite3")).unwrap();
        for table in ["prompts", "debug_runs", "versions", "optimizations"] {
            let count: i64 = db
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(count, 0);
        }
        assert!(!dir.path().join("ai.yml.lock").exists());
    }

    fn app_fixture() -> (tempfile::TempDir, prompt_transport::App) {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("private-data");
        let app =
            prompt_transport::App::open_with_config_path(data, dir.path().join("ai.yml")).unwrap();
        (dir, app)
    }
    #[test]
    fn backup_files_require_absolute_path_and_never_clobber() {
        use prompt_transport::{export_file, import_file};
        let (d, app) = app_fixture();
        app.dispatch("prompts.create", json!({"title":"backup","body":"safe"}))
            .unwrap();
        assert_eq!(
            export_file(&app, std::path::Path::new("relative.json"))
                .unwrap_err()
                .code,
            "INVALID_PATH"
        );
        assert_eq!(
            import_file(&app, std::path::Path::new("relative.json"))
                .unwrap_err()
                .code,
            "INVALID_PATH"
        );
        assert!(import_file(&app, d.path()).is_err());
        let path = d.path().join("backup.json");
        export_file(&app, &path).unwrap();
        let original = std::fs::read(&path).unwrap();
        assert_eq!(export_file(&app, &path).unwrap_err().code, "FILE_EXISTS");
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let value: Value = serde_json::from_slice(&original).unwrap();
        assert_eq!(value["prompts"].as_array().unwrap().len(), 1);
        let (other, b) = app_fixture();
        let _keep = other;
        import_file(&b, &path).unwrap();
        assert_eq!(b.dispatch("prompts.list", json!({})).unwrap()["total"], 1);
    }
    #[test]
    fn malformed_file_import_is_atomic_and_preserves_source() {
        let (d, app) = app_fixture();
        let p = app
            .dispatch("prompts.create", json!({"title":"existing","body":"keep"}))
            .unwrap();
        let path = d.path().join("malformed.json");
        for bytes in [
            b"not JSON".to_vec(),
            b"[1]".to_vec(),
            br#"{"format":"prompt-workbench","version":1,"prompts":[{"id":"bad"}]}"#.to_vec(),
        ] {
            std::fs::write(&path, &bytes).unwrap();
            assert!(prompt_transport::import_file(&app, &path).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), bytes);
            assert_eq!(
                app.dispatch("prompts.get", json!({"id":p["id"]})).unwrap(),
                p
            );
            assert_eq!(app.dispatch("prompts.list", json!({})).unwrap()["total"], 1);
        }
    }
    #[test]
    fn backup_excludes_provider_configuration_and_credential_fields() {
        let (d, app) = app_fixture();
        // Synthetic YAML secret stays in the isolated fixture, never a real user profile.
        std::fs::write(
            d.path().join("ai.yml"),
            b"ai:\n  openai:\n    base_url: https://example.test/v1\n    model: test-model\n    api_key: QA_SECRET_CANARY\n",
        )
        .unwrap();
        app.dispatch("prompts.create", json!({"title":"safe","body":"safe"}))
            .unwrap();
        let p = d.path().join("clean.json");
        prompt_transport::export_file(&app, &p).unwrap();
        let text = std::fs::read_to_string(p).unwrap();
        assert!(!text.contains("QA_SECRET_CANARY"));
        assert!(!text.contains("apiKey"));
        assert!(!text.contains("api_key"));
        assert!(!text.contains("ai.yml"));
    }
    #[test]
    fn app_candidate_apply_and_invalid_provider_calls_preserve_prompt() {
        let (_d, app) = app_fixture();
        let p = app
            .dispatch(
                "prompts.create",
                json!({"title":"candidate","body":"old {{x}}"}),
            )
            .unwrap();
        for method in ["provider.debug", "provider.optimize"] {
            assert!(app
                .dispatch(
                    method,
                    json!({"id":p["id"],"revision":1,"prompt":"different","consent":true})
                )
                .is_err());
            assert!(app.dispatch(method,json!({"id":p["id"],"revision":1,"prompt":p["body"],"variables":{"x":"x"},"consent":false})).is_err());
            assert_eq!(
                app.dispatch("prompts.get", json!({"id":p["id"]})).unwrap(),
                p
            );
        }
        let op = app
            .dispatch(
                "optimization.register",
                json!({"id":p["id"],"original":p["body"],"optimized":"clear {{x}}"}),
            )
            .unwrap();
        assert_eq!(
            app.dispatch("prompts.get", json!({"id":p["id"]})).unwrap(),
            p
        );
        let applied = app
            .dispatch(
                "optimization.apply",
                json!({"id":p["id"],"revision":1,"optimization_id":op["id"]}),
            )
            .unwrap();
        assert_eq!(applied["revision"], 2);
        assert_eq!(applied["body"], "clear {{x}}");
        assert_eq!(
            app.dispatch("optimization.undo", json!({"id":p["id"],"revision":2}))
                .unwrap()["body"],
            p["body"]
        );
    }
    #[test]
    fn imported_timezone_offsets_sort_by_instant() {
        let e = engine();
        let a = create(&e, "a");
        let mut backup = e.dispatch("backup.export", json!({})).unwrap();
        let mut older = a.clone();
        older["id"] = json!("older");
        older["updated_at"] = json!("2026-01-01T01:00:00+02:00");
        let mut newer = a.clone();
        newer["id"] = json!("newer");
        newer["updated_at"] = json!("2026-01-01T00:00:00Z");
        backup["prompts"] = json!([older, newer]);
        let b = engine();
        b.dispatch("backup.import", json!({"data":backup})).unwrap();
        let list = b
            .dispatch("prompts.list", json!({"sort":"updated"}))
            .unwrap();
        assert_eq!(list["items"][0]["id"], "newer");
    }
    #[test]
    fn generated_unicode_templates_are_literal_and_bounded() {
        let names = [
            "🎯",
            "équipe",
            "客户 名",
            "e\u{301}",
            "مرحبا",
            "日本語",
            " a\tb ",
            "\u{200d}",
        ];
        let values = ["{{x}}", "\"\\\n", "🧪", "", "${other}", "}}", "\u{0000}"];
        for name in names {
            for value in values {
                let body = format!("🟢 {{{{{name}}}}} / {{{{{name}}}}} 終");
                let mut map = serde_json::Map::new();
                map.insert(name.trim().into(), json!(value));
                let out = render_template(&body, &Value::Object(map)).unwrap();
                assert_eq!(out["text"], format!("🟢 {value} / {value} 終"));
                assert_eq!(out["missing"], json!([]));
            }
        }
        for body in [
            "{{", "}}", "{{}}", "{{a}", "{{a\nb}}", "{{a{{b}}", "{{a}}}}", "{{a\rb}}",
        ] {
            assert_eq!(
                render_template(body, &json!({})).unwrap_err().code,
                "invalid_template"
            );
        }
        assert!(render_template("{{x}} {{x}}", &json!({"x":"a".repeat(2_000_001)})).is_err());
    }
    #[test]
    fn malformed_json_corpus_never_mutates_app() {
        let (_d, app) = app_fixture();
        let corpus:Vec<Vec<u8>>=vec![vec![],b"{".to_vec(),b"null".to_vec(),b"[]".to_vec(),b"true".to_vec(),vec![0xff,0xfe],br#"{"version":1,"id":"a","method":"prompts.create","params":{"title":"t","body":"b"},"unexpected":1}"#.to_vec(),br#"{"version":1,"version":1,"id":"x","method":"prompts.list"}"#.to_vec(),br#"{"version":1,"id":9,"method":"prompts.create"}"#.to_vec()];
        for bytes in corpus {
            let response = prompt_transport::execute(&app, &bytes);
            assert!(!response.ok);
            assert!(response.error.is_some());
            assert_eq!(app.dispatch("prompts.list", json!({})).unwrap()["total"], 0);
        }
    }

    #[test]
    fn malformed_imported_debug_shapes_are_atomic() {
        let e = engine();
        let p = create(&e, "Keep original");
        e.dispatch("debug.run", json!({"id":p["id"]})).unwrap();
        let baseline = e.dispatch("backup.export", json!({})).unwrap();
        let corruptions = [
            json!({"result":{"images":{}}}),
            json!({"result":{"images":[null]}}),
            json!({"result":{"text":{"unexpected":true}}}),
            json!({"result":{"model":{"unexpected":true}}}),
            json!({"error":{"code":"BAD","message":{"unexpected":true}}}),
            json!({"parameters":[]}),
            json!({"prompt_revision":"one"}),
            json!({"elapsed_ms":"slow"}),
            json!({"mode":"unknown-mode"}),
        ];
        for patch in corruptions {
            let mut backup = baseline.clone();
            let run = &mut backup["debug_runs"][0];
            run["mode"] = json!("provider");
            run["kind"] = json!("image");
            run["parameters"] = json!({});
            run["result"] = json!({"kind":"image","images":[{"url":"https://example.invalid/qa.png","mimeType":null}],"model":"qa"});
            run["error"] = Value::Null;
            // Prove the unmodified provider fixture is valid; failures must be due to corruption.
            engine()
                .dispatch("backup.import", json!({"data":backup.clone()}))
                .unwrap();
            let run = &mut backup["debug_runs"][0];
            for (key, value) in patch.as_object().unwrap() {
                run[key] = value.clone();
            }
            assert!(
                e.dispatch("backup.import", json!({"data":backup})).is_err(),
                "accepted malformed history: {patch}"
            );
            let after = e.dispatch("backup.export", json!({})).unwrap();
            for key in ["prompts", "categories", "versions", "debug_runs"] {
                assert_eq!(after[key], baseline[key], "import partially changed {key}");
            }
        }
    }
}
