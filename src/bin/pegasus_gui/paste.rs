// Normalize text pasted into the macro editor before the native EDIT processes it.
// Clipboard is touched only for explicit WM_PASTE, never monitored.
use std::{ffi::c_void,sync::atomic::{AtomicIsize,Ordering}};
use pegasus_control::editor;
type H=*mut c_void;
static OLD:AtomicIsize=AtomicIsize::new(0);
#[link(name="user32")]
extern "system"{
 fn SetWindowLongPtrW(w:H,index:i32,value:isize)->isize;
 fn CallWindowProcW(proc:isize,w:H,msg:u32,a:usize,b:isize)->isize;
 fn GetKeyState(key:i32)->i16;
 fn OpenClipboard(w:H)->i32;
 fn CloseClipboard()->i32;
 fn GetClipboardData(format:u32)->H;
 fn GetWindowTextW(w:H,s:*mut u16,n:i32)->i32;
 fn SendMessageW(w:H,m:u32,a:usize,b:isize)->isize;
 fn MessageBoxW(w:H,t:*const u16,c:*const u16,flags:u32)->i32;
}
#[link(name="kernel32")]
extern "system"{
 fn GlobalLock(h:H)->H;
 fn GlobalUnlock(h:H)->i32;
 fn GlobalSize(h:H)->usize;
}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
pub unsafe fn install(h:H)->bool{
 if h.is_null(){return false;}
 let previous=SetWindowLongPtrW(h,-4,proc as *const () as usize as isize);
 if previous==0{return false;}
 OLD.store(previous,Ordering::Relaxed);true
}
unsafe fn clipboard(h:H)->Result<String,&'static str>{
 if OpenClipboard(h)==0{return Err("Clipboard is busy. Try pasting again.");}
 let result=(||{
   let data=GetClipboardData(13);
   if data.is_null(){return Err("Clipboard does not contain text.");}
   let size=GlobalSize(data);
   if size<2||size>32768{return Err("Clipboard text exceeds the macro editor limit.");}
   let p=GlobalLock(data) as *const u16;
   if p.is_null(){return Err("Could not read clipboard text.");}
   let units=std::slice::from_raw_parts(p,size/2);
   let result=units.iter().position(|&u|u==0).ok_or("Invalid clipboard text").and_then(|n|String::from_utf16(&units[..n]).map_err(|_|"Invalid clipboard text"));
   GlobalUnlock(data);result
 })();
 CloseClipboard();result
}
unsafe fn paste(h:H)->Result<(),&'static str>{
 let text=editor::editor_text(&clipboard(h)?);
 let mut current=[0u16;2049];
 let n=GetWindowTextW(h,current.as_mut_ptr(),current.len() as i32).max(0) as usize;
 let(mut start,mut end)=(0u32,0u32);
 SendMessageW(h,0xb0,(&mut start as *mut u32) as usize,(&mut end as *mut u32) as isize);
 let a=(start as usize).min(n);let b=(end as usize).min(n).max(a);
 let insert:Vec<_>=text.encode_utf16().collect();
 let mut combined=current[..a].to_vec();combined.extend_from_slice(&insert);combined.extend_from_slice(&current[b..n]);
 let combined=String::from_utf16(&combined).map_err(|_|"Invalid text selection")?;
 if !editor::fits(&combined){return Err("Pasted text exceeds the macro editor limit.");}
 SendMessageW(h,0xc2,1,wide(&text).as_ptr() as isize);Ok(())
}
unsafe extern "system" fn proc(h:H,msg:u32,a:usize,b:isize)->isize{
 // Handle standard keyboard shortcuts directly as well as context-menu WM_PASTE.
 if msg==0x102 && a==0x16{return 0;} // translated Ctrl+V after the keydown
 if msg==0x302 || (msg==0x100 && ((a==0x56 && GetKeyState(0x11)<0 && GetKeyState(0x12)>=0)||(a==0x2d && GetKeyState(0x10)<0))){
   if let Err(e)=paste(h){MessageBoxW(h,wide(e).as_ptr(),wide("Pegasus Control").as_ptr(),0x40);}
   return 0;
 }
 CallWindowProcW(OLD.load(Ordering::Relaxed),h,msg,a,b)
}
