//! Window-local input routing on the Slint UI thread, only while the integrated
//! capture dialog is visible. No global hooks, raw input or extra window.
use std::{cell::RefCell,ffi::c_void};
use pegasus_control::{buttons::Assignment,chords::Captured};
use crate::capture_session::{Session,View};
type H=*mut c_void;
type Proc=unsafe extern "system" fn(H,u32,usize,isize,usize,usize)->isize;
const ID:usize=0x50454743;
#[link(name="comctl32")]extern "system"{
 fn SetWindowSubclass(h:H,p:Proc,id:usize,data:usize)->i32;
 fn RemoveWindowSubclass(h:H,p:Proc,id:usize)->i32;
 fn DefSubclassProc(h:H,m:u32,a:usize,b:isize)->isize;
}
#[link(name="user32")]extern "system"{
 fn GetForegroundWindow()->H;
 fn GetFocus()->H;
 fn GetKeyState(key:i32)->i16;
}
// A single short-lived UI-thread session, no raw pointer to Rust state is
// stored in Windows. Even failed subclass removal cannot leave a dangling
// reference or an active listener.
thread_local!{static ROUTER:RefCell<Option<(H,Session)>>=const{RefCell::new(None)};}
unsafe extern "system" fn route(h:H,m:u32,a:usize,b:isize,id:usize,_data:usize)->isize{
 if m==0x82{ // WM_NCDESTROY
  let _=ROUTER.try_with(|slot|{if let Ok(mut slot)=slot.try_borrow_mut(){if slot.as_ref().is_some_and(|(w,_)|*w==h){*slot=None;}}});
  RemoveWindowSubclass(h,route,id);
  return DefSubclassProc(h,m,a,b);
 }
 let consume=ROUTER.try_with(|slot|{
  let Ok(mut slot)=slot.try_borrow_mut()else{return false;};
  let Some((window,s))=slot.as_mut()else{return false;};
  if *window!=h{return false;}
  if matches!(m,0x8|0x1f) || (m==0x6 && a&0xffff==0) || (m==0x5 && a==1){s.focus_lost();}
  if matches!(m,0x100|0x101|0x104|0x105) && s.listening(){
   if GetForegroundWindow()==h && GetFocus()==h{s.key_message(m,a,b);}else{s.focus_lost();}
   true
  }else if matches!(m,0x102|0x103|0x106|0x107|0x109){
   // TranslateMessage may already have queued a character for a captured key.
   // The entire modal uses a non-editable focus sink, so discard these.
   true
  }else{false}
 }).unwrap_or(false);
 if consume{0}else{DefSubclassProc(h,m,a,b)}
}
pub struct Job{
 pub active:usize,pub slot:usize,pub original:Assignment,
 hwnd:H,
}
impl Job{
 pub fn open(active:usize,slot:usize,original:Assignment)->Result<Self,String>{
  let kind=crate::model::capture_kind(original.action).ok_or("This action does not support capture.")?;
  let hwnd=crate::background::main_window().ok_or("Cannot locate the Pegasus window.")?;
  if ROUTER.with(|s|s.borrow().is_some()){return Err("Another capture is already open.".into());}
  if unsafe{SetWindowSubclass(hwnd,route,ID,0)}==0{return Err("Unable to enable focused capture.".into());}
  ROUTER.with(|s|*s.borrow_mut()=Some((hwnd,Session::new(kind))));
  Ok(Self{active,slot,original,hwnd})
 }
 fn with<R>(&self,f:impl FnOnce(&mut Session)->R)->Option<R>{
  ROUTER.with(|slot|{
   let mut slot=slot.borrow_mut();
   let (h,s)=slot.as_mut()?;if *h!=self.hwnd{return None;}Some(f(s))
  })
 }
 pub fn start(&self){
  let allowed=unsafe{
   GetForegroundWindow()==self.hwnd && GetFocus()==self.hwnd &&
   ![0x10,0x11,0x12,0x5b,0x5c,1,2,4].into_iter().any(|k|GetKeyState(k)<0)
  };
  let _=self.with(|s|s.start(allowed));
 }
 pub fn outside(&self){let _=self.with(|s|s.reject("Capture interrupted. Start again inside the capture dialog."));}
 pub fn mouse(&self,button:usize,down:bool){
  let _=self.with(|s|{
   if unsafe{GetForegroundWindow()!=self.hwnd||GetFocus()!=self.hwnd}{s.focus_lost();return;}
   s.mouse(button,down);
  });
 }
 pub fn view(&self)->View{self.with(|s|s.view()).unwrap_or_else(||View{listening:false,ready:false,label:String::new(),status:"Capture window changed. Close this dialog and try again.".into(),error:true})}
 pub fn selected(&self)->Option<Captured>{self.with(|s|s.selected()).flatten()}
}
impl Drop for Job{
 fn drop(&mut self){
  let removed=ROUTER.with(|slot|{
   let mut slot=slot.borrow_mut();
   if slot.as_ref().is_some_and(|(h,_)|*h==self.hwnd){*slot=None;true}else{false}
  });
  if removed{unsafe{RemoveWindowSubclass(self.hwnd,route,ID);}}
 }
}
