#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use prompt_transport::{App, Error, Server};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::Manager;
use tauri_plugin_global_shortcut::ShortcutState;
mod desktop;
#[cfg(debug_assertions)]
mod devtools;
mod single_instance;
struct ConfigSync(Mutex<Result<ai_config_sync::SyncHandle, String>>);
struct SettingsAdapter(tauri::AppHandle);
impl ai_config_sync::ConfigAdapter for SettingsAdapter {
    fn read(&self) -> ai_config_sync::Result<Value> {
        self.0.state::<State>().app.portable_settings()
    }
    fn apply(&self, value: Value, expected: &str) -> ai_config_sync::Result<()> {
        desktop::apply_synced(&self.0, &self.0.state::<State>().app, value, expected)
    }
}
fn local_settings_changed(app: &tauri::AppHandle) {
    if let Some(state) = app.try_state::<ConfigSync>() {
        let sync = state.0.lock().ok().and_then(|s| s.as_ref().ok().cloned());
        if let Some(sync) = sync {
            let _ = sync.local_changed();
        }
    }
}
struct State {
    app: Arc<App>,
    server: Mutex<Option<Server>>,
    socket_error: Mutex<Option<Error>>,
    exit_authorized: AtomicBool,
}
#[tauri::command]
async fn rpc(
    method: String,
    params: Value,
    state: tauri::State<'_, State>,
    handle: tauri::AppHandle,
) -> Result<Value, Error> {
    if method == "desktop.config_sync" {
        return tauri::async_runtime::spawn_blocking(move || {
            let state = handle.state::<ConfigSync>();
            let run = || -> Result<Value, String> {
                let sync = state.0.lock().map_err(|_| "SYNC_CONFIG")?.clone()?;
                match params["action"].as_str() {
                    Some("status") => sync.status(),
                    Some("run") => sync.sync_now(),
                    Some("enable") => {
                        sync.set_enabled(params["enabled"].as_bool().ok_or("SYNC_CONFIG")?)
                    }
                    Some("auto") => {
                        sync.set_auto_sync(params["enabled"].as_bool().ok_or("SYNC_CONFIG")?)
                    }
                    _ => Err("SYNC_CONFIG".into()),
                }
            };
            run().map_err(|e| Error::new(&e, &e))
        })
        .await
        .map_err(|_| Error::new("SYNC_CONFIG", "SYNC_CONFIG"))?;
    }
    #[cfg(debug_assertions)]
    if method == "desktop.devtools.toggle" {
        return tauri::async_runtime::spawn_blocking(move || devtools::toggle(&handle))
            .await
            .map_err(|_| Error::new("WORKER_FAILED", "DevTools worker failed"))?;
    }
    if method == "desktop.exit" {
        // The frontend invokes this only after its dirty-editor guard has accepted Exit.
        return tauri::async_runtime::spawn_blocking(move || desktop::exit(&handle))
            .await
            .map_err(|_| Error::new("WORKER_FAILED", "Desktop exit worker failed"))?;
    }
    if method == "desktop.get" || method == "desktop.set" {
        let engine = state.app.clone();
        return tauri::async_runtime::spawn_blocking(move || {
            if method == "desktop.get" {
                desktop::get(&handle, &engine)
            } else {
                desktop::set(&handle, &engine, params)
            }
        })
        .await
        .map_err(|_| Error::new("WORKER_FAILED", "Desktop preferences worker failed"))?;
    }
    if method == "socket.status" {
        return Ok(
            json!({"running":state.server.lock().map_err(|_|Error::new("INTERNAL","State unavailable"))?.as_ref().is_some_and(Server::is_running),"error":*state.socket_error.lock().map_err(|_|Error::new("INTERNAL","State unavailable"))?,"path":state.app.socket_path()}),
        );
    }
    if method == "socket.stop" {
        state
            .server
            .lock()
            .map_err(|_| Error::new("INTERNAL", "State unavailable"))?
            .take();
        return Ok(json!({"running":false}));
    }
    if method == "socket.start" {
        let mut slot = state
            .server
            .lock()
            .map_err(|_| Error::new("INTERNAL", "State unavailable"))?;
        if slot.as_ref().is_some_and(|server| !server.is_running()) {
            slot.take();
        }
        if slot.is_none() {
            match Server::start(state.app.clone()) {
                Ok(server) => {
                    *slot = Some(server);
                    *state
                        .socket_error
                        .lock()
                        .map_err(|_| Error::new("INTERNAL", "State unavailable"))? = None
                }
                Err(e) => {
                    *state
                        .socket_error
                        .lock()
                        .map_err(|_| Error::new("INTERNAL", "State unavailable"))? =
                        Some(e.clone());
                    return Err(e);
                }
            }
        }
        return Ok(json!({"running":true}));
    }
    let app = state.app.clone();
    if method == "backup.export_file" || method == "backup.import_file" {
        let path = params
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::new("INVALID_PATH", "Choose a backup file"))?
            .to_string();
        return tauri::async_runtime::spawn_blocking(move || {
            if method == "backup.export_file" {
                prompt_transport::export_file(&app, std::path::Path::new(&path))
            } else {
                prompt_transport::import_file(&app, std::path::Path::new(&path))
            }
        })
        .await
        .map_err(|_| Error::new("WORKER_FAILED", "Backup worker failed"))?;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let result = app.dispatch(&method, params)?;
        if matches!(method.as_str(), "settings.set" | "provider.set") {
            local_settings_changed(&handle);
        }
        Ok(result)
    })
    .await
    .map_err(|_| Error::new("WORKER_FAILED", "Background operation failed"))?
}
fn main() {
    let context = tauri::generate_context!();
    let _instance_guard = match single_instance::primary_or_activate(&context.config().identifier) {
        Ok(Some(guard)) => guard,
        Ok(None) => return,
        Err(error) => {
            eprintln!("Could not activate Prompt Workbench: {error}");
            return;
        }
    };
    let application = tauri::Builder::default()
        // Must be first: a second launch must not open the database or start another server.
        // Its flags never suppress revealing the existing (possibly silent/hidden) instance.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            desktop::activate(app)
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        desktop::toggle(app);
                    }
                })
                .build(),
        )
        // No --silent argument: autoStart and silentStart are independent preferences.
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION
                        | tauri_plugin_window_state::StateFlags::MAXIMIZED,
                )
                .build(),
        )
        .setup(|app| {
            use tauri::Manager;
            let dir = match std::env::var_os("PROMPT_WORKBENCH_DATA_DIR") {
                Some(p) => p.into(),
                None => prompt_transport::default_data_dir()?,
            };
            let engine = Arc::new(App::open(dir.clone())?);
            let (server, error) = match Server::start(engine.clone()) {
                Ok(s) => (Some(s), None),
                Err(e) => (None, Some(e)),
            };
            app.manage(State {
                app: engine,
                server: Mutex::new(server),
                socket_error: Mutex::new(error),
                exit_authorized: AtomicBool::new(false),
            });
            app.manage(desktop::Desktop::default());
            desktop::initialize(app.handle(), &app.state::<State>().app)?;
            app.manage(ConfigSync(Mutex::new(ai_config_sync::start(
                ai_config_sync::SyncOptions {
                    app_id: "prompt-workbench".into(),
                    app_name: "prompt".into(),
                    config_id: "preferences".into(),
                    label: "Portable preferences".into(),
                    state_dir: dir,
                },
                Arc::new(SettingsAdapter(app.handle().clone())),
            ))));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if desktop::close_to_tray(window.app_handle()) {
                    let _ = window.hide();
                } else {
                    // A missing tray must not turn Close into an invisible dead end.
                    // The same dirty guard still controls whether Exit is approved.
                    desktop::request_exit(window.app_handle());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![rpc])
        .build(context)
        .expect("Could not launch Prompt Workbench; check data directory and desktop dependencies");
    application.run(|app, event| match event {
        tauri::RunEvent::ExitRequested { api, .. } => {
            if !app.state::<State>().exit_authorized.load(Ordering::Acquire) {
                api.prevent_exit();
                desktop::request_exit(app);
            }
        }
        tauri::RunEvent::Exit => {
            if let Some(state) = app.try_state::<ConfigSync>() {
                if let Ok(mut sync) = state.0.lock() {
                    *sync = Err("SYNC_CONFIG".into());
                }
            }
            if let Ok(mut server) = app.state::<State>().server.lock() {
                server.take();
            }
        }
        _ => {}
    });
}
