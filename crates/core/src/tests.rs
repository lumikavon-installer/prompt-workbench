use super::*;
fn engine() -> Engine {
    Engine::open(":memory:").unwrap()
}
fn create(e: &Engine) -> Value {
    e.dispatch(
        "prompts.create",
        json!({"title":"Greeting","body":"Hello {{ name }}!","tags":["test"]}),
    )
    .unwrap()
}
#[test]
fn render_is_literal_and_reports_missing() {
    let r = render_template("{{a}} {{ b }} {{a}}", &json!({"a":"{{b}}"})).unwrap();
    assert_eq!(r["text"], "{{b}} {{ b }} {{b}}");
    assert_eq!(r["missing"], json!(["b"]));
    assert_eq!(extract_variables("{{ z }} {{a}} {{z}}"), vec!["a", "z"]);
}
#[test]
fn validates_inputs() {
    let e = engine();
    assert_eq!(
        e.dispatch("prompts.create", json!({"title":" ","body":""}))
            .unwrap_err()
            .code,
        "validation"
    );
    let p = create(&e);
    assert!(e
        .dispatch("prompts.update", json!({"id":p["id"],"body":"x"}))
        .is_err());
    assert!(e
        .dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":1,"tags":[3]})
        )
        .is_err());
    assert_eq!(
        e.dispatch("prompts.get", json!({"id":p["id"]})).unwrap()["revision"],
        1
    );
}
#[test]
fn updates_conflict_and_versions_restore() {
    let e = engine();
    let p = create(&e);
    let changed = e
        .dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":1,"body":"Updated"}),
        )
        .unwrap();
    assert_eq!(changed["revision"], 2);
    assert_eq!(
        e.dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":1,"body":"stale"})
        )
        .unwrap_err()
        .code,
        "conflict"
    );
    let versions = e.dispatch("versions.list", json!({"id":p["id"]})).unwrap();
    let restored = e
        .dispatch(
            "versions.restore",
            json!({"id":p["id"],"revision":2,"version_id":versions["items"][0]["id"]}),
        )
        .unwrap();
    assert_eq!(restored["body"], p["body"]);
    assert_eq!(restored["revision"], 3);
}
#[test]
fn filters_archive_search_and_delete() {
    let e = engine();
    let p = create(&e);
    assert_eq!(
        e.dispatch("prompts.list", json!({"query":"Greet","tag":"test"}))
            .unwrap()["total"],
        1
    );
    e.dispatch("prompts.archive", json!({"id":p["id"],"revision":1}))
        .unwrap();
    assert_eq!(e.dispatch("prompts.list", json!({})).unwrap()["total"], 0);
    assert_eq!(
        e.dispatch("prompts.list", json!({"archived":true}))
            .unwrap()["total"],
        1
    );
    e.dispatch("prompts.delete", json!({"id":p["id"],"revision":2}))
        .unwrap();
    assert!(e.dispatch("prompts.get", json!({"id":p["id"]})).is_err());
}

#[test]
fn bulk_delete_validates_the_entire_batch_and_cleans_related_rows() {
    let e = engine();
    let first = create(&e);
    let mut second = first.clone();
    second["id"] = json!(format!("{}\0suffix", first["id"].as_str().unwrap()));
    e.dispatch(
        "backup.import",
        json!({"data":{"format":"prompt-workbench","version":1,"prompts":[second]}}),
    )
    .unwrap();
    let optimization = e.dispatch("optimize", json!({"id":first["id"]})).unwrap();
    e.dispatch(
        "optimization.apply",
        json!({"id":first["id"],"revision":1,"optimization_id":optimization["id"]}),
    )
    .unwrap();
    e.dispatch(
        "debug.run",
        json!({"id":first["id"],"variables":{"name":"Ada"}}),
    )
    .unwrap();
    let valid = json!({"id":first["id"],"revision":2});
    for (items, code) in [
        (json!([valid, {"id":second["id"],"revision":2}]), "conflict"),
        (json!([valid, {"id":"missing","revision":1}]), "not_found"),
        (
            json!([valid, {"id":second["id"],"revision":"1"}]),
            "validation",
        ),
        (json!([valid, valid]), "validation"),
        (json!([]), "validation"),
        (json!(vec![&valid; 4_001]), "validation"),
    ] {
        assert_eq!(
            e.dispatch("prompts.delete_many", json!({"items":items}))
                .unwrap_err()
                .code,
            code
        );
    }
    assert_eq!(
        e.dispatch("prompts.list", json!({"query":"Greeting"}))
            .unwrap()["total"],
        2
    );
    assert_eq!(e.dispatch("debug.list", json!({})).unwrap()["total"], 1);
    assert_eq!(
        e.dispatch("versions.list", json!({"id":first["id"]}))
            .unwrap()["total"],
        1
    );
    assert_eq!(
        e.dispatch(
            "prompts.delete_many",
            json!({"items":[valid,{"id":second["id"],"revision":1}]})
        )
        .unwrap(),
        json!({"deleted":2})
    );
    let db = e.db.lock().unwrap();
    for table in [
        "prompts",
        "prompts_fts",
        "debug_runs",
        "versions",
        "optimization_undo",
    ] {
        assert_eq!(
            db.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0,
            "{table}"
        );
    }
}

#[test]
fn manual_order_survives_gaps_edits_and_reopen() {
    let path = std::env::temp_dir().join(format!("pw-order-{}.sqlite", uid()));
    let e = Engine::open(&path).unwrap();
    let create = |title, category| {
        e.dispatch(
            "prompts.create",
            json!({"title":title,"body":"sample","category":category}),
        )
        .unwrap()
    };
    let first = create("First", "Group");
    let second = create("Second", "Other");
    let third = create("Third", "Group");
    let fourth = create("Fourth", "");
    let fifth = create("Fifth", "Group");
    e.dispatch("prompts.delete", json!({"id":fourth["id"],"revision":1}))
        .unwrap();
    for (source, target, position, moved) in [
        (&fifth, &third, "before", false),
        (&fifth, &second, "after", true),
        (&first, &third, "before", true),
        (&third, &third, "after", false),
    ] {
        assert_eq!(
            e.dispatch(
                "prompts.reorder",
                json!({"id":source["id"],"target_id":target["id"],"position":position})
            )
            .unwrap(),
            json!({"moved":moved})
        );
    }
    assert_eq!(
        e.dispatch("prompts.get", json!({"id":fifth["id"]}))
            .unwrap(),
        fifth
    );
    e.dispatch(
        "prompts.update",
        json!({"id":third["id"],"revision":1,"title":"Edited"}),
    )
    .unwrap();
    for name in ["Tail", "Last"] {
        e.dispatch("categories.create", json!({"name":name}))
            .unwrap();
    }
    e.dispatch(
        "categories.reorder",
        json!({"name":"Last","target":"Other","position":"before"}),
    )
    .unwrap();
    e.dispatch("categories.delete", json!({"name":"Other"}))
        .unwrap();
    e.dispatch(
        "categories.rename",
        json!({"name":"Last","new_name":"Renamed"}),
    )
    .unwrap();
    assert_eq!(
        e.dispatch("categories.list", json!({})).unwrap()["items"],
        json!(["Group", "Renamed", "Tail"])
    );
    e.dispatch(
        "categories.rename",
        json!({"name":"Group","new_name":"Tail"}),
    )
    .unwrap();
    drop(e);

    let reopened = Engine::open(&path).unwrap();
    assert_eq!(
        reopened.dispatch("categories.list", json!({})).unwrap()["items"],
        json!(["Renamed", "Tail"])
    );
    let all = reopened
        .dispatch("prompts.list", json!({"sort":"manual"}))
        .unwrap();
    let titles: Vec<_> = all["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["First", "Edited", "Second", "Fifth"]);
    let page = reopened
        .dispatch(
            "prompts.list",
            json!({"sort":"manual","category":"Tail","query":"sample","limit":1,"offset":1}),
        )
        .unwrap();
    assert_eq!(page["total"], 3);
    assert_eq!(page["items"][0]["id"], third["id"]);
    drop(reopened);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn schema_four_migration_ranks_existing_prompts_and_categories() {
    let e = engine();
    let first = e
        .dispatch(
            "prompts.create",
            json!({"title":"One","body":"needle","category":"z"}),
        )
        .unwrap();
    let mut second = e
        .dispatch(
            "prompts.create",
            json!({"title":"Two","body":"needle","category":"a"}),
        )
        .unwrap();
    e.dispatch("categories.create", json!({"name":"A"}))
        .unwrap();
    {
        let mut db = e.db.lock().unwrap();
        db.execute_batch(schema::REMOVE_ORDER_COLUMNS).unwrap();
        second["updated_at"] = first["updated_at"].clone();
        db.execute(
            "UPDATE prompts SET updated_at=?1,data=?2 WHERE id=?3",
            params![
                second["updated_at"].as_str(),
                second.to_string(),
                second["id"].as_str()
            ],
        )
        .unwrap();
        db.execute_batch("PRAGMA user_version=4;").unwrap();
        schema::initialize(&mut db).unwrap();
    }
    let mut expected = [first, second];
    expected.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
    assert_eq!(
        e.dispatch("prompts.list", json!({"sort":"manual","query":"needle"}))
            .unwrap()["items"],
        json!(expected)
    );
    assert_eq!(
        e.dispatch("categories.list", json!({})).unwrap()["items"],
        json!(["A", "a", "z"])
    );
}

#[test]
fn backup_merge_and_atomic_validation() {
    let e = engine();
    let original = create(&e);
    let mut backup = e.dispatch("backup.export", json!({})).unwrap();
    backup["categories"] = json!(["Imported empty category"]);
    let result = e.dispatch("backup.import", json!({"data":backup})).unwrap();
    assert_eq!(result["imported"], 1);
    let list = e
        .dispatch("prompts.list", json!({"sort":"manual"}))
        .unwrap();
    assert_eq!(list["total"], 2);
    assert_eq!(
        list["items"][0]["id"],
        result["remapped_ids"][original["id"].as_str().unwrap()]
    );
    assert_eq!(
        e.dispatch("categories.list", json!({})).unwrap()["items"],
        backup["categories"]
    );
    let bad = json!({"format":"prompt-workbench","version":1,"prompts":[{"id":"bad"}]});
    assert!(e.dispatch("backup.import", json!({"data":bad})).is_err());
    assert_eq!(e.dispatch("prompts.list", json!({})).unwrap()["total"], 2);
}
#[test]
fn optimization_preserves_variables_and_can_undo() {
    let e = engine();
    let p = e
        .dispatch(
            "prompts.create",
            json!({"title":"T","body":"  Keep {{x}} exactly.  \n"}),
        )
        .unwrap();
    let op = e.dispatch("optimize", json!({"id":p["id"]})).unwrap();
    assert_eq!(op["mode"], "rule_based");
    assert_eq!(op["variables"], json!(["x"]));
    let applied = e
        .dispatch(
            "optimization.apply",
            json!({"id":p["id"],"revision":1,"optimization_id":op["id"]}),
        )
        .unwrap();
    assert_eq!(applied["revision"], 2);
    let undone = e
        .dispatch("optimization.undo", json!({"id":p["id"],"revision":2}))
        .unwrap();
    assert_eq!(undone["body"], p["body"]);
}
#[test]
fn preview_requires_values_and_never_claims_model_output() {
    let e = engine();
    let p = create(&e);
    assert_eq!(
        e.dispatch("debug.run", json!({"id":p["id"]}))
            .unwrap_err()
            .code,
        "missing_variables"
    );
    let run = e
        .dispatch(
            "debug.run",
            json!({"id":p["id"],"variables":{"name":"Ada"}}),
        )
        .unwrap();
    assert_eq!(run["rendered"], "Hello Ada!");
    assert_eq!(run["mode"], "preview");
    assert_eq!(
        e.dispatch("debug.get", json!({"id":run["id"]})).unwrap()["id"],
        run["id"]
    );
}
#[test]
fn persists_and_two_connections_detect_stale_write() {
    let path = std::env::temp_dir().join(format!("pw-test-{}.sqlite", uid()));
    let a = Engine::open(&path).unwrap();
    let p = create(&a);
    let b = Engine::open(&path).unwrap();
    a.dispatch(
        "prompts.update",
        json!({"id":p["id"],"revision":1,"title":"New"}),
    )
    .unwrap();
    assert_eq!(
        b.dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":1,"title":"Stale"})
        )
        .unwrap_err()
        .code,
        "conflict"
    );
    drop(a);
    drop(b);
    let c = Engine::open(&path).unwrap();
    assert_eq!(
        c.dispatch("prompts.get", json!({"id":p["id"]})).unwrap()["title"],
        "New"
    );
    drop(c);
    let _ = std::fs::remove_file(path);
}
#[test]
fn category_rename_updates_prompts_and_versions() {
    let e = engine();
    let p = e
        .dispatch(
            "prompts.create",
            json!({"title":"One","body":"x","category":"Old"}),
        )
        .unwrap();
    e.dispatch("categories.rename", json!({"name":"Old","new_name":"New"}))
        .unwrap();
    let item = e.dispatch("prompts.get", json!({"id":p["id"]})).unwrap();
    assert_eq!(item["category"], "New");
    assert_eq!(item["revision"], 2);
    assert_eq!(
        e.dispatch("categories.list", json!({})).unwrap()["items"],
        json!(["New"])
    );
}
#[test]
fn provider_candidates_cannot_drop_or_duplicate_variables() {
    let e = engine();
    assert!(e
        .dispatch(
            "optimization.register",
            json!({"original":"{{x}} {{x}} must stay","optimized":"{{x}} must stay"})
        )
        .is_err());
    assert!(e.dispatch("optimization.register",json!({"original":"{{x}} must stay","optimized":"{{x}} altered","constraints":["must stay"]})).is_err());
    assert!(e.dispatch("optimization.register",json!({"original":"{{x}} must stay","optimized":"Improved {{x}} must stay","constraints":["must stay"]})).is_ok());
}
#[test]
fn backup_preserves_history_and_remaps_references() {
    let a = engine();
    let p = create(&a);
    a.dispatch(
        "prompts.update",
        json!({"id":p["id"],"revision":1,"body":"Changed"}),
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
    let result = b.dispatch("backup.import", json!({"data":backup})).unwrap();
    let new_id = &result["remapped_ids"][p["id"].as_str().unwrap()];
    assert_eq!(
        b.dispatch("versions.get", json!({"id":new_id,"version_id":b.dispatch("versions.list",json!({"id":new_id})).unwrap()["items"][0]["id"]})).unwrap()["snapshot"]["id"],
        *new_id
    );
}
#[test]
fn provider_debug_run_persists() {
    let e = engine();
    let p = create(&e);
    let r=e.dispatch("debug.save",json!({"prompt_id":p["id"],"prompt_revision":1,"rendered":"Hello","kind":"text","parameters":{"temperature":0.5},"result":{"text":"Hi"},"elapsed_ms":22})).unwrap();
    assert_eq!(r["mode"], "provider");
    assert_eq!(
        e.dispatch("debug.get", json!({"id":r["id"]})).unwrap()["result"]["text"],
        "Hi"
    );
}

#[test]
fn touch_does_not_change_edit_revision_or_history() {
    let e = engine();
    let p = create(&e);
    let touched = e.dispatch("prompts.touch", json!({"id":p["id"]})).unwrap();
    assert_eq!(touched["revision"], p["revision"]);
    assert_eq!(touched["updated_at"], p["updated_at"]);
    assert!(touched["last_used_at"].is_string());
    assert_eq!(
        e.dispatch("versions.list", json!({"id":p["id"]})).unwrap()["items"],
        json!([])
    );
}
#[test]
fn malformed_templates_and_output_growth_are_rejected() {
    for body in ["{{broken", "stray }}", "{{}}", "{{a{b}}", "{{line\nbreak}}"] {
        assert_eq!(
            render_template(body, &json!({})).unwrap_err().code,
            "invalid_template"
        );
        assert!(engine()
            .dispatch("prompts.create", json!({"title":"Invalid","body":body}))
            .is_err());
    }
    assert!(render_template("{{x}}{{x}}", &json!({"x":"a".repeat(2_000_001)})).is_err());
}
#[test]
fn sql_pagination_search_metadata_and_recent_sort() {
    let e = engine();
    let a = e
        .dispatch(
            "prompts.create",
            json!({"title":"Alpha","body":"A","description":"needle","tags":["special"]}),
        )
        .unwrap();
    e.dispatch("prompts.create", json!({"title":"Beta","body":"B"}))
        .unwrap();
    assert_eq!(
        e.dispatch("prompts.list", json!({"query":"needle"}))
            .unwrap()["total"],
        1
    );
    assert_eq!(
        e.dispatch("prompts.list", json!({"query":"special"}))
            .unwrap()["total"],
        1
    );
    let list = e
        .dispatch("prompts.list", json!({"limit":1,"offset":1,"sort":"title"}))
        .unwrap();
    assert_eq!(list["total"], 2);
    assert_eq!(list["items"][0]["title"], "Beta");
    e.dispatch("prompts.touch", json!({"id":a["id"]})).unwrap();
    assert_eq!(
        e.dispatch("prompts.list", json!({"sort":"recent"}))
            .unwrap()["items"][0]["id"],
        a["id"]
    );
}
#[test]
fn future_schema_is_not_mutated() {
    let path = std::env::temp_dir().join(format!("pw-future-{}.sqlite", uid()));
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA user_version=999; CREATE TABLE sentinel(value TEXT); INSERT INTO sentinel VALUES('safe');").unwrap();
    drop(db);
    assert!(matches!(Engine::open(&path),Err(AppError{code,..}) if code=="unsupported_schema"));
    let db = Connection::open(&path).unwrap();
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        999
    );
    assert_eq!(
        db.query_row("SELECT value FROM sentinel", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "safe"
    );
    drop(db);
    let _ = std::fs::remove_file(path);
}
#[test]
fn concurrent_writers_only_one_revision_wins() {
    use std::sync::{Arc, Barrier};
    let path = std::env::temp_dir().join(format!("pw-race-{}.sqlite", uid()));
    let first = Engine::open(&path).unwrap();
    let p = create(&first);
    drop(first);
    let barrier = Arc::new(Barrier::new(2));
    let mut handles = vec![];
    for title in ["A", "B"] {
        let e = Engine::open(&path).unwrap();
        let barrier = barrier.clone();
        let id = p["id"].clone();
        handles.push(std::thread::spawn(move || {
            barrier.wait();
            e.dispatch(
                "prompts.update",
                json!({"id":id,"revision":1,"title":title}),
            )
        }));
    }
    let results = handles
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| matches!(r,Err(e) if e.code=="conflict"))
            .count(),
        1
    );
    let _ = std::fs::remove_file(path);
}

#[test]
fn version_one_database_migrates_without_losing_prompt() {
    let path = std::env::temp_dir().join(format!("pw-migrate-{}.sqlite", uid()));
    let e = Engine::open(&path).unwrap();
    let p = create(&e);
    drop(e);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(schema::REMOVE_ORDER_COLUMNS).unwrap();
    db.execute_batch("DROP INDEX prompts_updated; DROP INDEX prompts_recent; DROP INDEX prompts_category; ALTER TABLE prompts DROP COLUMN last_used_at; DROP TABLE prompts_fts; DROP TABLE app_settings; DROP TABLE settings_migrations; CREATE VIRTUAL TABLE prompts_fts USING fts5(id UNINDEXED,title,body,category,scene); PRAGMA user_version=1;").unwrap();
    drop(db);
    let e = Engine::open(&path).unwrap();
    assert_eq!(
        e.dispatch("prompts.get", json!({"id":p["id"]})).unwrap()["body"],
        p["body"]
    );
    assert_eq!(
        e.dispatch("prompts.list", json!({"query":"Greeting"}))
            .unwrap()["total"],
        1
    );
    drop(e);
    let _ = std::fs::remove_file(path);
}
#[test]
fn duplicate_of_maximum_unicode_title_stays_valid() {
    let e = engine();
    let title = "你".repeat(166);
    let p = e
        .dispatch("prompts.create", json!({"title":title,"body":""}))
        .unwrap();
    let duplicate = e
        .dispatch("prompts.duplicate", json!({"id":p["id"]}))
        .unwrap();
    assert!(duplicate["title"].as_str().unwrap().len() <= 500);
    assert!(e
        .dispatch(
            "prompts.update",
            json!({"id":duplicate["id"],"revision":1,"body":"Still valid"})
        )
        .is_ok());
}
#[test]
fn invalid_history_import_leaves_database_unchanged() {
    let e = engine();
    let p = create(&e);
    let mut backup = e.dispatch("backup.export", json!({})).unwrap();
    backup["versions"] =
        json!([{"prompt_id":"foreign","revision":1,"snapshot":p,"created_at":now()}]);
    assert!(e.dispatch("backup.import", json!({"data":backup})).is_err());
    assert_eq!(e.dispatch("prompts.list", json!({})).unwrap()["total"], 1);
}
#[test]
fn empty_provider_candidate_is_rejected() {
    let e = engine();
    assert!(e
        .dispatch(
            "optimization.register",
            json!({"original":"Keep instructions","optimized":"  "})
        )
        .is_err());
}
#[test]
fn mutation_revision_is_required_and_debug_lists_are_lightweight() {
    let e = engine();
    let p = create(&e);
    for method in ["prompts.archive", "prompts.restore", "prompts.delete"] {
        assert_eq!(
            e.dispatch(method, json!({"id":p["id"]})).unwrap_err().code,
            "validation"
        );
    }
    let run=e.dispatch("debug.save",json!({"prompt_id":p["id"],"prompt_revision":1,"rendered":"x".repeat(5000),"kind":"image","parameters":{},"result":{"images":[{"url":"https://example.com/image.png","mimeType":null}]}})).unwrap();
    let list = e.dispatch("debug.list", json!({"id":p["id"]})).unwrap();
    assert_eq!(list["items"][0]["summary"], true);
    assert!(list["items"][0].get("result").is_none());
    assert_eq!(list["items"][0]["rendered"].as_str().unwrap().len(), 2048);
    assert_eq!(
        e.dispatch("debug.get", json!({"id":run["id"]})).unwrap()["result"]["images"][0]["url"],
        "https://example.com/image.png"
    );
}

#[test]
fn concurrent_first_opens_migrate_once_without_false_failure() {
    use std::sync::{Arc, Barrier};
    for _ in 0..10 {
        let path = std::env::temp_dir().join(format!("pw-open-race-{}.sqlite", uid()));
        let barrier = Arc::new(Barrier::new(8));
        let mut handles = vec![];
        for index in 0..8 {
            let path = path.clone();
            let barrier = barrier.clone();
            handles.push(std::thread::spawn(move || {
                barrier.wait();
                let e = Engine::open(path)?;
                e.dispatch(
                    "prompts.create",
                    json!({"title":format!("Writer {index}"),"body":"Concurrent first open"}),
                )
            }));
        }
        for handle in handles {
            handle.join().unwrap().unwrap();
        }
        let e = Engine::open(&path).unwrap();
        assert_eq!(e.dispatch("prompts.list", json!({})).unwrap()["total"], 8);
        drop(e);
        let _ = std::fs::remove_file(path);
    }
}
#[test]
fn recent_filter_excludes_never_used_prompts() {
    let e = engine();
    let p = create(&e);
    create(&e);
    assert_eq!(
        e.dispatch("prompts.list", json!({"recent":true})).unwrap()["total"],
        0
    );
    e.dispatch("prompts.touch", json!({"id":p["id"]})).unwrap();
    assert_eq!(
        e.dispatch("prompts.list", json!({"recent":true,"sort":"recent"}))
            .unwrap()["total"],
        1
    );
}

#[test]
fn quick_search_matches_name_and_description_substrings_across_archives() {
    let e = engine();
    let named = e.dispatch("prompts.create", json!({"title":"季度产品评审助手","body":"正文","description":"Compose a reliable report","category":"产品"})).unwrap();
    let described = e.dispatch("prompts.create", json!({"title":"Writer","body":"正文","description":"季度产品评审摘要 100%_ready","category":"写作"})).unwrap();
    e.dispatch(
        "prompts.create",
        json!({"title":"Unrelated","body":"季度产品评审 reliable","tags":["产品评审"]}),
    )
    .unwrap();
    e.dispatch(
        "prompts.archive",
        json!({"id":described["id"],"revision":1}),
    )
    .unwrap();
    let search = |query: &str, offset: i64| {
        e.dispatch(
            "prompts.list",
            json!({
                "query":query,"search_fields":"title_description","include_archived":true,
                "limit":1,"offset":offset,"sort":"title"
            }),
        )
        .unwrap()
    };
    let first = search("产品评审", 0);
    let second = search("产品评审", 1);
    assert_eq!(first["total"], 2);
    assert_eq!(first["items"][0]["id"], described["id"]);
    assert_eq!(second["items"][0]["id"], named["id"]);
    assert_eq!(search("LiAbLe", 0)["total"], 1);
    assert_eq!(search("季度 摘要", 0)["total"], 1);
    assert_eq!(search("100%_", 0)["total"], 1);
    assert_eq!(search("%", 0)["total"], 1);
    assert_eq!(search("' OR 1=1 --", 0)["total"], 0);
    assert_eq!(
        e.dispatch(
            "prompts.list",
            json!({"query":"产品评审","search_fields":"title_description"})
        )
        .unwrap()["total"],
        1
    );
}
#[test]
fn exact_title_and_filter_types_are_validated() {
    let e = engine();
    e.dispatch("prompts.create", json!({"title":"Case %_","body":"x"}))
        .unwrap();
    e.dispatch("prompts.create", json!({"title":"case %_","body":"y"}))
        .unwrap();
    assert_eq!(
        e.dispatch("prompts.list", json!({"title":"Case %_"}))
            .unwrap()["total"],
        1
    );
    assert_eq!(
        e.dispatch("prompts.list", json!({"title":"Case"})).unwrap()["total"],
        0
    );
    for key in [
        "title",
        "category",
        "scene",
        "tag",
        "query",
        "sort",
        "recent",
        "favorite",
        "archived",
        "limit",
        "offset",
        "search_fields",
        "include_archived",
    ] {
        let mut params = json!({});
        params[key] = json!([]);
        assert_eq!(
            e.dispatch("prompts.list", params).unwrap_err().code,
            "validation",
            "{key}"
        );
    }
    assert!(e
        .dispatch("prompts.list", json!({"query":vec!["a";65].join(" ")}))
        .is_err());
}
#[test]
fn histories_are_paginated_and_version_detail_is_separate() {
    let e = engine();
    let p = create(&e);
    for revision in 1..=53 {
        e.dispatch(
            "prompts.update",
            json!({"id":p["id"],"revision":revision,"body":format!("Body {revision}")}),
        )
        .unwrap();
        e.dispatch("debug.run", json!({"id":p["id"]})).unwrap();
    }
    for method in ["versions.list", "debug.list"] {
        let first = e.dispatch(method, json!({"id":p["id"]})).unwrap();
        assert_eq!(first["total"], 53);
        assert_eq!(first["items"].as_array().unwrap().len(), 50);
        let last = e
            .dispatch(method, json!({"id":p["id"],"offset":50}))
            .unwrap();
        assert_eq!(last["items"].as_array().unwrap().len(), 3);
        assert!(first["items"][0].get("snapshot").is_none());
    }
    let versions = e.dispatch("versions.list", json!({"id":p["id"]})).unwrap();
    let detail = e
        .dispatch(
            "versions.get",
            json!({"id":p["id"],"version_id":versions["items"][0]["id"]}),
        )
        .unwrap();
    assert_eq!(detail["snapshot"]["body"], "Body 52");
    assert!(e
        .dispatch(
            "versions.get",
            json!({"id":"another","version_id":detail["id"]})
        )
        .is_err());
}
#[test]
fn imported_offset_timestamps_sort_by_actual_time() {
    let source = engine();
    let a = create(&source);
    let b = create(&source);
    let mut data = source.dispatch("backup.export", json!({})).unwrap();
    for item in data["prompts"].as_array_mut().unwrap() {
        let stamp = if item["id"] == a["id"] {
            "2026-01-01T01:00:00+02:00"
        } else {
            "2026-01-01T00:00:00Z"
        };
        item["updated_at"] = json!(stamp);
        item["created_at"] = json!(stamp);
        item["last_used_at"] = json!(stamp);
    }
    data["debug_runs"] = json!([{"id":"older","prompt_id":a["id"],"created_at":"2026-01-01T01:00:00+02:00","mode":"preview","rendered":"older"},{"id":"newer","prompt_id":b["id"],"created_at":"2026-01-01T00:00:00Z","mode":"preview","rendered":"newer"}]);
    let e = engine();
    e.dispatch("backup.import", json!({"data":data})).unwrap();
    for sort in ["updated", "recent"] {
        assert_eq!(
            e.dispatch("prompts.list", json!({"sort":sort})).unwrap()["items"][0]["id"],
            b["id"]
        );
    }
    assert_eq!(
        e.dispatch("debug.list", json!({})).unwrap()["items"][0]["rendered"],
        "newer"
    );
    assert_eq!(
        e.dispatch("prompts.get", json!({"id":a["id"]})).unwrap()["updated_at"],
        "2025-12-31T23:00:00.000000000Z"
    );
}
#[test]
fn schema_two_timestamps_are_normalized_on_upgrade() {
    let path = std::env::temp_dir().join(format!("pw-time-migration-{}.sqlite", uid()));
    let e = Engine::open(&path).unwrap();
    let p = create(&e);
    drop(e);
    let db = Connection::open(&path).unwrap();
    db.execute_batch(schema::REMOVE_ORDER_COLUMNS).unwrap();
    db.execute("UPDATE prompts SET updated_at='2026-01-01T01:00:00+02:00',data=json_set(data,'$.updated_at','2026-01-01T01:00:00+02:00')",[]).unwrap();
    db.execute_batch(
        "DROP TABLE app_settings; DROP TABLE settings_migrations; PRAGMA user_version=2;",
    )
    .unwrap();
    drop(db);
    let e = Engine::open(&path).unwrap();
    assert_eq!(
        e.dispatch("prompts.get", json!({"id":p["id"]})).unwrap()["updated_at"],
        "2025-12-31T23:00:00.000000000Z"
    );
    drop(e);
    let _ = std::fs::remove_file(path);
}

#[test]
fn malformed_debug_results_are_rejected_at_save_boundary() {
    let e = engine();
    let p = create(&e);
    let base = json!({"prompt_id":p["id"],"prompt_revision":1,"rendered":"Render","kind":"image","parameters":{},"result":{"images":[{"url":"https://example.com/image.png","mimeType":null}]}});
    for result in [
        json!({"images":{}}),
        json!({"images":[null]}),
        json!({"images":[]}),
        json!({"images":[{"base64":"!!!!","mimeType":"image/png"}]}),
        json!({"images":[{"base64":"AAAA","mimeType":"image/svg+xml"}]}),
        json!({"images":[{"url":"javascript:alert(1)"}]}),
        json!({"images":[{"url":"https://user:pass@example.com/a"}]}),
        json!({"images":[{"url":"https://example.com/a"}],"model":{}}),
        json!({"images":[{"url":"https://example.com/a"}],"text":{}}),
        json!(false),
    ] {
        let mut input = base.clone();
        input["result"] = result;
        assert_eq!(
            e.dispatch("debug.save", input).unwrap_err().code,
            "validation"
        );
    }
    for (key, value) in [
        ("error", json!({"code":"X","message":{}})),
        ("elapsed_ms", json!("1")),
        ("parameters", json!([])),
        ("prompt_revision", json!(-1)),
    ] {
        let mut input = base.clone();
        input[key] = value;
        assert!(e.dispatch("debug.save", input).is_err());
    }
    assert_eq!(e.dispatch("debug.list", json!({})).unwrap()["total"], 0);
    assert!(e.dispatch("debug.save", base).is_ok());
}
#[test]
fn invalid_imported_debug_is_atomic_and_valid_failures_remain_supported() {
    let source = engine();
    let p = create(&source);
    source
        .dispatch(
            "debug.run",
            json!({"id":p["id"],"variables":{"name":"Ada"}}),
        )
        .unwrap();
    let mut backup = source.dispatch("backup.export", json!({})).unwrap();
    backup["debug_runs"].as_array_mut().unwrap().push(json!({"id":"malicious","prompt_id":p["id"],"prompt_revision":1,"created_at":now(),"mode":"provider","kind":"image","rendered":"x","result":{"images":{}}}));
    let destination = engine();
    assert!(destination
        .dispatch("backup.import", json!({"data":backup}))
        .is_err());
    assert_eq!(
        destination.dispatch("prompts.list", json!({})).unwrap()["total"],
        0
    );
    assert_eq!(
        destination.dispatch("debug.list", json!({})).unwrap()["total"],
        0
    );
    assert!(source.dispatch("debug.save",json!({"prompt_id":p["id"],"prompt_revision":1,"kind":"text","rendered":"Hello","result":{},"error":{"code":"network_error","message":"Provider unavailable"}})).is_ok());
    let backup = source.dispatch("backup.export", json!({})).unwrap();
    destination
        .dispatch("backup.import", json!({"data":backup}))
        .unwrap();
    assert_eq!(
        destination.dispatch("debug.list", json!({})).unwrap()["total"],
        2
    );
}

#[test]
fn embedded_debug_images_require_bounded_valid_rasters() {
    use base64::Engine;
    fn png(width: u32, height: u32) -> String {
        let mut bytes = std::io::Cursor::new(vec![]);
        image::DynamicImage::new_rgb8(width, height)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        base64::engine::general_purpose::STANDARD.encode(bytes.into_inner())
    }
    let e = engine();
    let p = create(&e);
    let make = |payload: String, mime: &str| json!({"prompt_id":p["id"],"prompt_revision":1,"rendered":"Image","kind":"image","result":{"images":[{"base64":payload,"mimeType":mime}]}});
    let valid = png(1, 1);
    assert!(e
        .dispatch("debug.save", make(valid.clone(), "image/png"))
        .is_ok());
    assert!(e.dispatch("debug.save", make(valid, "image/jpeg")).is_err());
    assert!(e
        .dispatch("debug.save", make(png(8193, 1), "image/png"))
        .is_err());
    assert!(e
        .dispatch(
            "debug.save",
            make(
                base64::engine::general_purpose::STANDARD.encode(b"<svg></svg>"),
                "image/png"
            )
        )
        .is_err());
    assert!(e
        .dispatch(
            "debug.save",
            make(
                base64::engine::general_purpose::STANDARD.encode(b"\x89PNG\r\n\x1a\ncorrupt"),
                "image/png"
            )
        )
        .is_err());
    let backup = e.dispatch("backup.export", json!({})).unwrap();
    let target = engine();
    target
        .dispatch("backup.import", json!({"data":backup}))
        .unwrap();
    assert_eq!(
        target.dispatch("debug.list", json!({})).unwrap()["total"],
        1
    );
}
#[test]
fn list_and_backup_aggregate_budgets_fail_without_truncation() {
    let e = engine();
    create(&e);
    create(&e);
    let db = e.db.lock().unwrap();
    assert_eq!(
        store::list_with_byte_limit(&db, &json!({}), 32)
            .unwrap_err()
            .code,
        "response_too_large"
    );
    assert_eq!(
        backup::export_with_byte_limit(&db, 32).unwrap_err().code,
        "response_too_large"
    );
    assert_eq!(
        store::list_with_byte_limit(&db, &json!({}), 16 * 1024 * 1024).unwrap()["total"],
        2
    );
    assert_eq!(
        backup::export_with_byte_limit(&db, 40 * 1024 * 1024).unwrap()["prompts"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
