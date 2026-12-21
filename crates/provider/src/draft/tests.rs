use super::*;
#[path = "../../test_support/loopback.rs"]
mod loopback;
use loopback::server;
use std::{fs, net::TcpListener, time::Duration};

fn fixture() -> (tempfile::TempDir, Provider) {
    let dir = tempfile::tempdir().unwrap();
    let p = Provider::with_config_path(dir.path(), dir.path().join("ai.yml")).unwrap();
    p.engine
        .dispatch(
            "settings.set",
            json!({"timeoutMs":4321,"maxRetries":2,"imageModel":"saved-image"}),
        )
        .unwrap();
    (dir, p)
}

fn draft(url: &str) -> Value {
    json!({"baseUrl":url,"model":"draft-model","apiKey":" fake-draft-key ","timeoutMs":1000,"maxRetries":0,"consent":true})
}
fn saved(p: &Provider, url: &str) {
    fs::write(&p.path, format!("# preserve these bytes\nbase_url: '{url}/'\nmodel: saved-model\napi_key: fake-saved-key\nextra: [1, 2]\n")).unwrap();
}
type Snapshot = (
    Option<Vec<u8>>,
    Value,
    Vec<u8>,
    Option<Vec<u8>>,
    Vec<String>,
);
fn snapshot(p: &Provider) -> Snapshot {
    let dir = p.path.parent().unwrap();
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    (
        fs::read(&p.path).ok(),
        serde_json::to_value(p.engine.settings().unwrap()).unwrap(),
        fs::read(dir.join("prompts.sqlite3")).unwrap(),
        fs::read(dir.join("prompts.sqlite3-wal")).ok(),
        names,
    )
}

#[test]
fn draft_request_uses_draft_values_without_mutation() {
    let (_dir, p) = fixture();
    saved(&p, "https://saved.invalid/v1");
    let (url, rx, handle) = server(
        200,
        r#"{"choices":[{"message":{"content":"OK fake-response-secret"}}]}"#,
    );
    let before = snapshot(&p);
    let mut params = draft(&format!(" {url}/// "));
    params["model"] = json!("draft-model");
    let result = p.dispatch("provider.test", params).unwrap();
    assert_eq!(result["ok"], true);
    assert_eq!(result["model"], "draft-model");
    assert!(result["elapsedMs"].is_u64());
    assert_eq!(result.as_object().unwrap().len(), 3);
    assert!(!result.to_string().contains("fake-"));
    let request = rx.recv_timeout(Duration::from_secs(3)).unwrap();
    handle.join().unwrap();
    assert!(request.starts_with("POST /draft/v1/chat/completions "));
    assert!(request
        .to_lowercase()
        .contains("authorization: bearer fake-draft-key\r\n"));
    assert!(!request.contains("fake-saved-key"));
    let body: Value = serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body["model"], "draft-model");
    assert_eq!(body["max_tokens"], 8);
    assert_eq!(snapshot(&p), before);
}

#[test]
fn saved_secret_fallback_requires_exact_normalized_url() {
    for blank in [None, Some(""), Some("   ")] {
        let (_dir, p) = fixture();
        let (url, rx, handle) = server(200, r#"{"choices":[{"message":{"content":"OK"}}]}"#);
        saved(&p, &url);
        let before = snapshot(&p);
        let mut params = draft(&format!(" {url}/ "));
        params.as_object_mut().unwrap().remove("apiKey");
        if let Some(key) = blank {
            params["apiKey"] = json!(key);
        }
        p.dispatch("provider.test", params.clone()).unwrap();
        assert!(rx
            .recv_timeout(Duration::from_secs(3))
            .unwrap()
            .contains("fake-saved-key"));
        handle.join().unwrap();
        for changed in [
            format!("{url}/other"),
            url.replace("127.0.0.1", "localhost"),
        ] {
            params["baseUrl"] = json!(changed);
            assert_eq!(
                p.dispatch("provider.test", params.clone())
                    .unwrap_err()
                    .code,
                "NEW_KEY_REQUIRED"
            );
        }
        assert_eq!(snapshot(&p), before);
    }
}

#[test]
fn consent_and_strict_fields_rejected_without_writes_or_network() {
    let (_dir, p) = fixture();
    fs::write(&p.path, "ai: [corrupt fake-saved-key").unwrap();
    let before = snapshot(&p);
    for consent in [Value::Null, json!(false), json!("true"), json!(1)] {
        let mut params = draft("http://127.0.0.1:1/v1");
        params["consent"] = consent;
        assert_eq!(
            p.dispatch("provider.test", params).unwrap_err().code,
            "CONSENT_REQUIRED"
        );
    }
    for params in [json!({}), json!([]), Value::Null] {
        assert_eq!(
            p.dispatch("provider.test", params).unwrap_err().code,
            "CONSENT_REQUIRED"
        );
    }
    for (field, value) in [
        ("baseUrl", json!(3)),
        ("model", json!(false)),
        ("model", json!(" ")),
        ("model", json!("bad\nmodel")),
        ("model", json!("x".repeat(257))),
        ("apiKey", json!(null)),
        ("apiKey", json!(42)),
        ("apiKey", json!("fake\nkey")),
        ("apiKey", json!("x".repeat(8193))),
        ("clearApiKey", json!("true")),
        ("clearApiKey", json!(true)),
        ("timeoutMs", json!(null)),
        ("timeoutMs", json!(999)),
        ("timeoutMs", json!(180001)),
        ("timeoutMs", json!(1.5)),
        ("timeoutMs", json!("1000")),
        ("maxRetries", json!(-1)),
        ("maxRetries", json!(3)),
        ("maxRetries", json!(null)),
        ("imageModel", json!("not-allowed")),
        ("prompt", json!("not-allowed")),
        ("baseUrl", json!("http://example.invalid/v1")),
        ("baseUrl", json!("https://user:fake-key@example.invalid")),
        ("baseUrl", json!("https://example.invalid?key=fake-key")),
        ("baseUrl", json!("https://example.invalid/#fake-key")),
    ] {
        let mut params = draft("http://127.0.0.1:1/v1");
        params[field] = value;
        let error = p.dispatch("provider.test", params).unwrap_err();
        assert_eq!(error.code, "INVALID_INPUT", "{field}");
        assert!(!error.to_string().contains("fake-"));
    }
    for field in ["baseUrl", "model"] {
        let mut params = draft("http://127.0.0.1:1/v1");
        params.as_object_mut().unwrap().remove(field);
        assert_eq!(
            p.dispatch("provider.test", params).unwrap_err().code,
            "INVALID_INPUT"
        );
    }
    assert_eq!(snapshot(&p), before);
}

#[test]
fn missing_corrupt_and_clear_never_mutate_saved_secret() {
    for contents in [None, Some("ai: [corrupt fake-saved-key")] {
        let (_dir, p) = fixture();
        if let Some(contents) = contents {
            fs::write(&p.path, contents).unwrap();
        }
        let before = snapshot(&p);
        let mut fallback = draft(&Settings::default().base_url);
        fallback.as_object_mut().unwrap().remove("apiKey");
        assert_eq!(
            p.dispatch("provider.test", fallback.clone())
                .unwrap_err()
                .code,
            if contents.is_some() {
                "INVALID_SETTINGS"
            } else {
                "PROVIDER_NOT_CONFIGURED"
            }
        );
        fallback["clearApiKey"] = json!(true);
        assert_eq!(
            p.dispatch("provider.test", fallback).unwrap_err().code,
            "PROVIDER_NOT_CONFIGURED"
        );
        let (url, rx, handle) = server(200, r#"{"choices":[{"message":{"content":"OK"}}]}"#);
        p.dispatch("provider.test", draft(&url)).unwrap();
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        handle.join().unwrap();
        assert_eq!(snapshot(&p), before);
    }
    let (_dir, p) = fixture();
    saved(&p, "https://saved.invalid/v1");
    let before = snapshot(&p);
    let mut params = draft("https://saved.invalid/v1");
    params["apiKey"] = json!(" ");
    params["clearApiKey"] = json!(true);
    assert_eq!(
        p.dispatch("provider.test", params).unwrap_err().code,
        "PROVIDER_NOT_CONFIGURED"
    );
    assert_eq!(snapshot(&p), before);
}

#[test]
fn provider_failures_are_redacted_and_read_only() {
    let (_dir, p) = fixture();
    saved(&p, "https://saved.invalid/v1");
    let before = snapshot(&p);
    for (status, body, code) in [
        (401, "fake-draft-key raw secret", "PROVIDER_AUTH_ERROR"),
        (500, "fake-draft-key raw secret", "PROVIDER_HTTP_ERROR"),
        (200, "fake-draft-key raw secret", "INVALID_PROVIDER_OUTPUT"),
        (
            200,
            r#"{"choices":[{"message":{"content":" "}}]}"#,
            "INVALID_PROVIDER_OUTPUT",
        ),
        (200, "{}", "INVALID_PROVIDER_OUTPUT"),
    ] {
        let (url, rx, handle) = server(status, body);
        let error = p.dispatch("provider.test", draft(&url)).unwrap_err();
        assert_eq!(error.code, code);
        assert!(!error.to_string().contains("fake-"));
        assert!(!error.to_string().contains("raw secret"));
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        handle.join().unwrap();
        assert_eq!(snapshot(&p), before);
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    drop(listener);
    let error = p.dispatch("provider.test", draft(&url)).unwrap_err();
    assert!(matches!(
        error.code.as_str(),
        "NETWORK_ERROR" | "PROVIDER_TIMEOUT"
    ));
    assert!(!error.to_string().contains("fake-"));
    assert_eq!(snapshot(&p), before);
}
