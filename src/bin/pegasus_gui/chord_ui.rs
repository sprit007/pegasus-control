//! Explicit, focused assignment capture. No hooks, background keyboard input,
//! raw-input registration, injection, file writes or HID access.
use pegasus_control::chords::{Capture,Captured,Input,Kind,virtual_key};
use std::{ffi::c_void,ptr::{null,null_mut},sync::{OnceLock,atomic::{AtomicIsize,Ordering}}};
type H=*mut c_void;type W=usize;type L=isize;
#[repr(C)]struct Point{x:i32,y:i32}
#[repr(C)]struct Msg{hwnd:H,message:u32,wparam:W,lparam:L,time:u32,pt:Point,private:u32}
#[repr(C)]struct WndClass{style:u32,proc:Option<unsafe extern "system" fn(H,u32,W,L)->L>,cls_extra:i32,wnd_extra:i32,instance:H,icon:H,cursor:H,background:H,menu:*const u16,class:*const u16}
#[link(name="user32")]
extern "system"{
 fn RegisterClassW(c:*const WndClass)->u16;
 fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,cx:i32,cy:i32,parent:H,menu:H,inst:H,param:H)->H;
 fn DefWindowProcW(h:H,m:u32,a:W,b:L)->L;
 fn CallWindowProcW(p:L,h:H,m:u32,a:W,b:L)->L;
 fn SetWindowLongPtrW(h:H,i:i32,v:L)->L;
 fn GetParent(h:H)->H;
 fn PostMessageW(h:H,m:u32,a:W,b:L)->i32;
 fn SendMessageW(h:H,m:u32,a:W,b:L)->L;
 fn SetWindowTextW(h:H,s:*const u16)->i32;
 fn GetMessageW(m:*mut Msg,h:H,min:u32,max:u32)->i32;
 fn TranslateMessage(m:*const Msg)->i32;
 fn DispatchMessageW(m:*const Msg)->L;
 fn IsDialogMessageW(h:H,m:*mut Msg)->i32;
 fn SetFocus(h:H)->H;
 fn GetFocus()->H;
 fn GetForegroundWindow()->H;
 fn SetForegroundWindow(h:H)->i32;
 fn GetKeyState(key:i32)->i16;
 fn GetSysColorBrush(i:i32)->H;
 fn LoadCursorW(inst:H,name:*const u16)->H;
 fn EnableWindow(h:H,e:i32)->i32;
 fn ShowWindow(h:H,c:i32)->i32;
 fn DestroyWindow(h:H)->i32;
 fn MessageBoxW(h:H,t:*const u16,c:*const u16,f:u32)->i32;
 fn PostQuitMessage(c:i32);
}
const CLASS:&str="PegasusAssignmentCapture";
const COMMAND:u32=0x8070;const LOST:u32=0x8071;const CLOSE:u32=0x8072;
const START:W=401;const USE:W=402;const CANCEL:W=403;
const CHILD:u32=0x40000000;const VISIBLE:u32=0x10000000;const TAB:u32=0x10000;
static REGISTERED:OnceLock<bool>=OnceLock::new();
static PAD_OLD:AtomicIsize=AtomicIsize::new(0);
fn w(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
unsafe fn set(h:H,t:&str){SetWindowTextW(h,w(t).as_ptr());}
unsafe fn enable(h:H,on:bool){EnableWindow(h,on as i32);}
unsafe extern "system" fn proc(h:H,m:u32,a:W,b:L)->L{
 match m{
  0x111=>{let id=a&0xffff;if (a>>16)&0xffff==0{
   if matches!(id,START|USE|CANCEL){PostMessageW(h,COMMAND,id,0);}
   else if id==2{PostMessageW(h,CLOSE,0,0);}
  }0},
  0x10=>{PostMessageW(h,CLOSE,0,0);0},
  0x6 if a&0xffff==0=>{PostMessageW(h,LOST,0,0);DefWindowProcW(h,m,a,b)},
  _=>DefWindowProcW(h,m,a,b)
 }
}
unsafe extern "system" fn pad_proc(h:H,m:u32,a:W,b:L)->L{
 if matches!(m,0x8|0x1f){PostMessageW(GetParent(h),LOST,0,0);}
 CallWindowProcW(PAD_OLD.load(Ordering::Relaxed),h,m,a,b)
}
struct Controls{window:H,pad:H,status:H,start:H,accept:H,cancel:H}
impl Controls{
 unsafe fn make(owner:H,inst:H,scale:i32,font:H,kind:Kind)->Option<Self>{
  if !*REGISTERED.get_or_init(||{
   let name=w(CLASS);let wc=WndClass{style:0,proc:Some(proc),cls_extra:0,wnd_extra:0,instance:inst,icon:null_mut(),cursor:LoadCursorW(null_mut(),32512 as *const u16),background:GetSysColorBrush(15),menu:null(),class:name.as_ptr()};
   RegisterClassW(&wc)!=0
  }){return None;}
  let s=|v:i32|v*scale/96;
  let title=match kind{Kind::Single=>"Capture Single Key",Kind::Combo=>"Capture Combo Key",Kind::Fire=>"Capture Fire Key"};
  let window=CreateWindowExW(0,w(CLASS).as_ptr(),w(title).as_ptr(),0x00c80000,i32::MIN,i32::MIN,s(610),s(340),owner,null_mut(),inst,null_mut());
  if window.is_null(){return None;}
  let c=|class:&str,text:&str,style:u32,ex:u32,id:W,x:i32,y:i32,cx:i32,cy:i32|{
   let h=CreateWindowExW(ex,w(class).as_ptr(),w(text).as_ptr(),CHILD|VISIBLE|style,s(x),s(y),s(cx),s(cy),window,id as H,inst,null_mut());
   if !h.is_null(){SendMessageW(h,0x30,font as W,1);}h
  };
  let instruction=match kind{
   Kind::Single=>"Press Start, then press and release one supported key.",
   Kind::Combo=>"Press Start, hold a modifier and one ordinary key together, then release all keys.",
   Kind::Fire=>"Press Start, then click and release Left, Right or Middle inside the capture area."
  };
  let note=match kind{
   Kind::Combo=>"More than one ordinary key is displayed but cannot be assigned. Windows-reserved shortcuts may leave capture; use the manual controls instead.",
   Kind::Fire=>"Only the mouse button is selected. Click count and delay stay unchanged.",
   Kind::Single=>"Only supported keys can be assigned. The existing key list remains available."
  };
  let labels=[
   c("STATIC",instruction,0,0,0,18,12,555,42),
   c("STATIC",note,0,0,0,18,169,555,49)
  ];
  let pad=c("STATIC","Captured input appears here",TAB|0x100|0x200|1,0x200,0,18,59,555,45);
  let status=c("STATIC","Ready. Capture is local to this window.",0,0,0,18,110,555,58);
  let start=c("BUTTON","Start capture",TAB,0,START,18,231,171,34);
  let accept=c("BUTTON","Use selection",TAB,0,USE,210,231,171,34);
  let cancel=c("BUTTON","Cancel",TAB,0,CANCEL,402,231,171,34);
  if labels.into_iter().chain([pad,status,start,accept,cancel]).any(|h|h.is_null()){DestroyWindow(window);return None;}
  let old=SetWindowLongPtrW(pad,-4,pad_proc as *const () as usize as L);
  if old==0{DestroyWindow(window);return None;}PAD_OLD.store(old,Ordering::Relaxed);
  Some(Self{window,pad,status,start,accept,cancel})
 }
 unsafe fn state(&self,active:bool,ready:bool){
  enable(self.start,!active);enable(self.accept,!active&&ready);enable(self.cancel,true);
 }
 unsafe fn focus_valid(&self)->bool{GetFocus()==self.pad&&GetForegroundWindow()==self.window}
}
fn decode(kind:Kind,m:u32,a:W,b:L)->Result<Option<(Input,bool,bool)>,&'static str>{
 match m{
  0x100|0x101|0x104|0x105=>{
   if kind==Kind::Fire{return Err("Use a mouse button for Fire Key.");}
   // VK_PROCESSKEY and VK_PACKET etc. are rejected by Capture.
   let flags=b as u32;let key=virtual_key(a as u32,flags)?;
   let down=matches!(m,0x100|0x104);
   Ok(Some((Input::Key(key),down,down&&flags&(1<<30)!=0)))
  },
  0x201..=0x209=>{
   if kind!=Kind::Fire{return Err("Use the keyboard for this action.");}
   let (button,down)=match m{
    0x201|0x203=>(0,true),0x202=>(0,false),
    0x204|0x206=>(1,true),0x205=>(1,false),
    0x207|0x209=>(2,true),0x208=>(2,false),_=>unreachable!()
   };Ok(Some((Input::Mouse(button),down,false)))
  },
  0x20a..=0x20e=>Err("Only Left, Right and Middle clicks are supported for Fire Key."),
  _=>Ok(None)
 }
}
fn input_message(m:u32)->bool{matches!(m,0x100..=0x109|0x201..=0x20e)}
fn outside_click(m:u32)->bool{matches!(m,0x201|0x203|0x204|0x206|0x207|0x209|0x20b|0x20d|0xa1|0xa3|0xa4|0xa6|0xa7|0xa9|0xab|0xad)}
pub unsafe fn run(owner:H,inst:H,scale:i32,font:H,kind:Kind)->Option<Captured>{
 let Some(c)=Controls::make(owner,inst,scale,font,kind) else{
  MessageBoxW(owner,w("Could not open the capture window. Manual controls remain available.").as_ptr(),w("Pegasus Control").as_ptr(),0x40);return None;
 };
 EnableWindow(owner,0);ShowWindow(c.window,5);SetForegroundWindow(c.window);c.state(false,false);SetFocus(c.start);
 let mut active:Option<Capture>=None;let mut ready=None;let mut result=None;
 let mut msg:Msg=std::mem::zeroed();
 loop{
  let r=GetMessageW(&mut msg,null_mut(),0,0);
  if r<=0{if r==0{PostQuitMessage(msg.wparam as i32);}break;}
  // Never accept a partial take after leaving the pad or switching applications.
  if active.is_some()&&(!c.focus_valid()||(msg.hwnd==c.window&&msg.message==LOST)||(outside_click(msg.message)&&msg.hwnd!=c.pad)){
   active=None;ready=None;c.state(false,false);set(c.status,"Capture cancelled: focus left the capture area. Start again.");
  }
  if msg.hwnd==c.window{match msg.message{
   CLOSE=>break,LOST=>continue,
   COMMAND=>{
    match msg.wparam{
     CANCEL=>break,
     USE if active.is_none()&&ready.is_some()=>{result=ready;break;},
     START if active.is_none()=>{
      ready=None;c.state(false,false);set(c.pad,"");
      // A pre-held modifier or mouse button cannot become part of a fresh take.
      if [0x10,0x11,0x12,0x5b,0x5c,1,2,4].into_iter().any(|v|GetKeyState(v)<0){
       set(c.status,"Release all modifiers and mouse buttons before starting.");continue;
      }
      SetFocus(c.pad);
      if c.focus_valid(){
       active=Some(Capture::new(kind));c.state(true,false);
       set(c.status,if kind==Kind::Fire{"Click inside the area, then release."}else{"Press the whole chord, then release every key."});
      }else{set(c.status,"Capture area could not obtain focus. Start again.");}
     },
     _=>{}
    }continue;
   },
   _=>{}
  }}
  if msg.hwnd==c.pad&&active.is_some()&&input_message(msg.message){
   let take=active.as_mut().unwrap();
   let r=match decode(kind,msg.message,msg.wparam,msg.lparam){
    Ok(Some((input,down,repeat)))=>take.event(input,down,repeat),
    Ok(None)=>Ok(None),Err(e)=>Err(e)
   };
   set(c.pad,&take.label());
   match r{
    Ok(None)=>{},
    Ok(Some(value))=>{ready=Some(value);active=None;c.state(false,true);set(c.status,"Selection ready. Review it, then choose Use selection or Cancel.");SetFocus(c.accept);},
    Err(e)=>{ready=None;active=None;c.state(false,false);set(c.status,e);SetFocus(c.start);}
   }
   continue; // No character translation, normal control handling or injection.
  }
  if IsDialogMessageW(c.window,&mut msg)==0{TranslateMessage(&msg);DispatchMessageW(&msg);}
 }
 EnableWindow(owner,1);DestroyWindow(c.window);SetForegroundWindow(owner);
 result
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn message_translation(){
  assert_eq!(decode(Kind::Combo,0x104,0x12,1<<24),Ok(Some((Input::Key(0xa5),true,false))));
  assert_eq!(decode(Kind::Combo,0x105,0x12,1<<24),Ok(Some((Input::Key(0xa5),false,false))));
  assert_eq!(decode(Kind::Single,0x100,0x41,1<<30),Ok(Some((Input::Key(0x41),true,true))));
  assert!(decode(Kind::Single,0x100,0x0d,1<<24).is_err());
  assert_eq!(decode(Kind::Fire,0x204,0,0),Ok(Some((Input::Mouse(1),true,false))));
  assert_eq!(decode(Kind::Fire,0x208,0,0),Ok(Some((Input::Mouse(2),false,false))));
  assert!(decode(Kind::Fire,0x20b,0,0).is_err());
  assert!(decode(Kind::Combo,0x201,0,0).is_err());
  assert!(decode(Kind::Fire,0x100,0x41,0).is_err());
 }
}
