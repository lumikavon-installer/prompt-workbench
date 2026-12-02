//! Real local SQLite volume smoke test; no socket, provider or GUI substitution.
use prompt_core::Engine;
use serde_json::json;
use std::time::Instant;
#[test]
fn indexed_pagination_with_1500_persisted_prompts() {
    let dir = tempfile::tempdir().unwrap();
    let db = Engine::open(dir.path().join("volume.sqlite3")).unwrap();
    let start = Instant::now();
    for i in 0..1500 {
        db.dispatch("prompts.create",json!({"title":format!("Search benchmark {i:04}"),"body":"repeatable local corpus ".repeat(40),"tags":[format!("batch{}",i%10)],"category":"volume"})).unwrap();
    }
    let imported = start.elapsed();
    drop(db);
    let db = Engine::open(dir.path().join("volume.sqlite3")).unwrap();
    let start = Instant::now();
    let page = db.dispatch("prompts.list",json!({"query":"benchmark","category":"volume","tag":"batch3","limit":25,"offset":25,"sort":"title"})).unwrap();
    assert_eq!(page["total"], 150);
    assert_eq!(page["items"].as_array().unwrap().len(), 25);
    assert_eq!(page["items"][0]["title"], "Search benchmark 0253");
    println!(
        "1500 real persisted rows: insertion {:?}; filtered indexed page {:?}",
        imported,
        start.elapsed()
    );
}
