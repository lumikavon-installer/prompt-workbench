//! Shared offline-first prompt library. No transport or runtime network dependencies.
mod backup;
mod debug_validation;
use debug_validation::validate_debug_record;
mod models;
mod schema;
mod settings;
pub use settings::AppSettings;
mod store;
mod templates;
use backup::{export, import};
use chrono::Utc;
pub use models::Prompt;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Mutex,
};
use store::*;
pub use templates::{extract_variables, render_template};
use templates::{template_tokens, variable_counts};
use uuid::Uuid;

#[derive(Debug, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct AppError {
    pub code: String,
    pub message: String,
}
pub type Result<T> = std::result::Result<T, AppError>;
fn err(code: &str, message: impl Into<String>) -> AppError {
    AppError {
        code: code.into(),
        message: message.into(),
    }
}
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        err("database_error", e.to_string())
    }
}
impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        err("invalid_data", e.to_string())
    }
}
pub struct Engine {
    db: Mutex<Connection>,
}
fn next_revision(value: i64) -> Result<i64> {
    value
        .checked_add(1)
        .ok_or_else(|| err("validation", "Revision exhausted; duplicate this prompt"))
}
fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Nanos, true)
}
fn normalize_timestamp(value: &str) -> Result<String> {
    Ok(chrono::DateTime::parse_from_rfc3339(value)
        .map_err(|_| err("validation", "Timestamp must be RFC3339"))?
        .with_timezone(&Utc)
        .to_rfc3339_opts(chrono::SecondsFormat::Nanos, true))
}
fn uid() -> String {
    Uuid::new_v4().to_string()
}
fn string<'a>(p: &'a Value, key: &str) -> Result<&'a str> {
    p.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| err("validation", format!("{key} must be a string")))
}
fn required<'a>(p: &'a Value, key: &str) -> Result<&'a str> {
    let s = string(p, key)?;
    if s.trim().is_empty() {
        return Err(err("validation", format!("{key} cannot be empty")));
    }
    Ok(s)
}
impl Engine {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if path != Path::new(":memory:") {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    std::fs::create_dir_all(parent).map_err(|e| err("io_error", e.to_string()))?;
                }
            }
        }
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        schema::initialize(&mut db)?;
        Ok(Self { db: Mutex::new(db) })
    }
    pub fn dispatch(&self, method: &str, p: Value) -> Result<Value> {
        if !p.is_object() && !p.is_null() {
            return Err(err("validation", "params must be an object"));
        }
        let mut db = self
            .db
            .lock()
            .map_err(|_| err("internal", "Database lock unavailable"))?;
        match method {
            "settings.get" => Ok(serde_json::to_value(settings::get(&db)?)?),
            "settings.set" => Ok(serde_json::to_value(settings::set(&mut db, &p)?)?),
            "prompts.list" => list(&db, &p),
            "prompts.get" => Ok(serde_json::to_value(get(&db, required(&p, "id")?)?)?),
            "prompts.create" => {
                let mut item = new_prompt(&p)?;
                item.variables = extract_variables(&item.body);
                let tx = db.transaction()?;
                save(&tx, &item)?;
                tx.commit()?;
                Ok(json!(item))
            }
            "prompts.touch" => {
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let mut item = get(&tx, required(&p, "id")?)?;
                item.last_used_at = Some(now());
                save(&tx, &item)?;
                tx.commit()?;
                Ok(json!(item))
            }
            "prompts.update" | "prompts.archive" | "prompts.restore" => {
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let mut item = get(&tx, required(&p, "id")?)?;
                check_revision(&item, &p, true)?;
                snapshot(&tx, &item)?;
                if method == "prompts.update" {
                    patch(&mut item, &p)?;
                } else if method == "prompts.archive" {
                    item.archived = true;
                } else if method == "prompts.restore" {
                    item.archived = false;
                }
                item.revision = next_revision(item.revision)?;
                item.updated_at = now();
                item.variables = extract_variables(&item.body);
                save(&tx, &item)?;
                tx.commit()?;
                Ok(json!(item))
            }
            "prompts.delete" => {
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let item = get(&tx, required(&p, "id")?)?;
                check_revision(&item, &p, true)?;
                tx.execute("DELETE FROM prompts_fts WHERE id=?1", [&item.id])?;
                tx.execute("DELETE FROM debug_runs WHERE prompt_id=?1", [&item.id])?;
                tx.execute(
                    "DELETE FROM optimization_undo WHERE prompt_id=?1",
                    [&item.id],
                )?;
                tx.execute("DELETE FROM prompts WHERE id=?1", [&item.id])?;
                tx.commit()?;
                Ok(json!({"deleted":true}))
            }
            "prompts.duplicate" => {
                let mut item = get(&db, required(&p, "id")?)?;
                item.id = uid();
                let mut title = item.title.clone();
                while title.len() > 493 {
                    title.pop();
                }
                item.title = format!("{title} (copy)");
                item.revision = 1;
                item.created_at = now();
                item.updated_at = item.created_at.clone();
                item.archived = false;
                item.last_used_at = None;
                let tx = db.transaction()?;
                save(&tx, &item)?;
                tx.commit()?;
                Ok(json!(item))
            }
            "versions.list" => {
                let id = required(&p, "id")?;
                get(&db, id)?;
                let (limit, offset) = pagination(&p, 200)?;
                let total: i64 = db.query_row(
                    "SELECT count(*) FROM versions WHERE prompt_id=?1",
                    [id],
                    |r| r.get(0),
                )?;
                let mut statement=db.prepare("SELECT id,revision,json_extract(snapshot,'$.title'),created_at FROM versions WHERE prompt_id=?1 ORDER BY revision DESC,id LIMIT ?2 OFFSET ?3")?;
                let rows = statement.query_map(params![id, limit, offset], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                })?;
                let mut items = vec![];
                for row in rows {
                    let (version_id, revision, title, created_at) = row?;
                    items.push(json!({"id":version_id,"prompt_id":id,"revision":revision,"title":title,"created_at":created_at}));
                }
                Ok(json!({"items":items,"total":total,"limit":limit,"offset":offset}))
            }
            "versions.get" => {
                let id = required(&p, "id")?;
                let version_id = required(&p, "version_id")?;
                let row:Option<(i64,String,String)>=db.query_row("SELECT revision,snapshot,created_at FROM versions WHERE id=?1 AND prompt_id=?2",params![version_id,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
                let (revision, snapshot, created_at) =
                    row.ok_or_else(|| err("not_found", "Version not found"))?;
                Ok(
                    json!({"id":version_id,"prompt_id":id,"revision":revision,"snapshot":serde_json::from_str::<Value>(&snapshot)?,"created_at":created_at}),
                )
            }
            "versions.restore" => {
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let old = get(&tx, required(&p, "id")?)?;
                check_revision(&old, &p, true)?;
                let raw: Option<String> = tx
                    .query_row(
                        "SELECT snapshot FROM versions WHERE id=?1 AND prompt_id=?2",
                        params![required(&p, "version_id")?, old.id],
                        |r| r.get(0),
                    )
                    .optional()?;
                let mut item: Prompt = serde_json::from_str(
                    &raw.ok_or_else(|| err("not_found", "Version not found"))?,
                )?;
                snapshot(&tx, &old)?;
                item.last_used_at = old.last_used_at.clone();
                item.revision = next_revision(old.revision)?;
                item.updated_at = now();
                save(&tx, &item)?;
                tx.commit()?;
                Ok(json!(item))
            }
            "categories.list" => {
                let mut st =
                    db.prepare("SELECT name FROM categories ORDER BY name COLLATE NOCASE")?;
                let items = st
                    .query_map([], |r| r.get::<_, String>(0))?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                Ok(json!({"items":items}))
            }
            "categories.create" => {
                let name = required(&p, "name")?.trim();
                if name.len() > 200 {
                    return Err(err("validation", "Category too long"));
                }
                db.execute("INSERT OR IGNORE INTO categories(name) VALUES(?1)", [name])?;
                Ok(json!({"name":name}))
            }
            "categories.rename" | "categories.delete" => {
                let name = required(&p, "name")?;
                let new_name = if method == "categories.rename" {
                    required(&p, "new_name")?.trim()
                } else {
                    ""
                };
                if new_name.len() > 200 {
                    return Err(err("validation", "Category too long"));
                }
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                if !new_name.is_empty() {
                    tx.execute(
                        "INSERT OR IGNORE INTO categories(name) VALUES(?1)",
                        [new_name],
                    )?;
                }
                let raw = {
                    let mut st = tx.prepare("SELECT data FROM prompts WHERE category=?1")?;
                    let rows = st
                        .query_map([name], |r| r.get::<_, String>(0))?
                        .collect::<std::result::Result<Vec<_>, _>>()?;
                    rows
                };
                for raw in raw {
                    let mut item: Prompt = serde_json::from_str(&raw)?;
                    snapshot(&tx, &item)?;
                    item.category = new_name.into();
                    item.revision = next_revision(item.revision)?;
                    item.updated_at = now();
                    save(&tx, &item)?;
                }
                if name != new_name {
                    tx.execute("DELETE FROM categories WHERE name=?1", [name])?;
                }
                tx.commit()?;
                Ok(json!({"name":new_name,"deleted":method=="categories.delete"}))
            }
            "render" => {
                let body = body_input(&db, &p)?;
                render_template(&body, p.get("variables").unwrap_or(&json!({})))
            }
            "debug.run" => {
                let started = std::time::Instant::now();
                let item = get(&db, required(&p, "id")?)?;
                let rendered =
                    render_template(&item.body, p.get("variables").unwrap_or(&json!({})))?;
                if rendered["missing"]
                    .as_array()
                    .is_some_and(|v| !v.is_empty())
                {
                    return Err(err(
                        "missing_variables",
                        format!("Provide values for {}", rendered["missing"]),
                    ));
                }
                let run = json!({"id":uid(),"prompt_id":item.id,"prompt_revision":item.revision,"rendered":rendered["text"],"mode":"preview","elapsed_ms":started.elapsed().as_millis() as u64,"input":{"kind":"text","variables":p.get("variables").cloned().unwrap_or(json!({}))},"created_at":now(),"notice":"Local template preview; no model was called."});
                tx_save_debug(&db, &run)?;
                Ok(run)
            }
            "debug.save" => {
                let prompt_id = required(&p, "prompt_id")?;
                get(&db, prompt_id)?;
                let kind = required(&p, "kind")?;
                if kind != "text" && kind != "image" {
                    return Err(err("validation", "kind must be text or image"));
                }
                let revision = p
                    .get("prompt_revision")
                    .and_then(Value::as_i64)
                    .ok_or_else(|| err("validation", "prompt_revision required"))?;
                let rendered = string(&p, "rendered")?;
                if p.get("elapsed_ms").is_some_and(|v| v.as_u64().is_none()) {
                    return Err(err("validation", "elapsed_ms must be nonnegative integer"));
                }
                let parameters = p.get("parameters").cloned().unwrap_or(json!({}));
                let result = p.get("result").cloned().unwrap_or(json!({}));
                if !parameters.is_object() || !result.is_object() {
                    return Err(err("validation", "parameters and result must be objects"));
                }
                let run = json!({"id":uid(),"prompt_id":prompt_id,"prompt_revision":revision,"rendered":rendered,"kind":kind,"mode":"provider","parameters":parameters,"result":result,"error":p.get("error"),"elapsed_ms":p.get("elapsed_ms").and_then(Value::as_u64).unwrap_or(0),"created_at":now()});
                tx_save_debug(&db, &run)?;
                Ok(run)
            }
            "debug.list" => {
                let id = p.get("id").map(|_| required(&p, "id")).transpose()?;
                let (limit, offset) = pagination(&p, 200)?;
                let total: i64 = db.query_row(
                    "SELECT count(*) FROM debug_runs WHERE (?1 IS NULL OR prompt_id=?1)",
                    [id],
                    |r| r.get(0),
                )?;
                let mut st=db.prepare("SELECT json_object('id',id,'prompt_id',prompt_id,'created_at',created_at,'prompt_revision',json_extract(data,'$.prompt_revision'),'mode',json_extract(data,'$.mode'),'kind',json_extract(data,'$.kind'),'elapsed_ms',json_extract(data,'$.elapsed_ms'),'error',CASE WHEN json_type(data,'$.error')='object' THEN json_object('code',substr(json_extract(data,'$.error.code'),1,256),'message',substr(json_extract(data,'$.error.message'),1,2048)) ELSE NULL END,'rendered',substr(json_extract(data,'$.rendered'),1,2048),'summary',json('true')) FROM debug_runs WHERE (?1 IS NULL OR prompt_id=?1) ORDER BY created_at DESC,id LIMIT ?2 OFFSET ?3")?;
                let raw = st
                    .query_map(params![id, limit, offset], |r| r.get::<_, String>(0))?
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                let items = raw
                    .into_iter()
                    .map(|raw| serde_json::from_str::<Value>(&raw))
                    .collect::<std::result::Result<Vec<_>, _>>()?;
                Ok(json!({"items":items,"total":total,"limit":limit,"offset":offset}))
            }
            "debug.get" => {
                let raw: Option<String> = db
                    .query_row(
                        "SELECT data FROM debug_runs WHERE id=?1",
                        [required(&p, "id")?],
                        |r| r.get(0),
                    )
                    .optional()?;
                Ok(serde_json::from_str(
                    &raw.ok_or_else(|| err("not_found", "Debug run not found"))?,
                )?)
            }
            "optimize" => {
                let body = body_input(&db, &p)?;
                template_tokens(&body)?;
                let constraints: Vec<String> =
                    serde_json::from_value(p.get("constraints").cloned().unwrap_or(json!([])))?;
                let normalized = body.replace("\r\n", "\n");
                let optimized = if constraints.iter().any(|c| !normalized.contains(c)) {
                    body.clone()
                } else {
                    normalized
                };
                for constraint in &constraints {
                    if !body.contains(constraint) {
                        return Err(err(
                            "validation",
                            "Protected constraint must appear in original text",
                        ));
                    }
                }
                let changes = if body == optimized {
                    vec!["No safe formatting changes identified"]
                } else {
                    vec!["Normalized Windows line endings; all content and whitespace preserved"]
                };
                let result = json!({"id":uid(),"original":body,"optimized":optimized,"mode":"rule_based","changes":changes,"constraints":constraints,"variables":extract_variables(&body),"notice":"Deterministic offline formatting pass. Meaning, instructions and variables are preserved; no model was called."});
                db.execute(
                    "INSERT INTO optimizations VALUES(?1,?2)",
                    params![result["id"].as_str(), result.to_string()],
                )?;
                Ok(result)
            }
            "optimization.register" => {
                let original = string(&p, "original")?;
                let optimized = string(&p, "optimized")?;
                if optimized.trim().is_empty() {
                    return Err(err("validation", "Provider optimization cannot be empty"));
                }
                if original.len() > 1_000_000 || optimized.len() > 1_000_000 {
                    return Err(err("validation", "Optimization content exceeds limit"));
                }
                template_tokens(original)?;
                template_tokens(optimized)?;
                if variable_counts(original) != variable_counts(optimized) {
                    return Err(err(
                        "validation",
                        "Optimization must preserve every variable and occurrence count",
                    ));
                }
                let constraints: Vec<String> =
                    serde_json::from_value(p.get("constraints").cloned().unwrap_or(json!([])))?;
                for constraint in &constraints {
                    if !original.contains(constraint) || !optimized.contains(constraint) {
                        return Err(err("validation","Protected constraints must appear unchanged in original and optimized text"));
                    }
                }
                if let Some(id) = p.get("id").and_then(Value::as_str) {
                    let item = get(&db, id)?;
                    if item.body != original {
                        return Err(err(
                            "conflict",
                            "Optimization original does not match current prompt",
                        ));
                    }
                }
                let result = json!({"id":uid(),"original":original,"optimized":optimized,"mode":"provider","changes":p.get("changes").cloned().unwrap_or(json!([])),"constraints":constraints,"variables":extract_variables(original)});
                db.execute(
                    "INSERT INTO optimizations VALUES(?1,?2)",
                    params![result["id"].as_str(), result.to_string()],
                )?;
                Ok(result)
            }
            "optimization.apply" => {
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let mut item = get(&tx, required(&p, "id")?)?;
                check_revision(&item, &p, true)?;
                let raw: Option<String> = tx
                    .query_row(
                        "SELECT data FROM optimizations WHERE id=?1",
                        [required(&p, "optimization_id")?],
                        |r| r.get(0),
                    )
                    .optional()?;
                let op: Value = serde_json::from_str(
                    &raw.ok_or_else(|| err("not_found", "Optimization not found"))?,
                )?;
                if op["original"].as_str() != Some(&item.body) {
                    return Err(err(
                        "conflict",
                        "Prompt changed since optimization; generate a new optimization",
                    ));
                }
                snapshot(&tx, &item)?;
                tx.execute("INSERT INTO optimization_undo VALUES(?1,?2,?3) ON CONFLICT(prompt_id) DO UPDATE SET body=excluded.body,applied_revision=excluded.applied_revision",params![item.id,item.body,item.revision+1])?;
                item.body = string(&op, "optimized")?.into();
                item.revision = next_revision(item.revision)?;
                item.updated_at = now();
                item.variables = extract_variables(&item.body);
                save(&tx, &item)?;
                tx.commit()?;
                Ok(json!(item))
            }
            "optimization.undo" | "undo" => {
                let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let mut item = get(&tx, required(&p, "id")?)?;
                check_revision(&item, &p, true)?;
                let undo: Option<(String, i64)> = tx
                    .query_row(
                        "SELECT body,applied_revision FROM optimization_undo WHERE prompt_id=?1",
                        [&item.id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                let (body, revision) =
                    undo.ok_or_else(|| err("not_found", "No optimization to undo"))?;
                if revision != item.revision {
                    return Err(err(
                        "conflict",
                        "Prompt changed after optimization; use version history to restore",
                    ));
                }
                snapshot(&tx, &item)?;
                item.body = body;
                item.revision = next_revision(item.revision)?;
                item.updated_at = now();
                item.variables = extract_variables(&item.body);
                save(&tx, &item)?;
                tx.execute(
                    "DELETE FROM optimization_undo WHERE prompt_id=?1",
                    [&item.id],
                )?;
                tx.commit()?;
                Ok(json!(item))
            }
            "backup.export" => {
                let tx = db.transaction()?;
                let result = export(&tx)?;
                tx.commit()?;
                Ok(result)
            }
            "backup.import" => import(&mut db, &p),
            _ => Err(err("unknown_method", format!("Unknown method: {method}"))),
        }
    }
}
#[cfg(test)]
mod tests;
