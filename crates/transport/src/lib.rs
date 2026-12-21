//! Versioned, bounded local AF_UNIX transport. No TCP fallback.
#[cfg(windows)]
mod windows_path;
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[cfg(unix)]
use std::os::unix::{
    fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    net::{UnixListener, UnixStream},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};
#[cfg(windows)]
use uds_windows::{UnixListener, UnixStream};
pub const MAX_FRAME: usize = 1024 * 1024;
pub const VERSION: u32 = 1;
pub const MAX_RESPONSE: usize = 32 * 1024 * 1024;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Error {
    pub code: String,
    pub message: String,
}
impl Error {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
impl std::error::Error for Error {}
fn io_error(e: std::io::Error) -> Error {
    let code = match e.kind() {
        std::io::ErrorKind::PermissionDenied => "PERMISSION_DENIED",
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => "TIMEOUT",
        std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused => {
            "SERVICE_UNAVAILABLE"
        }
        _ => "IO_ERROR",
    };
    Error::new(code, e.to_string())
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub version: u32,
    pub id: String,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Response {
    pub version: u32,
    pub id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Error>,
}
impl Response {
    pub fn from_result(id: String, result: Result<Value, Error>) -> Self {
        match result {
            Ok(v) => Self {
                version: VERSION,
                id,
                ok: true,
                result: Some(v),
                error: None,
            },
            Err(e) => Self {
                version: VERSION,
                id,
                ok: false,
                result: None,
                error: Some(e),
            },
        }
    }
}
pub fn validate_request(r: &Request) -> Result<(), Error> {
    if r.version != VERSION {
        return Err(Error::new(
            "PROTOCOL_VERSION",
            "Supported protocol major version: 1",
        ));
    }
    if r.id.is_empty() || r.id.len() > 128 || r.id.chars().any(char::is_control) {
        return Err(Error::new(
            "INVALID_REQUEST",
            "id must contain 1–128 printable bytes",
        ));
    }
    if r.method.is_empty()
        || r.method.len() > 64
        || !r
            .method
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b == b'.' || b == b'_')
    {
        return Err(Error::new("INVALID_REQUEST", "Invalid method"));
    }
    if !r.params.is_object() && !r.params.is_null() {
        return Err(Error::new("INVALID_PARAMS", "params must be an object"));
    }
    Ok(())
}
pub fn read_frame(reader: &mut impl Read) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    let mut b = [0u8; 1];
    loop {
        match reader.read(&mut b) {
            Ok(0) => {
                return Err(Error::new(
                    "INCOMPLETE_REQUEST",
                    "Connection closed before newline",
                ))
            }
            Ok(_) => {
                if b[0] == b'\n' {
                    return Ok(out);
                }
                if out.len() == MAX_FRAME {
                    return Err(Error::new("FRAME_TOO_LARGE", "Frame exceeds 1 MiB"));
                }
                out.push(b[0]);
            }
            Err(e) => return Err(io_error(e)),
        }
    }
}
fn read_socket_frame(
    stream: &mut UnixStream,
    timeout: Duration,
    limit: usize,
) -> Result<Vec<u8>, Error> {
    let deadline = std::time::Instant::now() + timeout;
    let mut data = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        let left = deadline
            .checked_duration_since(std::time::Instant::now())
            .ok_or_else(|| Error::new("TIMEOUT", "Socket frame deadline exceeded"))?;
        stream
            .set_read_timeout(Some(left.max(Duration::from_millis(1))))
            .map_err(io_error)?;
        let count = stream.read(&mut buffer).map_err(io_error)?;
        if count == 0 {
            return Err(Error::new(
                "INCOMPLETE_REQUEST",
                "Connection closed before newline",
            ));
        }
        let end = buffer[..count].iter().position(|b| *b == b'\n');
        let used = end.unwrap_or(count);
        if data.len() + used > limit {
            return Err(Error::new(
                "FRAME_TOO_LARGE",
                "Socket frame exceeds configured limit",
            ));
        }
        data.extend_from_slice(&buffer[..used]);
        if end.is_some() {
            return Ok(data);
        }
    }
}
pub fn default_data_dir() -> Result<PathBuf, Error> {
    directories::ProjectDirs::from("local", "PromptWorkbench", "PromptWorkbench")
        .map(|d| d.data_local_dir().to_path_buf())
        .ok_or_else(|| Error::new("DATA_DIRECTORY", "No user data directory available"))
}
pub fn private_directory(path: &Path) -> Result<(), Error> {
    if let Ok(m) = fs::symlink_metadata(path) {
        if m.file_type().is_symlink() || !m.is_dir() {
            return Err(Error::new(
                "UNSAFE_PATH",
                "Data directory must be a real directory",
            ));
        }
    } else {
        fs::create_dir_all(path).map_err(io_error)?;
        #[cfg(unix)]
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).map_err(io_error)?;
    }
    #[cfg(unix)]
    {
        let m = fs::metadata(path).map_err(io_error)?;
        if m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o077 != 0 {
            return Err(Error::new(
                "UNSAFE_PERMISSIONS",
                "Data directory must be owned by this user with mode 0700",
            ));
        }
    }
    Ok(())
}
pub struct App {
    pub data_dir: PathBuf,
    engine: Mutex<Arc<prompt_core::Engine>>,
    provider: prompt_provider::Provider,
}

impl App {
    pub fn portable_settings(&self) -> Result<Value, String> {
        self.engine
            .lock()
            .map_err(|_| "SYNC_CONFIG".to_string())?
            .portable_settings()
    }
    pub fn apply_portable_settings(&self, value: Value, expected: &str) -> Result<Value, String> {
        self.engine
            .lock()
            .map_err(|_| "SYNC_CONFIG".to_string())?
            .apply_portable_settings(value, expected)
    }
    pub fn open(path: PathBuf) -> Result<Self, Error> {
        let config_path = prompt_provider::Provider::default_config_path()
            .map_err(|e| Error::new(&e.code, e.message))?;
        Self::open_with_config_path(path, config_path)
    }
    /// Isolated configuration injection; does not resolve or read the user's home.
    pub fn open_with_config_path(path: PathBuf, config_path: PathBuf) -> Result<Self, Error> {
        private_directory(&path)?;
        let engine = Arc::new(
            prompt_core::Engine::open(path.join("prompts.sqlite3"))
                .map_err(|e| Error::new(&e.code, e.message))?,
        );
        let provider = prompt_provider::Provider::with_engine(&path, config_path, engine.clone())
            .map_err(|e| Error::new(&e.code, e.message))?;
        Ok(Self {
            data_dir: path,
            engine: Mutex::new(engine),
            provider,
        })
    }
    pub fn dispatch(&self, method: &str, params: Value) -> Result<Value, Error> {
        if method == "system.info" {
            return Ok(
                json!({"version":VERSION,"dataDirectory":self.data_dir,"socket":self.socket_path(),"transport":"AF_UNIX","maxFrameBytes":MAX_FRAME}),
            );
        }
        if method == "provider.debug" || method == "provider.optimize" {
            return self.provider_operation(method, params);
        }
        if method == "provider.create_prompt" {
            return self.create_prompt(params);
        }
        if method.starts_with("provider.") {
            return self
                .provider
                .dispatch(method, params)
                .map_err(|e| Error::new(&e.code, e.message));
        }
        self.engine
            .lock()
            .map_err(|_| Error::new("INTERNAL", "Database worker unavailable"))?
            .dispatch(method, params)
            .map_err(|e| Error::new(&e.code, e.message))
    }
    fn create_prompt(&self, params: Value) -> Result<Value, Error> {
        let input = prompt_provider::CreatePromptRequest::try_from(params)
            .map_err(|e| Error::new(&e.code, e.message))?;
        let categories = self.dispatch("categories.list", json!({}))?;
        let names = categories["items"]
            .as_array()
            .ok_or_else(|| Error::new("INTERNAL", "Category list unavailable"))?;
        let generated = self
            .provider
            .generate_prompt(input, names.iter().filter_map(Value::as_str))
            .map_err(|e| Error::new(&e.code, e.message))?;
        self.dispatch("prompts.create", generated)
            .map_err(|e| match e.code.as_str() {
                "validation" | "invalid_template" => Error::new(
                    "INVALID_PROVIDER_OUTPUT",
                    "Provider returned an invalid prompt",
                ),
                _ => Error::new(&e.code, "Could not save the generated prompt"),
            })
    }
    fn provider_operation(&self, method: &str, params: Value) -> Result<Value, Error> {
        let id = params.get("id").and_then(Value::as_str).ok_or_else(|| {
            Error::new(
                "INVALID_PARAMS",
                "Save and select a prompt before online operation",
            )
        })?;
        let prompt = self.dispatch("prompts.get", json!({"id":id}))?;
        if params.get("revision") != prompt.get("revision")
            || params.get("prompt") != prompt.get("body")
        {
            return Err(Error::new(
                "CONFLICT",
                "Save changes and refresh before calling the provider",
            ));
        }
        let started = std::time::Instant::now();
        if method == "provider.optimize" {
            let output = self
                .provider
                .dispatch(method, params.clone())
                .map_err(|e| Error::new(&e.code, e.message))?;
            return self.dispatch("optimization.register",json!({"id":id,"original":output["original"],"optimized":output["prompt"],"mode":"provider","constraints":params.get("constraints").cloned().unwrap_or(json!([])),"changes":["Model-generated suggestion. Review intent and constraints before applying."]}));
        }
        let rendered = self.dispatch(
            "render",
            json!({"id":id,"variables":params.get("variables").cloned().unwrap_or(json!({}))}),
        )?;
        if rendered["missing"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
        {
            return Err(Error::new(
                "MISSING_VARIABLES",
                "Fill every variable before online execution",
            ));
        }
        let output = self
            .provider
            .dispatch(method, params.clone())
            .map_err(|e| Error::new(&e.code, e.message));
        let elapsed = started.elapsed().as_millis() as u64;
        let (result, error) = match &output {
            Ok(v) => (v.clone(), Value::Null),
            Err(e) => (json!({}), json!(e)),
        };
        let saved=self.dispatch("debug.save",json!({"prompt_id":id,"prompt_revision":prompt["revision"],"rendered":rendered["text"],"kind":params.get("kind").cloned().unwrap_or(json!("text")),"parameters":{"variables":params.get("variables").cloned().unwrap_or(json!({})),"execution":params.get("parameters").cloned().unwrap_or(json!({}))},"result":result,"error":error,"elapsed_ms":elapsed}));
        match output {
            Ok(mut value) => {
                match saved {
                    Ok(run) => value["history_id"] = run["id"].clone(),
                    Err(e) => value["history_warning"] = json!(e),
                }
                value["elapsed_ms"] = json!(elapsed);
                Ok(value)
            }
            Err(e) => Err(e),
        }
    }
    pub fn socket_path(&self) -> PathBuf {
        self.data_dir.join("prompt.sock")
    }
}
pub fn execute(app: &App, bytes: &[u8]) -> Response {
    let req: Request = match serde_json::from_slice(bytes) {
        Ok(r) => r,
        Err(_) => {
            return Response::from_result(
                String::new(),
                Err(Error::new(
                    "INVALID_JSON",
                    "Invalid request JSON or unknown fields",
                )),
            )
        }
    };
    let result = validate_request(&req).and_then(|_| {
        app.dispatch(
            &req.method,
            if req.params.is_null() {
                json!({})
            } else {
                req.params
            },
        )
    });
    Response::from_result(req.id, result)
}
pub struct Server {
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
    path: PathBuf,
    _lock: Arc<File>,
    #[cfg(unix)]
    identity: (u64, u64),
    #[cfg(windows)]
    identity: windows_path::SocketIdentity,
}
impl Server {
    pub fn is_running(&self) -> bool {
        self.handle.as_ref().is_some_and(|h| !h.is_finished())
    }
    pub fn start(app: Arc<App>) -> Result<Self, Error> {
        let path = app.socket_path();
        if path.as_os_str().to_string_lossy().len() > 100 {
            return Err(Error::new(
                "SOCKET_PATH_TOO_LONG",
                "Use a shorter local data directory; AF_UNIX path must fit 100 bytes",
            ));
        }
        let lock_path = app.data_dir.join("service.lock");
        let mut opts = OpenOptions::new();
        opts.create(true).read(true).write(true);
        #[cfg(unix)]
        opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        let lock = opts.open(lock_path).map_err(io_error)?;
        let lm = lock.metadata().map_err(io_error)?;
        if !lm.is_file() {
            return Err(Error::new(
                "UNSAFE_PATH",
                "Service lock must be a regular file",
            ));
        }
        #[cfg(unix)]
        if lm.uid() != unsafe { libc::geteuid() } || lm.mode() & 0o077 != 0 {
            return Err(Error::new(
                "UNSAFE_PERMISSIONS",
                "Service lock must be private and owned by this user",
            ));
        }
        lock.try_lock_exclusive().map_err(|_| {
            Error::new(
                "ALREADY_RUNNING",
                "Another prompt service owns this data directory",
            )
        })?;
        #[cfg(unix)]
        if let Ok(m) = fs::symlink_metadata(&path) {
            if !m.file_type().is_socket() {
                return Err(Error::new(
                    "UNSAFE_PATH",
                    "Refusing to replace non-socket file",
                ));
            }
            fs::remove_file(&path).map_err(io_error)?;
        }
        #[cfg(windows)]
        windows_path::remove_socket(&path, None).map_err(io_error)?;
        let listener = UnixListener::bind(&path).map_err(io_error)?;
        #[cfg(unix)]
        let identity = {
            let m = fs::symlink_metadata(&path).map_err(io_error)?;
            (m.dev(), m.ino())
        };
        #[cfg(windows)]
        let identity = windows_path::inspect_socket(&path)
            .map_err(io_error)?
            .ok_or_else(|| Error::new("UNSAFE_PATH", "Bound socket identity is unavailable"))?;
        let lock = Arc::new(lock);
        let worker_lock = lock.clone();
        #[cfg(unix)]
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(io_error)?;
        listener.set_nonblocking(true).map_err(io_error)?;
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let count = Arc::new(AtomicUsize::new(0));
        let handle = thread::spawn(move || {
            while !stopping.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        if count.load(Ordering::Acquire) >= 4 {
                            continue;
                        }
                        let app = app.clone();
                        let count = count.clone();
                        let service_lock = worker_lock.clone();
                        count.fetch_add(1, Ordering::AcqRel);
                        thread::spawn(move || {
                            let _service_lock = service_lock;
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
                            let response = match read_socket_frame(
                                &mut stream,
                                Duration::from_secs(10),
                                MAX_FRAME,
                            ) {
                                Ok(frame) => execute(&app, &frame),
                                Err(e) => Response::from_result(String::new(), Err(e)),
                            };
                            if let Ok(mut bytes) = serde_json::to_vec(&response) {
                                if bytes.len() > MAX_RESPONSE {
                                    bytes = serde_json::to_vec(&Response::from_result(
                                        response.id,
                                        Err(Error::new(
                                            "RESPONSE_TOO_LARGE",
                                            "Narrow the query or export fewer records",
                                        )),
                                    ))
                                    .unwrap_or_default();
                                }
                                bytes.push(b'\n');
                                let _ = stream.write_all(&bytes);
                            }
                            count.fetch_sub(1, Ordering::AcqRel);
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(25))
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            stop,
            handle: Some(handle),
            path,
            _lock: lock,
            identity,
        })
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        #[cfg(unix)]
        {
            if fs::symlink_metadata(&self.path)
                .map(|m| (m.dev(), m.ino()) == self.identity)
                .unwrap_or(false)
            {
                let _ = fs::remove_file(&self.path);
            }
        }
        #[cfg(windows)]
        {
            let _ = windows_path::remove_socket(&self.path, Some(&self.identity));
        }
    }
}
pub fn call(path: &Path, request: Request, timeout: Duration) -> Result<Response, Error> {
    validate_request(&request)?;
    let mut bytes = serde_json::to_vec(&request)
        .map_err(|_| Error::new("INVALID_JSON", "Serialization failed"))?;
    if bytes.len() > MAX_FRAME {
        return Err(Error::new("FRAME_TOO_LARGE", "Request exceeds 1 MiB"));
    }
    bytes.push(b'\n');
    let mut stream = UnixStream::connect(path).map_err(io_error)?;
    stream.set_read_timeout(Some(timeout)).map_err(io_error)?;
    stream.set_write_timeout(Some(timeout)).map_err(io_error)?;
    stream.write_all(&bytes).map_err(io_error)?;
    let response: Response =
        serde_json::from_slice(&read_socket_frame(&mut stream, timeout, MAX_RESPONSE)?)
            .map_err(|_| Error::new("INVALID_RESPONSE", "Server returned invalid response JSON"))?;
    if response.version != VERSION
        || response.id != request.id
        || response.ok != response.error.is_none()
        || response.ok != response.result.is_some()
    {
        return Err(Error::new("INVALID_RESPONSE", "Response envelope mismatch"));
    }
    Ok(response)
}
/// Desktop-only file boundary: never exposed via socket dispatch.
pub fn export_file(app: &App, path: &Path) -> Result<Value, Error> {
    if !path.is_absolute() {
        return Err(Error::new(
            "INVALID_PATH",
            "Choose an absolute backup filename",
        ));
    }
    let parent = path
        .parent()
        .ok_or_else(|| Error::new("INVALID_PATH", "Choose a backup directory"))?;
    let data = app.dispatch("backup.export", json!({}))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(io_error)?;
    serde_json::to_writer(&mut temporary, &data)
        .map_err(|_| Error::new("BACKUP_FAILED", "Could not write backup"))?;
    if temporary.as_file().metadata().map_err(io_error)?.len() > 50 * 1024 * 1024 {
        return Err(Error::new(
            "BACKUP_TOO_LARGE",
            "Backup exceeds the supported 50 MiB restore limit",
        ));
    }
    temporary.as_file().sync_all().map_err(io_error)?;
    temporary.persist_noclobber(path).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            Error::new(
                "FILE_EXISTS",
                "Choose a new filename; existing files are never overwritten",
            )
        } else {
            io_error(e.error)
        }
    })?;
    Ok(json!({"saved":true,"path":path}))
}
pub fn import_file(app: &App, path: &Path) -> Result<Value, Error> {
    if !path.is_absolute() {
        return Err(Error::new(
            "INVALID_PATH",
            "Choose an absolute backup filename",
        ));
    }
    let metadata = fs::symlink_metadata(path).map_err(io_error)?;
    if !metadata.is_file() {
        return Err(Error::new(
            "INVALID_PATH",
            "Choose a regular backup file, not a link or device",
        ));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let file = options.open(path).map_err(io_error)?;
    if !file.metadata().map_err(io_error)?.is_file() {
        return Err(Error::new(
            "INVALID_PATH",
            "Backup source is not a regular file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(50 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() > 50 * 1024 * 1024 {
        return Err(Error::new("BACKUP_TOO_LARGE", "Backup exceeds 50 MiB"));
    }
    let data: Value = serde_json::from_slice(&bytes)
        .map_err(|_| Error::new("INVALID_BACKUP", "Backup is not valid JSON"))?;
    app.dispatch("backup.import", json!({"data":data,"mode":"merge"}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn framing() {
        assert_eq!(read_frame(&mut &b"{}\ntrailing"[..]).unwrap(), b"{}");
        assert_eq!(
            read_frame(&mut &b"{}"[..]).unwrap_err().code,
            "INCOMPLETE_REQUEST"
        );
        assert_eq!(
            read_frame(&mut &vec![b'x'; MAX_FRAME + 1][..])
                .unwrap_err()
                .code,
            "FRAME_TOO_LARGE"
        );
    }
    #[test]
    fn versions() {
        let mut r = Request {
            version: 2,
            id: "one".into(),
            method: "prompts.list".into(),
            params: json!({}),
        };
        assert_eq!(validate_request(&r).unwrap_err().code, "PROTOCOL_VERSION");
        r.version = 1;
        assert!(validate_request(&r).is_ok());
        r.params = json!([]);
        assert!(validate_request(&r).is_err());
    }
    #[test]
    fn strict_json() {
        assert!(serde_json::from_str::<Request>(
            r#"{"version":1,"id":"a","method":"prompts.list","params":{},"other":1}"#
        )
        .is_err());
    }
}
