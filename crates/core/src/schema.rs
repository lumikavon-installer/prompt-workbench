use crate::{err, Result};
use rusqlite::Connection;

const CURRENT_VERSION: i64 = 5;

#[cfg(test)]
pub(crate) const REMOVE_ORDER_COLUMNS: &str = "DROP INDEX prompts_position;
DROP INDEX categories_position;
ALTER TABLE prompts DROP COLUMN position;
ALTER TABLE categories DROP COLUMN position;";

/// Check integrity and compatibility before any migration or persistent PRAGMA.
pub(crate) fn initialize(db: &mut Connection) -> Result<()> {
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if !(0..=CURRENT_VERSION).contains(&version) {
        return Err(err("unsupported_schema", format!("Database version {version} is newer than supported version {CURRENT_VERSION}; no changes were made")));
    }
    let check: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if check != "ok" {
        return Err(err(
            "database_corrupt",
            format!("Database integrity check failed: {check}"),
        ));
    }
    db.execute_batch("PRAGMA foreign_keys=ON;")?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    // Another process may have completed a migration after our initial check.
    // Only the version read under the write lock determines migration work.
    let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if !(0..=CURRENT_VERSION).contains(&version) {
        return Err(err(
            "unsupported_schema",
            format!("Database version {version} is unsupported; no changes were made"),
        ));
    }
    if version == 0 {
        let table_count: i64 = tx.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )?;
        if table_count != 0 {
            return Err(err(
                "unsupported_schema",
                "Unrecognized database without a schema version; no changes were made",
            ));
        }
        tx.execute_batch("CREATE TABLE prompts(id TEXT PRIMARY KEY,title TEXT NOT NULL,body TEXT NOT NULL,category TEXT NOT NULL,scene TEXT NOT NULL,favorite INTEGER NOT NULL,archived INTEGER NOT NULL,updated_at TEXT NOT NULL,data TEXT NOT NULL);
CREATE TABLE versions(id TEXT PRIMARY KEY,prompt_id TEXT NOT NULL REFERENCES prompts(id) ON DELETE CASCADE,revision INTEGER NOT NULL,snapshot TEXT NOT NULL,created_at TEXT NOT NULL);
CREATE INDEX version_prompt ON versions(prompt_id,revision);
CREATE TABLE categories(name TEXT PRIMARY KEY);
CREATE TABLE debug_runs(id TEXT PRIMARY KEY,prompt_id TEXT NOT NULL,data TEXT NOT NULL,created_at TEXT NOT NULL);
CREATE INDEX debug_prompt ON debug_runs(prompt_id,created_at);
CREATE TABLE optimizations(id TEXT PRIMARY KEY,data TEXT NOT NULL);
CREATE TABLE optimization_undo(prompt_id TEXT PRIMARY KEY,body TEXT NOT NULL,applied_revision INTEGER NOT NULL);")?;
    }
    if version < 2 {
        tx.execute_batch("ALTER TABLE prompts ADD COLUMN last_used_at TEXT;
CREATE INDEX prompts_updated ON prompts(archived,updated_at DESC);
CREATE INDEX prompts_recent ON prompts(archived,last_used_at DESC);
CREATE INDEX prompts_category ON prompts(category,archived);
DROP TABLE IF EXISTS prompts_fts;
CREATE VIRTUAL TABLE prompts_fts USING fts5(id UNINDEXED,title,body,category,scene,description,tags);
INSERT INTO prompts_fts(id,title,body,category,scene,description,tags) SELECT id,title,body,category,scene,coalesce(json_extract(data,'$.description'),''),coalesce(json_extract(data,'$.tags'),'[]') FROM prompts;
PRAGMA user_version=2;")?;
    }
    if version < 3 {
        normalize_stored_timestamps(&tx)?;
        tx.execute_batch("PRAGMA user_version=3;")?;
    }
    if version < 4 {
        tx.execute_batch(
            "CREATE TABLE app_settings (id INTEGER PRIMARY KEY CHECK(id=1), data TEXT NOT NULL);
CREATE TABLE settings_migrations (name TEXT PRIMARY KEY);
PRAGMA user_version=4;",
        )?;
    }
    if version < 5 {
        tx.execute_batch(
            "ALTER TABLE prompts ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
ALTER TABLE categories ADD COLUMN position INTEGER NOT NULL DEFAULT 0;
WITH ranked AS (SELECT id, row_number() OVER (ORDER BY updated_at DESC,id) AS position FROM prompts)
UPDATE prompts SET position=ranked.position FROM ranked WHERE prompts.id=ranked.id;
WITH ranked AS (SELECT name, row_number() OVER (ORDER BY name COLLATE NOCASE,name) AS position FROM categories)
UPDATE categories SET position=ranked.position FROM ranked WHERE categories.name=ranked.name;
CREATE INDEX prompts_position ON prompts(position);
CREATE INDEX categories_position ON categories(position);
PRAGMA user_version=5;",
        )?;
    }
    tx.commit()?;
    enable_wal(db)?;
    Ok(())
}

/// Journal-mode switches can return SQLITE_BUSY immediately despite busy_timeout.
/// Retry this transient condition within a deadline; never silently skip WAL.
fn enable_wal(db: &Connection) -> Result<()> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match db.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0)) {
            Ok(mode) if mode.eq_ignore_ascii_case("wal") || mode.eq_ignore_ascii_case("memory") => {
                return Ok(())
            }
            Ok(mode) => {
                return Err(err(
                    "database_error",
                    format!("Could not enable WAL journal mode; SQLite returned {mode}"),
                ))
            }
            Err(rusqlite::Error::SqliteFailure(ref failure, _))
                if matches!(
                    failure.code,
                    rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
                ) && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(std::time::Duration::from_millis(25))
            }
            Err(error) => return Err(error.into()),
        }
    }
}

fn normalize_stored_timestamps(tx: &rusqlite::Transaction<'_>) -> Result<()> {
    use crate::{normalize_prompt_times, normalize_timestamp, Prompt};
    for table in ["prompts", "versions", "debug_runs"] {
        let ids = {
            let mut st = tx.prepare(&format!("SELECT id FROM {table}"))?;
            let rows = st
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            rows
        };
        for id in ids {
            if table == "prompts" {
                let raw: String =
                    tx.query_row("SELECT data FROM prompts WHERE id=?1", [&id], |r| r.get(0))?;
                let mut prompt: Prompt = serde_json::from_str(&raw)?;
                normalize_prompt_times(&mut prompt)?;
                tx.execute(
                    "UPDATE prompts SET data=?1,updated_at=?2,last_used_at=?3 WHERE id=?4",
                    rusqlite::params![
                        serde_json::to_string(&prompt)?,
                        prompt.updated_at,
                        prompt.last_used_at,
                        id
                    ],
                )?;
            } else if table == "versions" {
                let (raw, stamp): (String, String) = tx.query_row(
                    "SELECT snapshot,created_at FROM versions WHERE id=?1",
                    [&id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                let mut prompt: Prompt = serde_json::from_str(&raw)?;
                normalize_prompt_times(&mut prompt)?;
                tx.execute(
                    "UPDATE versions SET snapshot=?1,created_at=?2 WHERE id=?3",
                    rusqlite::params![
                        serde_json::to_string(&prompt)?,
                        normalize_timestamp(&stamp)?,
                        id
                    ],
                )?;
            } else {
                let (raw, stamp): (String, String) = tx.query_row(
                    "SELECT data,created_at FROM debug_runs WHERE id=?1",
                    [&id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                let mut run: serde_json::Value = serde_json::from_str(&raw)?;
                let stamp = normalize_timestamp(&stamp)?;
                run["created_at"] = serde_json::json!(stamp);
                tx.execute(
                    "UPDATE debug_runs SET data=?1,created_at=?2 WHERE id=?3",
                    rusqlite::params![serde_json::to_string(&run)?, stamp, id],
                )?;
            }
        }
    }
    Ok(())
}
