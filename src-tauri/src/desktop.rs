//! Desktop-only preferences and OS integration. No plugin permissions are exposed to the webview.
use prompt_transport::{App, Error};
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Mutex,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

#[derive(Default)]
pub struct Desktop {
    runtime: Mutex<Runtime>,
    tray_available: AtomicBool,
    close_to_tray: AtomicBool,
}
pub fn has_tray(app: &AppHandle) -> bool {
    app.state::<Desktop>()
        .tray_available
        .load(Ordering::Acquire)
}
pub fn close_to_tray(app: &AppHandle) -> bool {
    has_tray(app) && app.state::<Desktop>().close_to_tray.load(Ordering::Acquire)
}
#[derive(Default)]
pub struct Runtime {
    exiting: bool,
    shortcuts: Vec<Shortcut>,
    shortcut_error: Option<String>,
    auto_start_error: Option<String>,
    auto_start_enabled: Option<bool>,
    tray_available: bool,
    tray_error: Option<String>,
    presentation_error: Option<String>,
}

pub fn should_reveal(visible: bool, minimized: bool) -> bool {
    !visible || minimized
}
fn launch_visible(silent: bool, tray_available: bool) -> bool {
    !silent || !tray_available
}

/// Command-line overrides affect this launch only; secondary launches always reveal.
pub fn silent_launch<'a>(preference: bool, args: impl IntoIterator<Item = &'a str>) -> bool {
    args.into_iter().fold(preference, |silent, arg| match arg {
        "--silent" | "--silent=true" => true,
        "--no-silent" | "--silent=false" => false,
        _ => silent,
    })
}

static ACTIVATION_REQUESTED: AtomicBool = AtomicBool::new(false);
pub fn activate(app: &AppHandle) {
    // Notifications can arrive before Tauri has constructed its main webview.
    ACTIVATION_REQUESTED.store(true, Ordering::Release);
    reveal(app);
}
pub fn reveal(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}
pub fn toggle(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if should_reveal(
            window.is_visible().unwrap_or(false),
            window.is_minimized().unwrap_or(false),
        ) {
            reveal(app);
        } else {
            let _ = window.hide();
        }
    }
}
pub fn request_exit(app: &AppHandle) {
    // Never destroy the webview here: the frontend owns the unsaved-edits confirmation.
    reveal(app);
    let _ = app.emit("exit-requested", json!({}));
}

pub fn exit(app: &AppHandle) -> Result<Value, Error> {
    // Wait for an in-flight preference transaction, including its OS rollback.
    let desktop = app.state::<Desktop>();
    let mut runtime = desktop
        .runtime
        .lock()
        .map_err(|_| Error::new("INTERNAL", "Desktop state unavailable"))?;
    let state = app.state::<crate::State>();
    state
        .server
        .lock()
        .map_err(|_| Error::new("INTERNAL", "State unavailable"))?
        .take();
    runtime.exiting = true;
    state.exit_authorized.store(true, Ordering::Release);
    app.exit(0);
    Ok(json!({"exiting":true}))
}

fn title(locale: &str) -> &'static str {
    if locale == "en" {
        "prompt"
    } else {
        "提示词"
    }
}
fn menu(app: &AppHandle, locale: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let labels = if locale == "en" {
        ["Show / Focus", "Hide", "Exit"]
    } else {
        ["显示 / 聚焦", "隐藏", "退出"]
    };
    let show = MenuItem::with_id(app, "show", labels[0], true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", labels[1], true, None::<&str>)?;
    let exit = MenuItem::with_id(app, "exit", labels[2], true, None::<&str>)?;
    Menu::with_items(app, &[&show, &hide, &exit])
}
fn install_tray(app: &AppHandle, locale: &str) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id("resident")
        .tooltip(title(locale))
        .menu(&menu(app, locale)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => reveal(app),
            "hide" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            "exit" => request_exit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                reveal(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
fn localize(app: &AppHandle, locale: &str) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("main") {
        window.set_title(title(locale)).map_err(|e| e.to_string())?;
    }
    if let Some(tray) = app.tray_by_id("resident") {
        tray.set_tooltip(Some(title(locale)))
            .map_err(|e| e.to_string())?;
        tray.set_menu(Some(menu(app, locale).map_err(|e| e.to_string())?))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn validate_patch(patch: &Value) -> Result<(), Error> {
    let object = patch
        .as_object()
        .ok_or_else(|| Error::new("INVALID_PARAMS", "Desktop preferences must be an object"))?;
    for (key, value) in object {
        let valid = match key.as_str() {
            "locale" => matches!(value.as_str(), Some("zh-CN" | "en")),
            "globalShortcut" => value.as_str().is_some_and(|s| {
                !s.is_empty() && s.len() <= 128 && s.trim() == s && s.parse::<Shortcut>().is_ok()
            }),
            "autoStart" | "silentStart" | "closeToTray" => value.is_boolean(),
            _ => {
                return Err(Error::new(
                    "INVALID_PARAMS",
                    format!("Unsupported desktop preference: {key}"),
                ))
            }
        };
        if !valid {
            return Err(Error::new(
                "INVALID_PARAMS",
                format!("Invalid desktop preference: {key}"),
            ));
        }
    }
    Ok(())
}

/// Register replacements BEFORE removing working shortcuts. Also used for rollback.
/// On error, `current` still records every successfully registered shortcut.
fn reconcile_shortcuts<S: Copy + Eq>(
    current: &mut Vec<S>,
    target: &[S],
    mut register: impl FnMut(S) -> Result<(), String>,
    mut unregister: impl FnMut(S) -> Result<(), String>,
) -> Result<(), String> {
    for shortcut in target {
        if !current.contains(shortcut) {
            register(*shortcut)?;
            current.push(*shortcut);
        }
    }
    for shortcut in current.clone() {
        if !target.contains(&shortcut) {
            unregister(shortcut)?;
            current.retain(|s| *s != shortcut);
        }
    }
    Ok(())
}
fn shortcuts(
    app: &AppHandle,
    current: &mut Vec<Shortcut>,
    target: &[Shortcut],
) -> Result<(), String> {
    reconcile_shortcuts(
        current,
        target,
        |s| app.global_shortcut().register(s).map_err(|e| e.to_string()),
        |s| {
            app.global_shortcut()
                .unregister(s)
                .map_err(|e| e.to_string())
        },
    )
}
fn set_autostart(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    let manager = app.autolaunch();
    let current = manager.is_enabled().map_err(|e| e.to_string())?;
    if current != enabled {
        if enabled {
            manager.enable()
        } else {
            manager.disable()
        }
        .map_err(|e| e.to_string())?;
    }
    let actual = manager.is_enabled().map_err(|e| e.to_string())?;
    if actual != enabled {
        return Err("OS autostart state did not match the requested preference".into());
    }
    Ok(actual)
}
fn status(settings: Value, runtime: &Runtime) -> Value {
    let mut result = settings;
    result["shortcutError"] = json!(runtime.shortcut_error);
    result["autoStartError"] = json!(runtime.auto_start_error);
    result["autoStartEnabled"] = json!(runtime.auto_start_enabled);
    result["effectiveShortcut"] = json!(runtime.shortcuts.first().map(|s| s.into_string()));
    result["effectiveShortcuts"] = json!(runtime
        .shortcuts
        .iter()
        .map(|s| s.into_string())
        .collect::<Vec<_>>());
    result["trayAvailable"] = json!(runtime.tray_available);
    result["trayError"] = json!(runtime.tray_error);
    result["presentationError"] = json!(runtime.presentation_error);
    result
}

pub fn initialize(app: &AppHandle, engine: &App) -> Result<(), Error> {
    let settings = engine.dispatch("settings.get", json!({}))?;
    let desktop = app.state::<Desktop>();
    desktop.close_to_tray.store(
        settings["closeToTray"].as_bool().unwrap_or(true),
        Ordering::Release,
    );
    let mut runtime = desktop
        .runtime
        .lock()
        .map_err(|_| Error::new("INTERNAL", "Desktop state unavailable"))?;
    let locale = settings["locale"].as_str().unwrap_or("zh-CN");
    match install_tray(app, locale) {
        Ok(()) => {
            runtime.tray_available = true;
            desktop.tray_available.store(true, Ordering::Release);
        }
        Err(e) => runtime.tray_error = Some(e.to_string()),
    }
    runtime.presentation_error = localize(app, locale).err();
    runtime.shortcut_error = match settings["globalShortcut"]
        .as_str()
        .unwrap_or("Alt+Shift+P")
        .parse::<Shortcut>()
    {
        Ok(shortcut) => shortcuts(app, &mut runtime.shortcuts, &[shortcut]).err(),
        Err(e) => Some(e.to_string()),
    };
    match set_autostart(app, settings["autoStart"].as_bool().unwrap_or(false)) {
        Ok(enabled) => runtime.auto_start_enabled = Some(enabled),
        Err(e) => {
            runtime.auto_start_error = Some(e);
            runtime.auto_start_enabled = app.autolaunch().is_enabled().ok();
        }
    }
    let args: Vec<String> = std::env::args().collect();
    let silent = silent_launch(
        settings["silentStart"].as_bool().unwrap_or(false),
        args.iter().map(String::as_str),
    );
    // A failed tray must never strand a silent window with no recovery affordance.
    if launch_visible(silent, runtime.tray_available)
        || ACTIVATION_REQUESTED.swap(false, Ordering::AcqRel)
    {
        reveal(app);
    }
    Ok(())
}

pub fn get(app: &AppHandle, engine: &App) -> Result<Value, Error> {
    let desktop = app.state::<Desktop>();
    let mut runtime = desktop
        .runtime
        .lock()
        .map_err(|_| Error::new("INTERNAL", "Desktop state unavailable"))?;
    match app.autolaunch().is_enabled() {
        Ok(enabled) => runtime.auto_start_enabled = Some(enabled),
        Err(e) => {
            runtime.auto_start_enabled = None;
            runtime.auto_start_error = Some(e.to_string());
        }
    }
    Ok(status(
        engine.dispatch("settings.get", json!({}))?,
        &runtime,
    ))
}

pub fn set(app: &AppHandle, engine: &App, patch: Value) -> Result<Value, Error> {
    validate_patch(&patch)?;
    let result = commit(app, engine, patch)?;
    crate::local_settings_changed(app);
    Ok(result)
}

pub fn apply_synced(
    app: &AppHandle,
    engine: &App,
    value: Value,
    expected: &str,
) -> std::result::Result<(), String> {
    let desktop = app.state::<Desktop>();
    let mut runtime = desktop.runtime.lock().map_err(|_| "SYNC_CONFIG")?;
    if runtime.exiting {
        return Err("SYNC_CONFIG".into());
    }
    let saved = engine.apply_portable_settings(value, expected)?;
    desktop.close_to_tray.store(
        saved["closeToTray"].as_bool().unwrap_or(true),
        Ordering::Release,
    );
    runtime.presentation_error = localize(app, saved["locale"].as_str().unwrap_or("zh-CN")).err();
    let _ = app.emit("preferences-changed", status(saved, &runtime));
    Ok(())
}

fn commit(app: &AppHandle, engine: &App, patch: Value) -> Result<Value, Error> {
    // Hold a single gate across OS changes, persistence, rollback, and notification.
    // Called on a blocking worker, never while the main event thread needs this lock.
    let desktop = app.state::<Desktop>();
    let mut runtime = desktop
        .runtime
        .lock()
        .map_err(|_| Error::new("INTERNAL", "Desktop state unavailable"))?;
    if runtime.exiting {
        return Err(Error::new("APP_EXITING", "Desktop is exiting"));
    }
    let before = engine.dispatch("settings.get", json!({}))?;
    let old_shortcuts = runtime.shortcuts.clone();
    let old_auto = if patch.get("autoStart").is_some() {
        match app.autolaunch().is_enabled() {
            Ok(value) => Some(value),
            Err(e) => {
                runtime.auto_start_enabled = None;
                runtime.auto_start_error = Some(e.to_string());
                let _ = app.emit("preferences-changed", status(before, &runtime));
                return Err(Error::new("AUTOSTART_FAILED", e.to_string()));
            }
        }
    } else {
        None
    };
    let mut auto_touched = false;
    let operation = (|| {
        if let Some(value) = patch.get("globalShortcut") {
            let desired = value
                .as_str()
                .unwrap()
                .parse::<Shortcut>()
                .map_err(|e| Error::new("INVALID_PARAMS", e.to_string()))?;
            if let Err(e) = shortcuts(app, &mut runtime.shortcuts, &[desired]) {
                runtime.shortcut_error = Some(e.clone());
                return Err(Error::new("SHORTCUT_FAILED", e));
            }
            runtime.shortcut_error = None;
        }
        if let Some(value) = patch.get("autoStart") {
            auto_touched = true;
            match set_autostart(app, value.as_bool().unwrap()) {
                Ok(enabled) => {
                    runtime.auto_start_enabled = Some(enabled);
                    runtime.auto_start_error = None;
                }
                Err(e) => {
                    runtime.auto_start_error = Some(e.clone());
                    return Err(Error::new("AUTOSTART_FAILED", e));
                }
            }
        }
        engine.dispatch("settings.set", patch)
    })();
    match operation {
        Ok(settings) => {
            desktop.close_to_tray.store(
                settings["closeToTray"].as_bool().unwrap_or(true),
                Ordering::Release,
            );
            runtime.presentation_error =
                localize(app, settings["locale"].as_str().unwrap_or("zh-CN")).err();
            let result = status(settings, &runtime);
            let _ = app.emit("preferences-changed", &result);
            Ok(result)
        }
        Err(mut error) => {
            if let Err(e) = shortcuts(app, &mut runtime.shortcuts, &old_shortcuts) {
                let message = format!("Shortcut rollback failed: {e}");
                runtime.shortcut_error = Some(message.clone());
                error.message.push_str(&format!("; {message}"));
            }
            if auto_touched {
                if let Some(enabled) = old_auto {
                    match set_autostart(app, enabled) {
                        Ok(actual) => runtime.auto_start_enabled = Some(actual),
                        Err(e) => {
                            let message = format!("Autostart rollback failed: {e}");
                            runtime.auto_start_error = Some(message.clone());
                            runtime.auto_start_enabled = app.autolaunch().is_enabled().ok();
                            error.message.push_str(&format!("; {message}"));
                        }
                    }
                }
            }
            let _ = app.emit("preferences-changed", status(before, &runtime));
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    #[test]
    fn minimized_windows_reveal_instead_of_hiding_again() {
        assert!(should_reveal(false, false));
        assert!(should_reveal(false, true));
        assert!(should_reveal(true, true));
        assert!(!should_reveal(true, false));
    }
    #[test]
    fn launch_flags_override_only_the_initial_launch_preference() {
        assert!(!silent_launch(false, []));
        assert!(silent_launch(true, []));
        assert!(silent_launch(false, ["app", "--silent"]));
        assert!(!silent_launch(true, ["--no-silent"]));
        assert!(!silent_launch(true, ["--silent", "--silent=false"]));
    }
    #[test]
    fn unavailable_tray_never_strands_a_silent_launch() {
        assert!(launch_visible(false, false));
        assert!(launch_visible(false, true));
        assert!(launch_visible(true, false));
        assert!(!launch_visible(true, true));
    }
    #[test]
    fn validates_partial_preferences_without_coercion() {
        assert!(validate_patch(&json!({})).is_ok());
        assert!(validate_patch(&json!({"locale":"en","globalShortcut":"Alt+Shift+P","autoStart":false,"silentStart":true,"closeToTray":false})).is_ok());
        for patch in [
            json!(null),
            json!({"locale":"zh"}),
            json!({"autoStart":1}),
            json!({"silentStart":"false"}),
            json!({"closeToTray":0}),
            json!({"globalShortcut":"not a key"}),
            json!({"globalShortcut":""}),
            json!({"globalShortcut":" Alt+P"}),
            json!({"unknown":false}),
        ] {
            assert!(validate_patch(&patch).is_err(), "{patch}");
        }
    }
    #[test]
    fn conflicting_replacement_never_unregisters_working_shortcut() {
        let mut active = vec![1];
        let calls = RefCell::new(Vec::new());
        let result = reconcile_shortcuts(
            &mut active,
            &[2],
            |s| {
                calls.borrow_mut().push(("register", s));
                Err("conflict".into())
            },
            |s| {
                calls.borrow_mut().push(("unregister", s));
                Ok(())
            },
        );
        assert!(result.is_err());
        assert_eq!(active, vec![1]);
        assert_eq!(*calls.borrow(), vec![("register", 2)]);
    }
    #[test]
    fn replacement_and_rollback_register_before_unregister() {
        let mut active = vec![1];
        let calls = RefCell::new(Vec::new());
        for target in [2, 1] {
            reconcile_shortcuts(
                &mut active,
                &[target],
                |s| {
                    calls.borrow_mut().push(("register", s));
                    Ok(())
                },
                |s| {
                    calls.borrow_mut().push(("unregister", s));
                    Ok(())
                },
            )
            .unwrap();
        }
        assert_eq!(active, vec![1]);
        assert_eq!(
            *calls.borrow(),
            vec![
                ("register", 2),
                ("unregister", 1),
                ("register", 1),
                ("unregister", 2)
            ]
        );
    }
    #[test]
    fn unregister_failure_tracks_both_keys_until_rollback() {
        let mut active = vec![1];
        assert!(
            reconcile_shortcuts(&mut active, &[2], |_| Ok(()), |_| Err("OS error".into())).is_err()
        );
        assert_eq!(active, vec![1, 2]);
        reconcile_shortcuts(
            &mut active,
            &[1],
            |_| panic!("old key is still working"),
            |_| Ok(()),
        )
        .unwrap();
        assert_eq!(active, vec![1]);
    }
    #[test]
    fn failed_rollback_preserves_replacement_and_reports_actual_state() {
        let mut active = vec![2];
        assert!(reconcile_shortcuts(
            &mut active,
            &[1],
            |_| Err("old key now occupied".into()),
            |_| panic!("must preserve working replacement")
        )
        .is_err());
        assert_eq!(active, vec![2]);
    }
}
