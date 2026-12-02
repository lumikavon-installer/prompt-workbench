//! Windows startup gate around the plugin's mutex-before-notification-window race.
//! Second processes forward activation without ever constructing a second Tauri app.
#[cfg(windows)]
mod windows {
    use std::{
        io, ptr, thread,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE},
        System::{
            DataExchange::COPYDATASTRUCT,
            Threading::{CreateMutexW, ReleaseMutex},
        },
        UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, SendMessageTimeoutW,
            SMTO_ABORTIFHUNG, WM_COPYDATA,
        },
    };

    pub struct InstanceGuard(HANDLE);
    impl Drop for InstanceGuard {
        fn drop(&mut self) {
            // The primary creates and releases the mutex on the main thread.
            unsafe {
                ReleaseMutex(self.0);
                CloseHandle(self.0);
            }
        }
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub fn primary_or_activate(identifier: &str) -> io::Result<Option<InstanceGuard>> {
        let name = wide(&format!("Local\\{identifier}-startup-gate"));
        // A distinct mutex is acquired before the plugin runs, not in Tauri setup.
        let mutex = unsafe { CreateMutexW(ptr::null(), 1, name.as_ptr()) };
        let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        if mutex.is_null() {
            return Err(io::Error::last_os_error());
        }
        if !already_running {
            return Ok(Some(InstanceGuard(mutex)));
        }

        // Close this non-owning handle before waiting; it must not keep a dead
        // primary's mutex alive and must never release another thread's ownership.
        unsafe {
            CloseHandle(mutex);
        }
        let class = wide(&format!("{identifier}-sic"));
        let title = wide(&format!("{identifier}-siw"));
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let receiver = unsafe { FindWindowW(class.as_ptr(), title.as_ptr()) };
            if !receiver.is_null() {
                let mut process_id = 0;
                unsafe {
                    GetWindowThreadProcessId(receiver, &mut process_id);
                    if process_id != 0 {
                        AllowSetForegroundWindow(process_id);
                    }
                }
                // Locked plugin 2.5.4's NUL-delimited activation protocol. The
                // application callback only reveals; no user arguments are needed.
                let payload = b"\0activate";
                let message = COPYDATASTRUCT {
                    dwData: 1543,
                    cbData: payload.len() as u32,
                    lpData: payload.as_ptr() as *mut _,
                };
                let delivered = unsafe {
                    SendMessageTimeoutW(
                        receiver,
                        WM_COPYDATA,
                        0,
                        &message as *const _ as isize,
                        SMTO_ABORTIFHUNG,
                        10_000,
                        ptr::null_mut(),
                    )
                };
                if delivered != 0 {
                    return Ok(None);
                }
                return Err(io::Error::new(io::ErrorKind::TimedOut, "The running workbench did not accept activation; no second instance was started"));
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "The running workbench is still starting; no second instance was started",
                ));
            }
            thread::sleep(Duration::from_millis(25));
        }
    }
}
#[cfg(windows)]
pub use windows::primary_or_activate;

#[cfg(not(windows))]
pub fn primary_or_activate(_identifier: &str) -> std::io::Result<Option<()>> {
    // Other platforms retain the native single-instance plugin transport.
    Ok(Some(()))
}
