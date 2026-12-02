//! Opt-in REAL AF_UNIX tests. Not run in the supplied restricted cloud environment.
use prompt_transport::{call, App, Request, Server, VERSION};
use serde_json::json;
use std::{sync::Arc, time::Duration};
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
