//! Standalone native tray measurement. Never loads Slint or writes device configuration.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(not(windows))]
fn main() { eprintln!("Pegasus tray diagnostic requires Windows."); }

// These shared modules include functionality used by the full UI but not by
// this read-only pilot (e.g. configuration jobs and restoring a Slint HWND).
#[cfg(windows)]
#[allow(dead_code)]
#[path="../src/bin/pegasus_gui/live.rs"]
mod live;
#[cfg(windows)]
#[path="../src/bin/pegasus_gui/ble.rs"]
mod ble;
#[cfg(windows)]
#[path="../src/bin/pegasus_gui/tray.rs"]
mod tray;
#[cfg(windows)]
#[allow(dead_code)]
#[path="../modern/src/background.rs"]
mod background;
#[cfg(windows)]
#[allow(dead_code)]
#[path="../modern/src/tray_session.rs"] mod tray_session;
#[cfg(windows)]
#[path="../modern/src/telemetry.rs"]
mod telemetry;

#[cfg(windows)]
mod pilot {
    use super::{background, live, telemetry, tray};
    use std::{ffi::c_void, path::PathBuf, ptr::null_mut};
    type H = *mut c_void;
    #[repr(C)]
    struct Point { x: i32, y: i32 }
    #[repr(C)]
    struct Msg { hwnd: H, message: u32, wparam: usize, lparam: isize, time: u32, pt: Point, private: u32 }
    #[link(name="kernel32")]
    extern "system" {
        fn CreateMutexW(attributes: H, owner: i32, name: *const u16) -> H;
        fn GetLastError() -> u32;
        fn CloseHandle(h: H) -> i32;
    }
    #[link(name="user32")]
    extern "system" {
        fn GetMessageW(msg: *mut Msg, hwnd: H, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn SetTimer(hwnd: H, id: usize, ms: u32, callback: H) -> usize;
        fn KillTimer(hwnd: H, id: usize) -> i32;
        fn MessageBoxW(hwnd: H, text: *const u16, title: *const u16, flags: u32) -> i32;
    }
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
    struct Guard(H);
    impl Guard {
        fn acquire() -> Result<Self, String> {
            unsafe {
                // Identical ownership gate used by modern and legacy Pegasus.
                let h = CreateMutexW(null_mut(), 0, wide("Local\\PegasusControl.Stage8").as_ptr());
                let err = GetLastError();
                if h.is_null() { return Err("Unable to establish exclusive Pegasus ownership.".into()); }
                if err == 183 {
                    CloseHandle(h);
                    return Err("Exit all Pegasus Control instances, including their tray icons, before running this diagnostic.".into());
                }
                Ok(Self(h))
            }
        }
    }
    impl Drop for Guard { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
    struct Timer(usize);
    impl Timer {
        fn start() -> Result<Self, String> {
            let id = unsafe { SetTimer(null_mut(), 0, 350, null_mut()) };
            if id == 0 { return Err("Unable to start tray update timer.".into()); }
            Ok(Self(id))
        }
    }
    impl Drop for Timer { fn drop(&mut self) { unsafe { KillTimer(null_mut(), self.0); } } }

    fn gui_path() -> Result<PathBuf, String> {
        let mut args = std::env::args_os().skip(1);
        let path = args.next().ok_or("Pass the path to the existing GPU Pegasus Control executable.")?;
        if args.next().is_some() { return Err("Expected one executable path.".into()); }
        let path = std::fs::canonicalize(path).map_err(|e| format!("Cannot find GPU executable: {e}"))?;
        if !path.is_file() || !path.file_name().and_then(|n|n.to_str()).is_some_and(|n|n.eq_ignore_ascii_case("pegasus-control-modern.exe")) {
            return Err("Expected pegasus-control-modern.exe.".into());
        }
        Ok(path)
    }

    pub fn run() -> Result<(), String> {
        let gui = gui_path()?;
        let guard = Guard::acquire()?;
        let host = background::Background::start()?;
        let timer = Timer::start()?;
        let worker = live::Worker::start();
        // Same Auto selection, same verified read-only status polling cadence
        // and same tooltip as the production GUI. No configuration jobs sent.
        let mut msg: Msg = unsafe { std::mem::zeroed() };
        let open = loop {
            let result = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
            if result < 0 { return Err("Tray message loop failed.".into()); }
            if result == 0 { break false; }
            unsafe { TranslateMessage(&msg); DispatchMessageW(&msg); }
            match host.event() {
                tray::OPEN => break true,
                tray::EXIT => break false,
                background::LOST => return Err("Tray icon was lost. Restart the diagnostic if needed.".into()),
                _ => {}
            }
            if msg.message == 0x113 && msg.hwnd.is_null() && msg.wparam == timer.0 {
                let snapshot = worker.current();
                host.update_tooltip(&telemetry::tray_tooltip(Some(&snapshot.reading), 0));
            }
        };
        // Stop the worker and release its HID handle BEFORE releasing ownership
        // or launching the existing GPU process. No simultaneous monitoring.
        drop(timer);
        drop(worker);
        drop(host);
        drop(guard);
        if open {
            std::process::Command::new(&gui).current_dir(gui.parent().ok_or("Invalid GPU executable directory")?)
                .spawn().map_err(|e| format!("Unable to open Pegasus Control: {e}"))?;
        }
        Ok(())
    }
    pub fn report(e: &str) {
        unsafe { MessageBoxW(null_mut(), wide(e).as_ptr(), wide("Pegasus tray diagnostic").as_ptr(), 0x30); }
    }
}
#[cfg(windows)]
fn main() { if let Err(e) = pilot::run() { pilot::report(&e); } }
