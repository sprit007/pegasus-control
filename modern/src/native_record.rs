//! Same-window input routing while the Slint recorder is open. No hooks or
//! background capture. Mouse coordinates are physical client pixels.
use std::{cell::RefCell,ffi::c_void};
use pegasus_control::recording::Commit;
use crate::record_session::{Session,View,regions};
type H=*mut c_void;
type Proc=unsafe extern "system" fn(H,u32,usize,isize,usize,usize)->isize;
const ID:usize=0x50454752;
#[repr(C)]struct Rect{left:i32,top:i32,right:i32,bottom:i32}
#[repr(C)]struct TrackMouse{size:u32,flags:u32,hwnd:H,hover:u32}
#[link(name="comctl32")]extern "system"{
 fn SetWindowSubclass(h:H,p:Proc,id:usize,data:usize)->i32;
 fn RemoveWindowSubclass(h:H,p:Proc,id:usize)->i32;
 fn DefSubclassProc(h:H,m:u32,a:usize,b:isize)->isize;
}
#[link(name="user32")]extern "system"{
 fn GetForegroundWindow()->H;
 fn GetFocus()->H;
 fn GetKeyState(key:i32)->i16;
 fn GetClientRect(h:H,r:*mut Rect)->i32;
 fn GetMessageTime()->i32;
 fn TrackMouseEvent(t:*mut TrackMouse)->i32;
}
struct Router{hwnd:H,session:Session,scale:f32,tracking:bool}
thread_local!{static ROUTER:RefCell<Option<Router>>=const{RefCell::new(None)};}
fn coords(b:isize)->(i16,i16){(b as i16,((b as usize>>16)&0xffff)as i16)}
unsafe extern "system" fn route(h:H,m:u32,a:usize,b:isize,id:usize,_:usize)->isize{
 if m==0x82{
  let _=ROUTER.try_with(|slot|{if let Ok(mut slot)=slot.try_borrow_mut(){if slot.as_ref().is_some_and(|r|r.hwnd==h){*slot=None;}}});
  RemoveWindowSubclass(h,route,id);return DefSubclassProc(h,m,a,b);
 }
 let consume=ROUTER.try_with(|slot|{
  let Ok(mut slot)=slot.try_borrow_mut()else{return false;};
  let Some(r)=slot.as_mut()else{return false;};if r.hwnd!=h{return false;}
  let s=&mut r.session;
  if matches!(m,0x8|0x1f|0x2a3|0x231|0x2e0) || (m==0x6 && a&0xffff==0)||(m==0x5&&a==1){
   if m==0x2a3{r.tracking=false;s.position(None,GetMessageTime() as u32);}else{s.interrupt();}
  }
  if !s.listening(){return false;}
  if GetForegroundWindow()!=h||GetFocus()!=h{s.interrupt();return false;}
  let time=GetMessageTime() as u32;
  if matches!(m,0x100|0x101|0x104|0x105){s.key_message(m,a,b,time);return true;}
  if matches!(m,0x102|0x103|0x106|0x107|0x109){return true;}
  if matches!(m,0x200..=0x20e){
   // Wheel lParam is screen-relative; reject without interpreting it as a pixel.
   if matches!(m,0x20a|0x20e){s.mouse_message(m,a,time,(0,0));return true;}
   let (x,y)=coords(b);let mut rect=Rect{left:0,top:0,right:0,bottom:0};
   if GetClientRect(h,&mut rect)==0{s.interrupt();return false;}
   let (pad,control)=regions(rect.right,rect.bottom,r.scale,x,y);
   if pad&&!r.tracking{
    let mut t=TrackMouse{size:std::mem::size_of::<TrackMouse>() as u32,flags:2,hwnd:h,hover:0};
    if TrackMouseEvent(&mut t)==0{s.interrupt();return true;}
    r.tracking=true;
   }
   if m==0x200{s.position(if pad{Some((x,y))}else{None},time);return pad;}
   if pad{s.mouse_message(m,a,time,(x,y));return true;}
   s.position(None,time);
   if !control||!matches!(m,0x201|0x202){s.interrupt();return true;}
  }
  false
 }).unwrap_or(false);
 if consume{0}else{DefSubclassProc(h,m,a,b)}
}
pub struct Job{pub active:usize,pub slot:usize,pub original:String,hwnd:H}
impl Job{
 pub fn open(active:usize,slot:usize,original:String)->Result<Self,String>{
  let hwnd=crate::background::main_window().ok_or("Cannot locate the Pegasus window.")?;
  if ROUTER.with(|s|s.borrow().is_some()){return Err("Another recording is already open.".into());}
  if unsafe{SetWindowSubclass(hwnd,route,ID,0)}==0{return Err("Unable to enable focused recording.".into());}
  ROUTER.with(|s|*s.borrow_mut()=Some(Router{hwnd,session:Session::new(),scale:1.,tracking:false}));
  Ok(Self{active,slot,original,hwnd})
 }
 fn with<R>(&self,f:impl FnOnce(&mut Router)->R)->Option<R>{
  ROUTER.with(|slot|{let mut slot=slot.borrow_mut();let r=slot.as_mut()?;if r.hwnd!=self.hwnd{return None;}Some(f(r))})
 }
 pub fn start(&self,mode:i32,fixed:&str,movement:bool,scale:f32){
  let allowed=unsafe{GetForegroundWindow()==self.hwnd&&GetFocus()==self.hwnd&&![0x10,0x11,0x12,0x5b,0x5c,1,2,4,5,6].into_iter().any(|k|GetKeyState(k)<0)};
  self.with(|r|{r.scale=scale.max(0.5);r.tracking=false;r.session.start(allowed,mode,fixed,movement);});
 }
 pub fn stop(&self){self.with(|r|r.session.stop());}
 pub fn outside(&self){self.with(|r|r.session.interrupt());}
 pub fn view(&self)->View{self.with(|r|r.session.view()).unwrap_or_else(||View{listening:false,ready:false,error:true,text:String::new(),status:"Recording window changed. Close this dialog and try again.".into()})}
 pub fn combined(&self,mode:Commit)->Option<String>{self.with(|r|r.session.combined(&self.original,mode)).flatten()}
}
impl Drop for Job{fn drop(&mut self){
 let removed=ROUTER.with(|slot|{let mut slot=slot.borrow_mut();if slot.as_ref().is_some_and(|r|r.hwnd==self.hwnd){*slot=None;true}else{false}});
 if removed{unsafe{RemoveWindowSubclass(self.hwnd,route,ID);}}
}}
