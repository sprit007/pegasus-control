//! Optional Win32 notification-area icon. No service, autostart, or extra dependencies.
use std::{ffi::c_void,mem,ptr::null};
type H=*mut c_void;
#[repr(C)] struct Guid {data1:u32,data2:u16,data3:u16,data4:[u8;8]}
#[repr(C)] struct NotifyIconData {
    size:u32,hwnd:H,id:u32,flags:u32,callback:u32,icon:H,tip:[u16;128],
    state:u32,state_mask:u32,info:[u16;256],timeout_or_version:u32,
    info_title:[u16;64],info_flags:u32,guid:Guid,balloon_icon:H,
}
#[repr(C)] struct Point{x:i32,y:i32}
#[link(name="shell32")] extern "system" {
    fn Shell_NotifyIconW(message:u32,data:*mut NotifyIconData)->i32;
}
#[link(name="user32")] extern "system" {
    fn LoadIconW(inst:H,name:*const u16)->H;
    fn LoadImageW(inst:H,name:*const u16,kind:u32,cx:i32,cy:i32,flags:u32)->H;
    fn GetSystemMetrics(index:i32)->i32;
    fn CreatePopupMenu()->H;
    fn AppendMenuW(menu:H,flags:u32,id:usize,text:*const u16)->i32;
    fn TrackPopupMenu(menu:H,flags:u32,x:i32,y:i32,reserved:i32,hwnd:H,rect:*const c_void)->i32;
    fn DestroyMenu(menu:H)->i32;
    fn GetCursorPos(point:*mut Point)->i32;
    fn SetForegroundWindow(hwnd:H)->i32;
    fn PostMessageW(hwnd:H,msg:u32,a:usize,b:isize)->i32;
}
#[link(name="kernel32")] extern "system" {
    fn GetModuleHandleW(name:*const u16)->H;
}
/// Resource 101 is linked into the modern and native-tray executables.
/// LR_SHARED keeps the handle owned by Windows; no per-refresh allocations.
unsafe fn app_icon()->H{
    let module=GetModuleHandleW(null());
    let width=GetSystemMetrics(49).max(16);
    let height=GetSystemMetrics(50).max(16);
    let icon=LoadImageW(module,101 as *const u16,1,width,height,0x8000);
    if icon.is_null(){LoadIconW(std::ptr::null_mut(),32512 as *const u16)}else{icon}
}
pub const CALLBACK:u32=0x8001;
pub const ID:u32=1;
pub const OPEN:i32=1;
pub const EXIT:i32=2;
fn put_tip(target:&mut [u16;128],tip:&str){
    target.fill(0);
    // Keep the terminating NUL; don't split a UTF-16 surrogate pair.
    let mut index=0;
    for ch in tip.chars(){
        let mut units=[0;2];let encoded=ch.encode_utf16(&mut units);
        if index+encoded.len()>=target.len(){break;}
        target[index..index+encoded.len()].copy_from_slice(encoded);index+=encoded.len();
    }
}
unsafe fn packet(hwnd:H,tip:&str)->NotifyIconData{
    let mut d:NotifyIconData=mem::zeroed();
    d.size=mem::size_of::<NotifyIconData>() as u32;d.hwnd=hwnd;d.id=ID;
    d.callback=CALLBACK;
    put_tip(&mut d.tip,tip);d
}
pub unsafe fn add(hwnd:H,tip:&str)->bool{
    let mut d=packet(hwnd,tip);d.icon=app_icon();d.flags=1|2|4; // callback, icon, tooltip
    Shell_NotifyIconW(0,&mut d)!=0
}
pub unsafe fn update(hwnd:H,tip:&str)->bool{
    let mut d=packet(hwnd,tip);d.flags=4;
    Shell_NotifyIconW(1,&mut d)!=0
}
pub unsafe fn remove(hwnd:H){
    let mut d=packet(hwnd,"");Shell_NotifyIconW(2,&mut d);
}
pub unsafe fn context_menu(hwnd:H)->i32{
    let menu=CreatePopupMenu();if menu.is_null(){return 0;}
    let open:Vec<u16>="Open Pegasus Control".encode_utf16().chain(Some(0)).collect();
    let exit:Vec<u16>="Exit completely".encode_utf16().chain(Some(0)).collect();
    let mut pt=Point{x:0,y:0};let mut choice=0;
    if AppendMenuW(menu,0,OPEN as usize,open.as_ptr())!=0 &&
       AppendMenuW(menu,0,EXIT as usize,exit.as_ptr())!=0 && GetCursorPos(&mut pt)!=0{
        SetForegroundWindow(hwnd);
        // Return the selected command rather than re-entering WM_COMMAND.
        choice=TrackPopupMenu(menu,0x100|0x80|2,pt.x,pt.y,0,hwnd,null());
        PostMessageW(hwnd,0,0,0);
    }
    DestroyMenu(menu);choice
}
#[cfg(test)] mod tests{
    use super::*;
    #[test] fn notification_layout_and_terminated_tip(){
        assert_eq!(mem::size_of::<NotifyIconData>(),if mem::size_of::<H>()==8{976}else{956});
        let mut tip=[0;128];put_tip(&mut tip,&"a".repeat(126));
        assert_eq!(tip[126],0);
        put_tip(&mut tip,&format!("{}😀","a".repeat(126)));
        assert_eq!(tip[126],0);assert_eq!(tip[127],0);
        put_tip(&mut tip,"Pegasus Control • ~90%");
        assert_eq!(String::from_utf16(&tip[..tip.iter().position(|&u|u==0).unwrap()]).unwrap(),"Pegasus Control • ~90%");
    }
}
