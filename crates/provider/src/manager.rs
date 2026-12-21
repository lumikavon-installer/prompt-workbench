//! Resolve manager-encrypted credentials through its authenticated local socket.
use crate::{err, Result, Settings};
use sha2::{Digest, Sha256};
use socket2::{Domain, SockAddr, Socket, Type};
use std::{
    io::{BufRead, BufReader, Read, Write},
    time::Duration,
};
use zeroize::Zeroizing;

#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;
#[cfg(windows)]
type Stream = uds_windows::UnixStream;

pub fn key(settings: &Settings) -> Result<String> {
    let home = directories::UserDirs::new()
        .ok_or_else(unavailable)?
        .home_dir()
        .to_path_buf();
    key_at(settings, &home)
}

fn unavailable() -> crate::ProviderError {
    err(
        "ENCRYPTED_KEY_UNAVAILABLE",
        "Start AI Config Manager to use its encrypted API key",
    )
}

fn key_at(settings: &Settings, home: &std::path::Path) -> Result<String> {
    let dir = home.join(".config").join("ai-config-manager");
    let token = Zeroizing::new(
        std::fs::read_to_string(dir.join("agent.token")).map_err(|_| unavailable())?,
    );
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(unavailable());
    }
    let preferred = dir.join("agent.sock");
    let socket = if preferred.to_string_lossy().len() <= 100 {
        preferred
    } else {
        let digest = format!("{:x}", Sha256::digest(home.to_string_lossy().as_bytes()));
        let temp = std::env::temp_dir();
        temp.canonicalize()
            .unwrap_or(temp)
            .join(format!("ai-config-manager-{}", &digest[..16]))
            .join("agent.sock")
    };
    let raw = Socket::new(Domain::UNIX, Type::STREAM, None).map_err(|_| unavailable())?;
    raw.connect_timeout(
        &SockAddr::unix(socket).map_err(|_| unavailable())?,
        Duration::from_secs(1),
    )
    .map_err(|_| unavailable())?;
    #[cfg(unix)]
    let mut stream = {
        use std::os::fd::{FromRawFd, IntoRawFd};
        unsafe { Stream::from_raw_fd(raw.into_raw_fd()) }
    };
    #[cfg(windows)]
    let mut stream = {
        use std::os::windows::io::{FromRawSocket, IntoRawSocket};
        unsafe { Stream::from_raw_socket(raw.into_raw_socket()) }
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| unavailable())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| unavailable())?;
    let request = Zeroizing::new(format!(
        "{}\n",
        serde_json::json!({"version": 1, "token": &*token, "op": {"op": "read_decrypted"}})
    ));
    stream
        .write_all(request.as_bytes())
        .map_err(|_| unavailable())?;
    let mut response = Zeroizing::new(String::new());
    BufReader::new(stream.take(65537))
        .read_line(&mut response)
        .map_err(|_| unavailable())?;
    if response.len() > 65536 || !response.ends_with('\n') {
        return Err(unavailable());
    }
    let mut reply: serde_json::Value =
        serde_json::from_str(&response).map_err(|_| unavailable())?;
    if reply["ok"] != true {
        return Err(match reply["error"]["code"].as_str() {
            Some("KEY_MISSING") => err(
                "KEY_MISSING",
                "The AI Config Manager encryption key is missing from the system credential vault. Restore it or save a new API key in AI Config Manager.",
            ),
            Some("DECRYPT_FAILED") => err(
                "DECRYPT_FAILED",
                "AI Config Manager could not decrypt the API key. Restore the original encryption key or save a new API key in AI Config Manager.",
            ),
            Some("VAULT_UNAVAILABLE") => err(
                "VAULT_UNAVAILABLE",
                "AI Config Manager could not access the system credential vault. Check the vault and try again.",
            ),
            _ => unavailable(),
        });
    }
    let data = &mut reply["data"];
    let key = match data["api_key"].take() {
        serde_json::Value::String(key) => Zeroizing::new(key),
        _ => return Err(unavailable()),
    };
    if data["encrypted"] != true
        || data["base_url"].as_str().map(|s| s.trim_end_matches('/'))
            != Some(settings.base_url.as_str())
        || data["model"].as_str() != Some(settings.model.as_str())
    {
        return Err(unavailable());
    }
    if key.trim().is_empty() {
        return Err(unavailable());
    }
    Ok(key.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::net::UnixListener;
    #[cfg(windows)]
    use uds_windows::UnixListener;

    #[test]
    fn manager_key_checks_settings_and_preserves_vault_errors() {
        let home = tempfile::tempdir().unwrap();
        let dir = home.path().join(".config/ai-config-manager");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("agent.token"), "a".repeat(64)).unwrap();
        let listener = UnixListener::bind(dir.join("agent.sock")).unwrap();
        let server = std::thread::spawn(move || {
            let success = serde_json::json!({
                "ok": true,
                "data": {"base_url":"https://example.com/v1","model":"m","api_key":"test-key","encrypted":true}
            });
            let replies = [success.clone(), success].into_iter().chain(
                ["KEY_MISSING", "DECRYPT_FAILED", "VAULT_UNAVAILABLE"]
                    .map(|code| serde_json::json!({"ok":false,"error":{"code":code,"message":"Server detail"}})),
            );
            for reply in replies {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = String::new();
                BufReader::new(&stream).read_line(&mut request).unwrap();
                let request: serde_json::Value = serde_json::from_str(&request).unwrap();
                assert_eq!(request["token"], "a".repeat(64));
                assert_eq!(request["op"]["op"], "read_decrypted");
                writeln!(stream, "{reply}").unwrap();
            }
        });
        let mut settings = Settings {
            base_url: "https://example.com/v1".into(),
            model: "m".into(),
            ..Settings::default()
        };
        assert_eq!(key_at(&settings, home.path()).unwrap(), "test-key");
        settings.base_url = "https://other.example/v1".into();
        assert_eq!(
            key_at(&settings, home.path()).unwrap_err().code,
            "ENCRYPTED_KEY_UNAVAILABLE"
        );
        for code in ["KEY_MISSING", "DECRYPT_FAILED", "VAULT_UNAVAILABLE"] {
            let error = key_at(&settings, home.path()).unwrap_err();
            assert_eq!(error.code, code);
            assert!(!error.message.contains("Server detail"));
        }
        server.join().unwrap();
    }
}
