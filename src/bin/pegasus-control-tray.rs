//! Production native tray host. No Slint dependency and no configuration jobs.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#[cfg(not(windows))]
fn main() { eprintln!("Pegasus Control tray requires Windows."); }

// These shared modules include functionality used by the full UI but not by
// this read-only pilot (e.g. configuration jobs and restoring a Slint HWND).
#[cfg(windows)]
#[allow(dead_code)]
#[path="pegasus_gui/live.rs"]
mod live;
#[cfg(windows)]
#[path="pegasus_gui/ble.rs"]
mod ble;
#[cfg(windows)]
#[path="pegasus_gui/tray.rs"]
mod tray;
#[cfg(windows)]
#[allow(dead_code)]
#[path="../../modern/src/background.rs"]
mod background;
#[cfg(windows)]
#[allow(dead_code)]
#[path="../../modern/src/tray_session.rs"] mod tray_session;
#[cfg(windows)]
#[path="../../modern/src/telemetry.rs"]
mod telemetry;

#[cfg(windows)]
mod host {
    use super::{background, live, telemetry, tray, tray_session::Resume};
    use std::{ffi::c_void, path::PathBuf, ptr::null_mut, io::Write};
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
        fn OpenProcess(access:u32,inherit:i32,pid:u32)->H;
        fn WaitForSingleObject(h:H,ms:u32)->u32;
    }
    #[link(name="user32")]
    extern "system" {
        fn GetMessageW(msg: *mut Msg, hwnd: H, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn SetTimer(hwnd: H, id: usize, ms: u32, callback: H) -> usize;
        fn KillTimer(hwnd: H, id: usize) -> i32;
        fn MessageBoxW(hwnd: H, text: *const u16, title: *const u16, flags: u32) -> i32;
        fn SetProcessDpiAwarenessContext(context:H)->i32;
        fn SetThreadDpiAwarenessContext(context:H)->H;
        fn SetProcessDPIAware()->i32;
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
                    return Err("Another Pegasus Control instance is already running.".into());
                }
                Ok(Self(h))
            }
        }
    }
    impl Drop for Guard { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
    struct Parent(H);
    impl Parent{
        fn open(pid:u32)->Result<Self,String>{
            let h=unsafe{OpenProcess(0x00100000,0,pid)}; // SYNCHRONIZE only
            if h.is_null(){return Err("Unable to verify the outgoing Pegasus process.".into());}
            Ok(Self(h))
        }
        fn wait(&self)->Result<(),String>{
            if unsafe{WaitForSingleObject(self.0,30000)}==0{Ok(())}
            else{Err("The previous Pegasus window did not exit; background transfer cancelled.".into())}
        }
    }
    impl Drop for Parent{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
    struct Timer(usize);
    impl Timer {
        fn start() -> Result<Self, String> {
            let id = unsafe { SetTimer(null_mut(), 0, 350, null_mut()) };
            if id == 0 { return Err("Unable to start tray update timer.".into()); }
            Ok(Self(id))
        }
    }
    impl Drop for Timer { fn drop(&mut self) { unsafe { KillTimer(null_mut(), self.0); } } }

    fn launch_args()->Result<(PathBuf,Parent,Resume),String>{
        let mut args=std::env::args().skip(1);
        if args.next().as_deref()!=Some("--handoff"){return Err("Start the Pegasus Control GUI instead of the tray component.".into());}
        let pid=args.next().and_then(|x|x.parse::<u32>().ok()).filter(|p|*p!=0).ok_or("Invalid outgoing process ID.")?;
        let session=args.next().and_then(|s|Resume::decode(&s)).ok_or("Invalid tray restore state.")?;
        if args.next().is_some(){return Err("Unexpected tray arguments.".into());}
        let gui=std::env::current_exe().map_err(|e|e.to_string())?.with_file_name("pegasus-control-modern.exe");
        if !gui.is_file(){return Err("Pegasus Control GUI is missing beside the tray executable.".into());}
        Ok((gui,Parent::open(pid)?,session))
    }

    pub fn run()->Result<(),String>{
        // Winit configures DPI awareness for the GUI, but the native tray is
        // a different process. Establish the matching awareness before any
        // HWND or icon is created. Otherwise system metrics are virtualized
        // and Explorer may upscale a 16px icon on a high-DPI desktop.
        unsafe{
            let per_monitor_v2=(-4isize) as H;
            if SetProcessDpiAwarenessContext(per_monitor_v2)==0{
                if SetThreadDpiAwarenessContext(per_monitor_v2).is_null(){
                    let _=SetProcessDPIAware();
                }
            }
        }
        let (gui,parent,session)=launch_args()?;
        // Pre-create the icon and timer, then signal the GUI that the tray
        // owner is ready. Do NOT acquire the HID ownership gate or start a
        // worker until the entire outgoing process has terminated.
        let host=background::Background::start_native()?;
        let timer=Timer::start()?;
        {let mut stdout=std::io::stdout().lock();stdout.write_all(b"READY\n").and_then(|_|stdout.flush()).map_err(|e|e.to_string())?;}
        parent.wait()?;drop(parent);
        let guard=Guard::acquire()?;
        use pegasus_control::monitor::Selection;
        let selected=match session.connection{1=>Selection::Wireless,2=>Selection::Wired,3=>Selection::Bluetooth,_=>Selection::Auto};
        let worker=live::Worker::start_with(selected);
        let mut msg: Msg = unsafe { std::mem::zeroed() };
        let open = loop {
            let result = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
            if result < 0 { return Err("Tray message loop failed.".into()); }
            if result == 0 { break false; }
            unsafe { TranslateMessage(&msg); DispatchMessageW(&msg); }
            match host.event() {
                tray::OPEN => break true,
                tray::EXIT => break false,
                background::LOST => return Err("Tray icon was lost. Open Pegasus Control again using its shortcut.".into()),
                _ => {}
            }
            if msg.message == 0x113 && msg.hwnd.is_null() && msg.wparam == timer.0 {
                let snapshot = worker.current();
                host.update_tooltip(&telemetry::tray_tooltip(Some(&snapshot.reading), session.connection));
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
                .args(["--tray-resume",&session.encode()]).spawn().map_err(|e| format!("Unable to open Pegasus Control: {e}"))?;
        }
        Ok(())
    }
    pub fn report(e: &str) {
        unsafe { MessageBoxW(null_mut(), wide(e).as_ptr(), wide("Pegasus Control").as_ptr(), 0x30); }
    }
}
#[cfg(windows)]
fn main() { if let Err(e) = host::run() { host::report(&e); } }
