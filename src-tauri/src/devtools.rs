//! Development-only DevTools control. This module is excluded from release builds.
use prompt_transport::Error;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

pub fn toggle(app: &AppHandle) -> Result<Value, Error> {
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| Error::new("DEVTOOLS_UNAVAILABLE", "Main webview is unavailable"))?;
    #[cfg(windows)]
    {
        windows::toggle(&window)?;
    }
    #[cfg(not(windows))]
    {
        if window.is_devtools_open() {
            window.close_devtools();
        } else {
            window.open_devtools();
        }
    }
    // Opening and WM_CLOSE are asynchronous. Do not claim an observed open state.
    Ok(json!({"requested": true}))
}

#[cfg(windows)]
mod windows {
    use super::Error;
    use std::sync::mpsc;
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM},
        UI::WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, PostMessageW,
            WM_CLOSE,
        },
    };

    struct Search {
        browser_pid: u32,
        windows: Vec<HWND>,
    }

    // A title alone is unsafe: a different Chromium application can have the same title.
    // Require both the current WebView2 browser PID and Chromium's top-level window class.
    unsafe fn is_devtools(hwnd: HWND, browser_pid: u32) -> bool {
        let mut pid = 0;
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 || pid != browser_pid {
            return false;
        }
        let mut class = [0u16; 256];
        let class_len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        if class_len <= 0
            || !String::from_utf16_lossy(&class[..class_len as usize])
                .starts_with("Chrome_WidgetWin_")
        {
            return false;
        }
        let mut title = [0u16; 1024];
        let title_len = GetWindowTextW(hwnd, title.as_mut_ptr(), title.len() as i32);
        if title_len <= 0 {
            return false;
        }
        let title = String::from_utf16_lossy(&title[..title_len as usize]);
        title == "DevTools" || title.starts_with("DevTools - ")
    }

    unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> i32 {
        // EnumWindows is synchronous; param points to Search for the entire enumeration.
        let search = &mut *(param as *mut Search);
        if is_devtools(hwnd, search.browser_pid) {
            search.windows.push(hwnd);
        }
        1
    }

    pub fn toggle(window: &tauri::WebviewWindow) -> Result<(), Error> {
        let (send, receive) = mpsc::sync_channel(1);
        // COM access must stay on the webview thread. The RPC runs this function on a
        // blocking worker, so waiting for the callback does not block Tauri's UI thread.
        window
            .with_webview(move |webview| {
                let result = (|| {
                    // SAFETY: Tauri provides a live controller on its owning thread.
                    let core = unsafe { webview.controller().CoreWebView2() }
                        .map_err(|e| Error::new("DEVTOOLS_UNAVAILABLE", e.to_string()))?;
                    let mut browser_pid = 0;
                    unsafe { core.BrowserProcessId(&mut browser_pid) }
                        .map_err(|e| Error::new("DEVTOOLS_UNAVAILABLE", e.to_string()))?;
                    if browser_pid == 0 {
                        return Err(Error::new(
                            "DEVTOOLS_UNAVAILABLE",
                            "WebView2 browser process is unavailable",
                        ));
                    }
                    let mut search = Search {
                        browser_pid,
                        windows: Vec::new(),
                    };
                    // SAFETY: Search remains live until synchronous EnumWindows returns.
                    if unsafe { EnumWindows(Some(collect), &mut search as *mut Search as LPARAM) }
                        == 0
                    {
                        return Err(Error::new(
                            "DEVTOOLS_UNAVAILABLE",
                            std::io::Error::last_os_error().to_string(),
                        ));
                    }
                    if search.windows.is_empty() {
                        // Calling the native API also preserves WebView2's real open errors.
                        unsafe { core.OpenDevToolsWindow() }
                            .map_err(|e| Error::new("DEVTOOLS_UNAVAILABLE", e.to_string()))?;
                    } else {
                        for hwnd in search.windows {
                            // Recheck immediately before posting: enumerated handles can expire.
                            // WM_CLOSE requests a normal close; never terminate a browser process.
                            if unsafe { is_devtools(hwnd, browser_pid) }
                                && unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) } == 0
                            {
                                return Err(Error::new(
                                    "DEVTOOLS_CLOSE_FAILED",
                                    std::io::Error::last_os_error().to_string(),
                                ));
                            }
                        }
                    }
                    Ok(())
                })();
                let _ = send.send(result);
            })
            .map_err(|e| Error::new("DEVTOOLS_UNAVAILABLE", e.to_string()))?;
        receive
            .recv()
            .map_err(|_| Error::new("DEVTOOLS_UNAVAILABLE", "Webview callback was cancelled"))?
    }
}
