//! App dispatch coverage and opt-in AF_UNIX runtime tests.
use prompt_transport::{call, App, Request, Server, VERSION};
use serde_json::json;
use std::{sync::Arc, time::Duration};
#[path = "../../provider/test_support/loopback.rs"]
mod loopback;

fn app() -> (tempfile::TempDir, Arc<App>) {
    let dir = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let app = Arc::new(
        App::open_with_config_path(dir.path().to_path_buf(), dir.path().join("ai.yml")).unwrap(),
    );
    (dir, app)
}
fn request(method: &str, params: serde_json::Value) -> Request {
    Request {
        version: VERSION,
        id: "integration".into(),
        method: method.into(),
        params,
    }
}

#[test]
fn smart_creation_persists_valid_prompt_and_category_only() {
    let (dir, app) = app();
    let config_path = dir.path().join("ai.yml");
    std::fs::write(&config_path, "invalid: [").unwrap();
    for (params, code) in [
        (json!({"requirements":"Make a prompt"}), "CONSENT_REQUIRED"),
        (
            json!({"requirements":"Make a prompt","consent":"true"}),
            "CONSENT_REQUIRED",
        ),
        (
            json!({"requirements":" \n ","consent":true}),
            "INVALID_INPUT",
        ),
        (json!({"requirements":true,"consent":true}), "INVALID_INPUT"),
        (
            json!({"requirements":"界".repeat(5462),"consent":true}),
            "INVALID_INPUT",
        ),
    ] {
        assert_eq!(
            app.dispatch("provider.create_prompt", params)
                .unwrap_err()
                .code,
            code
        );
    }

    let local = app
        .dispatch("prompts.create", json!({"title":"Private title","body":"Private body","category":"Research","tags":["Private tag"]}))
        .unwrap();
    let requirements = "写一个绘画提示词，保留 {{主题}}";
    let params = json!({"requirements":requirements,"consent":true});
    let expected = json!({
        "title":"主题插图", "body":"绘制一幅表现 {{主题}} 的插图。", "description":"用于生成主题插图。",
        "scene":"image", "category":"插画", "tags":["插图", "绘画"]
    });
    let mut generated = expected.clone();
    for key in ["title", "body", "description", "category"] {
        generated[key] = json!(format!(" {} \n", expected[key].as_str().unwrap()));
    }
    generated["tags"] = json!([" 绘画 ", " 插图 "]);
    let mut malformed = expected.clone();
    malformed["category"] = json!("Rejected category");
    malformed["body"] = json!("Keep {{主题}} and {{unmatched private output");
    let mut extra_field = expected.clone();
    extra_field["category"] = json!("Rejected category");
    extra_field["favorite"] = json!(true);

    for (content, valid) in [
        (format!("```json\n{generated}\n```"), true),
        (malformed.to_string(), false),
        (extra_field.to_string(), false),
    ] {
        let response = json!({"choices":[{"message":{"content":content}}]}).to_string();
        let (url, received, worker) = loopback::server(200, &response);
        std::fs::write(
            &config_path,
            format!("base_url: '{url}'\nmodel: fixture-model\napi_key: fixture-key\n"),
        )
        .unwrap();
        let categories_before = app.dispatch("categories.list", json!({})).unwrap();
        let result = app.dispatch("provider.create_prompt", params.clone());

        let request = received.recv_timeout(Duration::from_secs(3)).unwrap();
        worker.join().unwrap();
        assert!(request.starts_with("POST /draft/v1/chat/completions "));
        let sent: serde_json::Value =
            serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(sent["model"], "fixture-model");
        assert_eq!(sent["messages"][0]["role"], "system");
        assert!(!sent["messages"][0]["content"]
            .as_str()
            .unwrap()
            .contains(requirements));
        assert_eq!(sent["messages"][1]["role"], "user");
        let context: serde_json::Value =
            serde_json::from_str(sent["messages"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(
            context,
            json!({"requirements":requirements,"categories":categories_before["items"]})
        );
        assert!(!request.contains(local["id"].as_str().unwrap()));
        assert!(!request.contains("Private"));

        if valid {
            let prompt = result.unwrap();
            for (key, value) in expected.as_object().unwrap() {
                assert_eq!(&prompt[key], value);
            }
            assert_eq!(prompt["revision"], 1);
            assert_eq!(prompt["variables"], json!(["主题"]));
            assert_eq!(
                app.dispatch("prompts.get", json!({"id":prompt["id"]}))
                    .unwrap(),
                prompt
            );
            assert!(app.dispatch("categories.list", json!({})).unwrap()["items"]
                .as_array()
                .unwrap()
                .contains(&json!("插画")));
        } else {
            let error = result.unwrap_err();
            assert_eq!(error.code, "INVALID_PROVIDER_OUTPUT");
            assert_eq!(error.message, "Provider returned an invalid prompt");
            assert_eq!(
                app.dispatch("categories.list", json!({})).unwrap(),
                categories_before
            );
        }
        assert_eq!(app.dispatch("prompts.list", json!({})).unwrap()["total"], 2);
    }
}
#[test]
#[ignore = "Requires an OS environment that permits AF_UNIX; cloud EPERM observed"]
fn actual_roundtrip_lock_stop_and_restart() {
    let (_dir, app) = app();
    let server = Server::start(app.clone()).unwrap();
    assert!(server.is_running());
    assert!(Server::start(app.clone()).is_err());
    let response = call(
        &app.socket_path(),
        request(
            "prompts.create",
            json!({"title":"Integration","body":"Hello {{name}}"}),
        ),
        Duration::from_secs(5),
    )
    .unwrap();
    assert!(response.ok);
    let prompt = response.result.unwrap();
    let response = call(
        &app.socket_path(),
        request(
            "render",
            json!({"id":prompt["id"],"variables":{"name":"Alice"}}),
        ),
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(response.result.unwrap()["text"], "Hello Alice");
    drop(server);
    assert!(call(
        &app.socket_path(),
        request("system.info", json!({})),
        Duration::from_secs(2)
    )
    .is_err());
    let _restarted = Server::start(app.clone()).unwrap();
    assert!(
        call(
            &app.socket_path(),
            request("prompts.get", json!({"id":prompt["id"]})),
            Duration::from_secs(5)
        )
        .unwrap()
        .ok
    );
}
#[test]
#[ignore = "Requires an OS environment that permits AF_UNIX; cloud EPERM observed"]
fn actual_wire_rejects_invalid_version_and_bad_json() {
    use std::io::{Read, Write};
    #[cfg(unix)]
    use std::os::unix::net::UnixStream;
    #[cfg(windows)]
    use uds_windows::UnixStream;
    let (_dir, app) = app();
    let _server = Server::start(app.clone()).unwrap();
    for (bytes, code) in [
        (b"{bad}\n".as_slice(), "INVALID_JSON"),
        (
            b"{\"version\":99,\"id\":\"x\",\"method\":\"system.info\",\"params\":{}}\n".as_slice(),
            "PROTOCOL_VERSION",
        ),
    ] {
        let mut s = UnixStream::connect(app.socket_path()).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(bytes).unwrap();
        let mut result = String::new();
        s.read_to_string(&mut result).unwrap();
        let value: serde_json::Value = serde_json::from_str(&result).unwrap();
        assert_eq!(value["error"]["code"], code);
    }
}
