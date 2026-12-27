//! Optional native notification-area host. Runs on the UI thread; no extra
//! renderer, keyboard hooks, auto-start, or hardware commands.
use crate::tray;
use std::{cell::RefCell,ffi::c_void,ptr::null_mut,sync::atomic::{AtomicBool,AtomicI32,AtomicU32,Ordering}};
type H=*mut c_void;
type W=usize;
type L=isize;
#[repr(C)] struct WndClass{
    style:u32,proc:Option<unsafe extern "system" fn(H,u32,W,L)->L>,
    cls_extra:i32,wnd_extra:i32,instance:H,icon:H,cursor:H,background:H,
    menu:*const u16,class:*const u16,
}
#[link(name="user32")] extern "system" {
    fn RegisterClassW(c:*const WndClass)->u16;
    fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,cx:i32,cy:i32,parent:H,menu:H,inst:H,param:H)->H;
    fn DefWindowProcW(h:H,m:u32,a:W,b:L)->L;
    fn DestroyWindow(h:H)->i32;
    fn RegisterWindowMessageW(s:*const u16)->u32;
    fn FindWindowW(class:*const u16,title:*const u16)->H;
    fn GetWindowThreadProcessId(h:H,pid:*mut u32)->u32;
    fn IsIconic(h:H)->i32;
    fn GetForegroundWindow()->H;
    fn IsWindowVisible(h:H)->i32;
    fn ShowWindow(h:H,command:i32)->i32;
    fn SetForegroundWindow(h:H)->i32;
    fn PostMessageW(h:H,m:u32,a:W,b:L)->i32;
    fn GetWindowPlacement(h:H,p:*mut WindowPlacement)->i32;
    fn SetWindowPlacement(h:H,p:*const WindowPlacement)->i32;
}
#[link(name="kernel32")] extern "system" {
    fn GetModuleHandleW(name:*const u16)->H;
    fn GetLastError()->u32;
    fn GetCurrentProcessId()->u32;
}
#[repr(C)] #[derive(Clone,Copy)] struct Point{x:i32,y:i32}
#[repr(C)] #[derive(Clone,Copy)] struct Rect{left:i32,top:i32,right:i32,bottom:i32}
#[repr(C)] struct WindowPlacement{length:u32,flags:u32,show_cmd:u32,min:Point,max:Point,normal:Rect}
const NATIVE_CLASS:&str="PegasusNativeTrayHost3619";
const NATIVE_TITLE:&str="Pegasus Control native tray";
const OPEN_NATIVE:u32=0x8006;
static EVENT:AtomicI32=AtomicI32::new(0);
static TASKBAR_CREATED:AtomicU32=AtomicU32::new(0);
static NEEDS_TOOLTIP:AtomicBool=AtomicBool::new(false);
const INITIAL_TIP:&str="Pegasus Control\nChecking connection\nBattery unavailable";
pub const LOST:i32=3;
fn w(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
unsafe extern "system" fn wndproc(h:H,m:u32,a:W,b:L)->L{
    if m==OPEN_NATIVE{EVENT.store(tray::OPEN,Ordering::Release);return 0;}
    if m==tray::CALLBACK && a==tray::ID as usize{
        match b as u32{
            0x202|0x203|0x400|0x401=>{EVENT.store(tray::OPEN,Ordering::Release);}
            0x205|0x7b=>{let choice=tray::context_menu(h);if choice!=0{EVENT.store(choice,Ordering::Release);}}
            _=>{}
        }
        return 0;
    }
    let taskbar=TASKBAR_CREATED.load(Ordering::Relaxed);
    if taskbar!=0 && m==taskbar{
        if !tray::add(h,INITIAL_TIP){EVENT.store(LOST,Ordering::Release);}
        else{NEEDS_TOOLTIP.store(true,Ordering::Release);}
        return 0;
    }
    DefWindowProcW(h,m,a,b)
}
/// Only ever operate on the exact Pegasus window belonging to this process.
pub(crate) fn main_window()->Option<H>{
    unsafe{
        let h=FindWindowW(std::ptr::null(),w(concat!("Pegasus Control - ", env!("CARGO_PKG_VERSION"))).as_ptr());
        if h.is_null(){return None;}
        let mut pid=0;
        if GetWindowThreadProcessId(h,&mut pid)==0 || pid!=GetCurrentProcessId(){return None;}
        Some(h)
    }
}
pub fn is_main_foreground()->bool{
    main_window().is_some_and(|h|unsafe{GetForegroundWindow()==h})
}
pub fn is_main_minimized()->bool{
    main_window().is_some_and(|h|unsafe{IsIconic(h)!=0})
}
/// Slint show() alone does not restore an iconic HWND. Restore the native
/// placement explicitly and request foreground activation after Slint show().
pub fn restore_main_window()->bool{
    let Some(h)=main_window()else{return false;};
    unsafe{
        if IsIconic(h)!=0{ShowWindow(h,9);} // SW_RESTORE
        else if IsWindowVisible(h)==0{ShowWindow(h,5);} // SW_SHOW
        SetForegroundWindow(h);
        IsIconic(h)==0 && IsWindowVisible(h)!=0
    }
}
/// Request the native tray owner to reopen the app when the shortcut is run again.
pub fn request_native_open()->bool{
 unsafe{
  let h=FindWindowW(w(NATIVE_CLASS).as_ptr(),w(NATIVE_TITLE).as_ptr());
  !h.is_null() && PostMessageW(h,OPEN_NATIVE,0,0)!=0
 }
}
pub fn placement()->Option<crate::tray_session::Placement>{
 let h=main_window()?;
 unsafe{
  let mut p:WindowPlacement=std::mem::zeroed();p.length=std::mem::size_of::<WindowPlacement>() as u32;
  if GetWindowPlacement(h,&mut p)==0{return None;}
  Some(crate::tray_session::Placement{left:p.normal.left,top:p.normal.top,right:p.normal.right,bottom:p.normal.bottom,maximized:p.show_cmd==3})
 }
}
pub fn apply_placement(p:crate::tray_session::Placement)->bool{
 let Some(h)=main_window()else{return false;};
 unsafe{
  let mut wp:WindowPlacement=std::mem::zeroed();wp.length=std::mem::size_of::<WindowPlacement>() as u32;
  if GetWindowPlacement(h,&mut wp)==0{return false;}
  wp.normal=Rect{left:p.left,top:p.top,right:p.right,bottom:p.bottom};wp.show_cmd=if p.maximized{3}else{1};wp.flags=0;
  SetWindowPlacement(h,&wp)!=0
 }
}
pub struct Background(H,RefCell<String>);
impl Background{
    pub fn start()->Result<Self,String>{Self::start_with("PegasusModernTrayHost31","Pegasus tray host")}
    #[allow(dead_code)] // used by the native sidecar, not the graphical frontend
    pub fn start_native()->Result<Self,String>{Self::start_with(NATIVE_CLASS,NATIVE_TITLE)}
    fn start_with(class:&str,title:&str)->Result<Self,String>{
        unsafe{
            let name=w(class);
            let inst=GetModuleHandleW(std::ptr::null());
            let c=WndClass{style:0,proc:Some(wndproc),cls_extra:0,wnd_extra:0,instance:inst,icon:null_mut(),cursor:null_mut(),background:null_mut(),menu:std::ptr::null(),class:name.as_ptr()};
            if RegisterClassW(&c)==0 && GetLastError()!=1410{return Err("Unable to register tray window.".into());}
            TASKBAR_CREATED.store(RegisterWindowMessageW(w("TaskbarCreated").as_ptr()),Ordering::Relaxed);
            EVENT.store(0,Ordering::Release);
            let h=CreateWindowExW(0,name.as_ptr(),w(title).as_ptr(),0,0,0,0,0,null_mut(),null_mut(),inst,null_mut());
            if h.is_null(){return Err("Unable to create tray window.".into());}
            if !tray::add(h,INITIAL_TIP){DestroyWindow(h);return Err("Unable to create tray icon.".into());}
            NEEDS_TOOLTIP.store(false,Ordering::Release);
            Ok(Self(h,RefCell::new(INITIAL_TIP.into())))
        }
    }
    /// Only call Shell_NotifyIconW when display text changes or Explorer has
    /// recreated the icon. A failed update is retried on a subsequent UI tick.
    pub fn update_tooltip(&self,tip:&str){
        let force=NEEDS_TOOLTIP.swap(false,Ordering::AcqRel);
        let mut last=self.1.borrow_mut();
        if !force&&last.as_str()==tip{return;}
        if unsafe{tray::update(self.0,tip)}{last.clear();last.push_str(tip);}
        else{NEEDS_TOOLTIP.store(true,Ordering::Release);}
    }
    pub fn event(&self)->i32{EVENT.swap(0,Ordering::AcqRel)}
}
impl Drop for Background{
    fn drop(&mut self){unsafe{tray::remove(self.0);DestroyWindow(self.0);} EVENT.store(0,Ordering::Release);}
}
