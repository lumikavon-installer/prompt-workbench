use super::*;
pub(crate) fn tx_save_debug(db: &Connection, run: &Value) -> Result<()> {
    validate_debug_record(run)?;
    let serialized = serde_json::to_string(run)?;
    if serialized.len() > 32 * 1024 * 1024 {
        return Err(err("validation", "Debug record exceeds 32 MB"));
    }
    db.execute(
        "INSERT INTO debug_runs VALUES(?1,?2,?3,?4)",
        params![
            run["id"].as_str(),
            run["prompt_id"].as_str(),
            serialized,
            run["created_at"].as_str()
        ],
    )?;
    Ok(())
}
pub(crate) fn get(db: &Connection, id: &str) -> Result<Prompt> {
    let raw: Option<String> = db
        .query_row("SELECT data FROM prompts WHERE id=?1", [id], |r| r.get(0))
        .optional()?;
    Ok(serde_json::from_str(
        &raw.ok_or_else(|| err("not_found", "Prompt not found"))?,
    )?)
}
pub(crate) fn save(tx: &Transaction, item: &Prompt) -> Result<()> {
    validate(item)?;
    tx.execute("INSERT INTO prompts(id,title,body,category,scene,favorite,archived,updated_at,data,last_used_at,position) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,(SELECT coalesce(min(position),1)-1 FROM prompts)) ON CONFLICT(id) DO UPDATE SET title=excluded.title,body=excluded.body,category=excluded.category,scene=excluded.scene,favorite=excluded.favorite,archived=excluded.archived,updated_at=excluded.updated_at,data=excluded.data,last_used_at=excluded.last_used_at",params![item.id,item.title,item.body,item.category,item.scene,item.favorite,item.archived,item.updated_at,serde_json::to_string(item)?,item.last_used_at])?;
    tx.execute("DELETE FROM prompts_fts WHERE id=?1", [&item.id])?;
    tx.execute(
        "INSERT INTO prompts_fts(id,title,body,category,scene,description,tags) VALUES(?1,?2,?3,?4,?5,?6,?7)",
        params![item.id, item.title, item.body, item.category, item.scene,item.description,item.tags.join(" ")],
    )?;
    if !item.category.is_empty() {
        insert_category(tx, &item.category)?;
    }
    Ok(())
}
pub(crate) fn insert_category(db: &Connection, name: &str) -> Result<()> {
    db.execute(
        "INSERT INTO categories(name,position) VALUES(?1,(SELECT coalesce(max(position),0)+1 FROM categories)) ON CONFLICT(name) DO NOTHING",
        [name],
    )?;
    Ok(())
}

pub(crate) fn delete_prompts(tx: &Transaction, ids: &[&str]) -> Result<()> {
    // Bind IDs as text so imported IDs with embedded NUL bytes compare exactly.
    let placeholders = vec!["?"; ids.len()].join(",");
    for (table, key) in [
        ("prompts_fts", "id"),
        ("debug_runs", "prompt_id"),
        ("optimization_undo", "prompt_id"),
        ("prompts", "id"),
    ] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE {key} IN ({placeholders})"),
            rusqlite::params_from_iter(ids),
        )?;
    }
    Ok(())
}

pub(crate) fn bulk_delete(db: &mut Connection, p: &Value) -> Result<usize> {
    const MAX_ITEMS: usize = 4_000;
    let items = p["items"]
        .as_array()
        .filter(|items| (1..=MAX_ITEMS).contains(&items.len()))
        .ok_or_else(|| {
            err(
                "validation",
                format!("items must contain 1 to {MAX_ITEMS} prompts"),
            )
        })?;
    let mut ids = BTreeSet::new();
    let mut revisions = Vec::with_capacity(items.len());
    for item in items {
        let id = required(item, "id")?;
        if id.len() > 200 || !ids.insert(id) {
            return Err(err(
                "validation",
                "Prompt IDs must be unique and at most 200 bytes",
            ));
        }
        let revision = item["revision"]
            .as_i64()
            .filter(|revision| *revision > 0)
            .ok_or_else(|| err("validation", "revision must be a positive integer"))?;
        revisions.push((id, revision));
    }
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    {
        let mut statement =
            tx.prepare("SELECT json_extract(data,'$.revision') FROM prompts WHERE id=?1")?;
        for (id, expected) in &revisions {
            let revision = statement
                .query_row([id], |row| row.get::<_, i64>(0))
                .optional()?
                .ok_or_else(|| err("not_found", "Prompt not found"))?;
            if revision != *expected {
                return Err(err(
                    "conflict",
                    format!("Prompt revision is {revision}; refresh before deleting"),
                ));
            }
        }
    }
    let ids: Vec<_> = revisions.into_iter().map(|(id, _)| id).collect();
    delete_prompts(&tx, &ids)?;
    tx.commit()?;
    Ok(ids.len())
}

pub(crate) fn reorder(db: &mut Connection, method: &str, p: &Value) -> Result<bool> {
    let (table, key, target_key, missing) = if method == "categories.reorder" {
        ("categories", "name", "target", "Category not found")
    } else {
        ("prompts", "id", "target_id", "Prompt not found")
    };
    let source = required(p, key)?;
    let target = required(p, target_key)?;
    let after = match required(p, "position")? {
        "before" => 0,
        "after" => 1,
        _ => return Err(err("validation", "position must be before or after")),
    };
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (source_position, target_position): (i64, i64) = {
        let mut statement = tx.prepare(&format!("SELECT position FROM {table} WHERE {key}=?1"))?;
        let mut position = |value: &str| {
            statement
                .query_row([value], |row| row.get(0))
                .optional()?
                .ok_or_else(|| err("not_found", missing))
        };
        (position(source)?, position(target)?)
    };
    if source_position == target_position {
        return Ok(false);
    }
    // Make room beside the target by shifting only ranks crossed by the source.
    let (lower, upper, step, destination) = if source_position < target_position {
        let destination = target_position - 1 + after;
        (source_position + 1, destination, -1, destination)
    } else {
        let destination = target_position + after;
        (destination, source_position - 1, 1, destination)
    };
    let shifted = tx.execute(
        &format!("UPDATE {table} SET position=position+?3 WHERE position BETWEEN ?1 AND ?2"),
        params![lower, upper, step],
    )?;
    if shifted > 0 {
        tx.execute(
            &format!("UPDATE {table} SET position=?1 WHERE {key}=?2"),
            params![destination, source],
        )?;
    }
    tx.commit()?;
    Ok(shifted > 0)
}
pub(crate) fn snapshot(tx: &Transaction, item: &Prompt) -> Result<()> {
    tx.execute(
        "INSERT INTO versions VALUES(?1,?2,?3,?4,?5)",
        params![
            uid(),
            item.id,
            item.revision,
            serde_json::to_string(item)?,
            now()
        ],
    )?;
    Ok(())
}
pub(crate) fn check_revision(item: &Prompt, p: &Value, mandatory: bool) -> Result<()> {
    match p.get("revision") {
        Some(v) => {
            let n = v
                .as_i64()
                .ok_or_else(|| err("validation", "revision must be an integer"))?;
            if n != item.revision {
                return Err(err(
                    "conflict",
                    format!(
                        "Prompt revision is {}; refresh before saving",
                        item.revision
                    ),
                ));
            }
        }
        None if mandatory => {
            return Err(err("validation", "revision is required for this operation"))
        }
        _ => {}
    }
    Ok(())
}
pub(crate) fn new_prompt(p: &Value) -> Result<Prompt> {
    let time = now();
    let mut item = Prompt {
        id: uid(),
        title: required(p, "title")?.trim().into(),
        body: string(p, "body")?.into(),
        description: String::new(),
        category: String::new(),
        scene: "text".into(),
        tags: vec![],
        favorite: false,
        archived: false,
        created_at: time.clone(),
        updated_at: time,
        last_used_at: None,
        revision: 1,
        variables: vec![],
    };
    patch(&mut item, p)?;
    Ok(item)
}
pub(crate) fn patch(item: &mut Prompt, p: &Value) -> Result<()> {
    for key in ["title", "body", "description", "category", "scene"] {
        if let Some(value) = p.get(key) {
            let value = value
                .as_str()
                .ok_or_else(|| err("validation", format!("{key} must be a string")))?;
            match key {
                "title" => item.title = value.trim().into(),
                "body" => item.body = value.into(),
                "description" => item.description = value.into(),
                "category" => item.category = value.trim().into(),
                "scene" => item.scene = value.trim().into(),
                _ => {}
            }
        }
    }
    if let Some(v) = p.get("tags") {
        let tags = v
            .as_array()
            .ok_or_else(|| err("validation", "tags must be an array"))?;
        let mut set = BTreeSet::new();
        for tag in tags {
            let t = tag
                .as_str()
                .ok_or_else(|| err("validation", "tags must contain strings"))?
                .trim();
            if t.len() > 100 {
                return Err(err("validation", "Tag too long"));
            }
            if !t.is_empty() {
                set.insert(t.to_string());
            }
        }
        item.tags = set.into_iter().collect();
    }
    for key in ["favorite", "archived"] {
        if let Some(v) = p.get(key) {
            let b = v
                .as_bool()
                .ok_or_else(|| err("validation", format!("{key} must be a boolean")))?;
            if key == "favorite" {
                item.favorite = b
            } else {
                item.archived = b
            }
        }
    }
    validate(item)
}
pub(crate) fn validate(p: &Prompt) -> Result<()> {
    template_tokens(&p.body)?;
    for stamp in [&p.created_at, &p.updated_at] {
        chrono::DateTime::parse_from_rfc3339(stamp)
            .map_err(|_| err("validation", "Prompt timestamps must be RFC3339"))?;
    }
    if let Some(stamp) = &p.last_used_at {
        chrono::DateTime::parse_from_rfc3339(stamp)
            .map_err(|_| err("validation", "last_used_at must be RFC3339"))?;
    }
    if p.id.is_empty()
        || p.id.len() > 200
        || p.title.trim().is_empty()
        || p.title.len() > 500
        || p.body.len() > 1_000_000
        || p.description.len() > 100_000
        || p.category.len() > 200
        || p.scene.len() > 200
        || p.tags.len() > 100
        || p.tags.iter().any(|t| t.len() > 100)
        || p.revision < 1
    {
        return Err(err(
            "validation",
            "Invalid prompt: title, body, metadata or revision exceeds limits",
        ));
    }
    Ok(())
}
pub(crate) fn body_input(db: &Connection, p: &Value) -> Result<String> {
    if let Some(body) = p.get("body") {
        return body
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| err("validation", "body must be a string"));
    }
    Ok(get(db, required(p, "id")?)?.body)
}
pub(crate) fn list(db: &Connection, p: &Value) -> Result<Value> {
    list_with_byte_limit(db, p, 16 * 1024 * 1024)
}
pub(crate) fn list_with_byte_limit(db: &Connection, p: &Value, max_bytes: usize) -> Result<Value> {
    let (limit, offset) = pagination(p, 500)?;
    let archived = p
        .get("archived")
        .map(|v| {
            v.as_bool()
                .ok_or_else(|| err("validation", "archived must be boolean"))
        })
        .transpose()?
        .unwrap_or(false);
    let include_archived = p
        .get("include_archived")
        .map(|v| {
            v.as_bool()
                .ok_or_else(|| err("validation", "include_archived must be boolean"))
        })
        .transpose()?
        .unwrap_or(false);
    let search_fields = p
        .get("search_fields")
        .map(|_| string(p, "search_fields"))
        .transpose()?
        .unwrap_or("all");
    if !matches!(search_fields, "all" | "title_description") {
        return Err(err(
            "validation",
            "search_fields must be all or title_description",
        ));
    }
    let mut conditions = vec!["1 = 1".to_string()];
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    if !include_archived {
        conditions.push("p.archived = ?".into());
        args.push((archived as i64).into());
    }
    if let Some(recent) = p.get("recent") {
        if recent
            .as_bool()
            .ok_or_else(|| err("validation", "recent must be boolean"))?
        {
            conditions.push("p.last_used_at IS NOT NULL".into());
        }
    }
    for key in ["title", "category", "scene"] {
        if p.get(key).is_some() {
            conditions.push(format!("p.{key} = ?"));
            args.push(string(p, key)?.to_string().into());
        }
    }
    if p.get("favorite").is_some() {
        conditions.push("p.favorite = ?".into());
        args.push(
            (p["favorite"]
                .as_bool()
                .ok_or_else(|| err("validation", "favorite must be boolean"))? as i64)
                .into(),
        );
    }
    if p.get("tag").is_some() {
        conditions.push("EXISTS(SELECT 1 FROM json_each(p.data,'$.tags') WHERE value = ?)".into());
        args.push(string(p, "tag")?.to_string().into());
    }
    if p.get("query").is_some() {
        let raw_query = string(p, "query")?;
        let query = raw_query.trim();
        if raw_query.len() > 4096 || query.split_whitespace().count() > 64 {
            return Err(err(
                "validation",
                "Search query exceeds 4096 bytes or 64 terms",
            ));
        }
        if search_fields == "title_description" {
            for term in query.split_whitespace() {
                // Literal substrings support Chinese and word middles without
                // interpreting user-supplied %, _, quotes or FTS operators.
                conditions.push("(instr(lower(p.title), lower(?)) > 0 OR instr(lower(coalesce(json_extract(p.data, '$.description'), '')), lower(?)) > 0)".into());
                args.push(term.to_string().into());
                args.push(term.to_string().into());
            }
        } else if !query.is_empty() {
            let expression = query
                .split_whitespace()
                .map(|s| format!("\"{}\"*", s.replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(" AND ");
            conditions
                .push("p.id IN (SELECT id FROM prompts_fts WHERE prompts_fts MATCH ?)".into());
            args.push(expression.into());
        }
    }
    let filter = conditions.join(" AND ");
    let total: i64 = db.query_row(
        &format!("SELECT count(*) FROM prompts p WHERE {filter}"),
        rusqlite::params_from_iter(args.iter()),
        |r| r.get(0),
    )?;
    let order = match p
        .get("sort")
        .map(|_| string(p, "sort"))
        .transpose()?
        .unwrap_or("updated")
    {
        "updated" => "p.updated_at DESC,p.id",
        "recent" => "p.last_used_at DESC,p.updated_at DESC,p.id",
        "title" => "p.title COLLATE NOCASE,p.id",
        "manual" => "p.position",
        _ => {
            return Err(err(
                "validation",
                "sort must be updated, recent, title or manual",
            ))
        }
    };
    args.push(limit.into());
    args.push(offset.into());
    let mut st = db.prepare(&format!(
        "SELECT p.data FROM prompts p WHERE {filter} ORDER BY {order} LIMIT ? OFFSET ?"
    ))?;
    let rows = st.query_map(rusqlite::params_from_iter(args.iter()), |r| {
        r.get::<_, String>(0)
    })?;
    let mut bytes = 0usize;
    let mut items = vec![];
    for row in rows {
        let raw = row?;
        bytes = bytes.saturating_add(raw.len());
        if bytes > max_bytes {
            return Err(err(
                "response_too_large",
                "Prompt page exceeds the 16 MiB response budget; reduce limit or narrow filters",
            ));
        }
        items.push(serde_json::from_str::<Prompt>(&raw)?);
    }
    Ok(json!({"items":items,"total":total,"limit":limit,"offset":offset}))
}

pub(crate) fn pagination(p: &Value, maximum: i64) -> Result<(i64, i64)> {
    let limit = p
        .get("limit")
        .map(|v| {
            v.as_i64()
                .filter(|n| *n > 0)
                .ok_or_else(|| err("validation", "limit must be positive"))
        })
        .transpose()?
        .unwrap_or(50)
        .min(maximum);
    let offset = p
        .get("offset")
        .map(|v| {
            v.as_i64()
                .filter(|n| *n >= 0)
                .ok_or_else(|| err("validation", "offset must be nonnegative"))
        })
        .transpose()?
        .unwrap_or(0);

    Ok((limit, offset))
}

pub(crate) fn normalize_prompt_times(prompt: &mut Prompt) -> Result<()> {
    prompt.created_at = normalize_timestamp(&prompt.created_at)?;
    prompt.updated_at = normalize_timestamp(&prompt.updated_at)?;
    if let Some(stamp) = prompt.last_used_at.as_mut() {
        *stamp = normalize_timestamp(stamp)?;
    }
    Ok(())
}
