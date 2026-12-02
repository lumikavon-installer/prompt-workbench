use super::*;
pub(crate) fn export(db: &Connection) -> Result<Value> {
    export_with_byte_limit(db, 40 * 1024 * 1024)
}
pub(crate) fn export_with_byte_limit(db: &Connection, max_bytes: i64) -> Result<Value> {
    // Sum SQLite byte lengths before loading any record. Include conservative
    // per-record JSON envelope overhead so this stays below the import limit.
    let bytes:i64=db.query_row("SELECT (SELECT coalesce(sum(length(CAST(data AS BLOB))+256),0) FROM prompts)+(SELECT coalesce(sum(length(CAST(snapshot AS BLOB))+512),0) FROM versions)+(SELECT coalesce(sum(length(CAST(data AS BLOB))+256),0) FROM debug_runs)+(SELECT coalesce(sum(length(CAST(name AS BLOB))+32),0) FROM categories)+1024",[],|r|r.get(0))?;
    if bytes > max_bytes {
        return Err(err("response_too_large","JSON backup exceeds the 40 MiB personal-library budget; use a filesystem SQLite backup for this library"));
    }

    let mut st = db.prepare("SELECT data FROM prompts ORDER BY id")?;
    let raw = st
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let prompts = raw
        .iter()
        .map(|s| serde_json::from_str::<Value>(s))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut st = db.prepare("SELECT name FROM categories ORDER BY name")?;
    let categories = st
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut st=db.prepare("SELECT id,prompt_id,revision,snapshot,created_at FROM versions ORDER BY prompt_id,revision")?;
    let rows = st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })?;
    let mut versions = vec![];
    for row in rows {
        let (id, prompt_id, revision, snapshot, created_at) = row?;
        versions.push(json!({"id":id,"prompt_id":prompt_id,"revision":revision,"snapshot":serde_json::from_str::<Value>(&snapshot)?,"created_at":created_at}));
    }
    let mut st = db.prepare("SELECT data FROM debug_runs ORDER BY created_at")?;
    let raw = st
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let debug_runs = raw
        .iter()
        .map(|s| serde_json::from_str::<Value>(s))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(
        json!({"format":"prompt-workbench","version":1,"exported_at":now(),"prompts":prompts,"categories":categories,"versions":versions,"debug_runs":debug_runs}),
    )
}
pub(crate) fn import(db: &mut Connection, p: &Value) -> Result<Value> {
    let data = p
        .get("data")
        .ok_or_else(|| err("validation", "data is required"))?;
    if data["format"] != "prompt-workbench" || data["version"] != 1 {
        return Err(err("validation", "Unsupported backup format or version"));
    }
    let mode = p.get("mode").and_then(Value::as_str).unwrap_or("merge");
    if mode != "merge" {
        return Err(err(
            "validation",
            "Only non-destructive merge import is supported",
        ));
    }
    let items: Vec<Prompt> = serde_json::from_value(
        data.get("prompts")
            .cloned()
            .ok_or_else(|| err("validation", "prompts required"))?,
    )?;
    if items.len() > 100_000 {
        return Err(err("validation", "Backup contains too many prompts"));
    }
    let categories: Vec<String> =
        serde_json::from_value(data.get("categories").cloned().unwrap_or(json!([])))?;
    let mut ids = BTreeSet::new();
    for item in &items {
        validate(item)?;
        if !ids.insert(item.id.clone()) {
            return Err(err("validation", "Backup contains duplicate prompt IDs"));
        }
    }
    if categories.iter().any(|s| s.is_empty() || s.len() > 200) {
        return Err(err("validation", "Invalid backup category"));
    }
    let versions: Vec<Value> =
        serde_json::from_value(data.get("versions").cloned().unwrap_or(json!([])))?;
    let runs: Vec<Value> =
        serde_json::from_value(data.get("debug_runs").cloned().unwrap_or(json!([])))?;
    for version in &versions {
        let prompt_id = required(version, "prompt_id")?;
        let snap: Prompt = serde_json::from_value(version["snapshot"].clone())?;
        validate(&snap)?;
        if !ids.contains(prompt_id)
            || snap.id != prompt_id
            || version["revision"].as_i64() != Some(snap.revision)
        {
            return Err(err("validation", "Invalid version history reference"));
        }
        normalize_timestamp(required(version, "created_at")?)?;
    }
    for run in &runs {
        validate_debug_record(run)?;
        if !ids.contains(required(run, "prompt_id")?) {
            return Err(err("validation", "Invalid debug history reference"));
        }
        normalize_timestamp(required(run, "created_at")?)?;
        required(run, "mode")?;
        string(run, "rendered")?;
    }
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut imported = 0;
    let mut remapped = BTreeMap::new();
    for mut item in items {
        let exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM prompts WHERE id=?1)",
            [&item.id],
            |r| r.get(0),
        )?;
        if exists {
            let previous = item.id.clone();
            item.id = uid();
            remapped.insert(previous, item.id.clone());
        }
        item.variables = extract_variables(&item.body);
        normalize_prompt_times(&mut item)?;
        save(&tx, &item)?;
        imported += 1;
    }
    for category in categories {
        tx.execute("INSERT OR IGNORE INTO categories VALUES(?1)", [category])?;
    }
    for version in versions {
        let source = required(&version, "prompt_id")?;
        let target = remapped.get(source).map(String::as_str).unwrap_or(source);
        let mut snapshot: Prompt = serde_json::from_value(version["snapshot"].clone())?;
        snapshot.id = target.into();
        snapshot.variables = extract_variables(&snapshot.body);
        normalize_prompt_times(&mut snapshot)?;
        tx.execute(
            "INSERT INTO versions VALUES(?1,?2,?3,?4,?5)",
            params![
                uid(),
                target,
                snapshot.revision,
                serde_json::to_string(&snapshot)?,
                normalize_timestamp(required(&version, "created_at")?)?
            ],
        )?;
    }
    for mut run in runs {
        let source = required(&run, "prompt_id")?.to_string();
        let target = remapped.get(&source).cloned().unwrap_or(source);
        run["created_at"] = json!(normalize_timestamp(required(&run, "created_at")?)?);
        run["id"] = json!(uid());
        run["prompt_id"] = json!(target);
        tx_save_debug(&tx, &run)?;
    }
    tx.commit()?;
    Ok(json!({"imported":imported,"remapped_ids":remapped}))
}
