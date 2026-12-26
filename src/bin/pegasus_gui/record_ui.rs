//! Owned native recorder window. Only messages addressed to the focused pad
//! are interpreted; no hooks, raw-input registration, polling, injection or HID.
use pegasus_control::{editor,recording::{self,Commit,Input,MotionSampler,Recorder,Timing}};
use std::{ffi::c_void,ptr::{null,null_mut},sync::{OnceLock,atomic::{AtomicIsize,Ordering}}};
type H=*mut c_void;
type W=usize;type L=isize;
#[repr(C)]struct Point{x:i32,y:i32}
#[repr(C)]struct TrackMouse{size:u32,flags:u32,hwnd:H,hover:u32}
#[repr(C)]struct Rect{left:i32,top:i32,right:i32,bottom:i32}
#[repr(C)]struct Msg{hwnd:H,message:u32,wparam:W,lparam:L,time:u32,pt:Point,private:u32}
#[repr(C)]struct WndClass{style:u32,proc:Option<unsafe extern "system" fn(H,u32,W,L)->L>,cls_extra:i32,wnd_extra:i32,instance:H,icon:H,cursor:H,background:H,menu:*const u16,class:*const u16}
#[link(name="user32")]
extern "system"{
 fn RegisterClassW(c:*const WndClass)->u16;
 fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,cx:i32,cy:i32,parent:H,menu:H,inst:H,param:H)->H;
 fn DefWindowProcW(h:H,m:u32,a:W,b:L)->L;
 fn CallWindowProcW(proc:L,h:H,m:u32,a:W,b:L)->L;
 fn SetWindowLongPtrW(h:H,index:i32,value:L)->L;
 fn GetParent(h:H)->H;
 fn TrackMouseEvent(t:*mut TrackMouse)->i32;
 fn GetClientRect(h:H,r:*mut Rect)->i32;
 fn PostMessageW(h:H,m:u32,a:W,b:L)->i32;
 fn SendMessageW(h:H,m:u32,a:W,b:L)->L;
 fn SetWindowTextW(h:H,s:*const u16)->i32;
 fn GetWindowTextW(h:H,s:*mut u16,n:i32)->i32;
 fn GetMessageW(m:*mut Msg,h:H,min:u32,max:u32)->i32;
 fn TranslateMessage(msg:*const Msg)->i32;
 fn DispatchMessageW(msg:*const Msg)->L;
 fn IsDialogMessageW(h:H,m:*mut Msg)->i32;
 fn SetFocus(h:H)->H;
 fn GetFocus()->H;
 fn GetKeyState(key:i32)->i16;
 fn GetForegroundWindow()->H;
 fn SetForegroundWindow(h:H)->i32;
 fn GetSysColorBrush(index:i32)->H;
 fn LoadCursorW(inst:H,name:*const u16)->H;
 fn EnableWindow(h:H,e:i32)->i32;
 fn ShowWindow(h:H,cmd:i32)->i32;
 fn DestroyWindow(h:H)->i32;
 fn MessageBoxW(h:H,t:*const u16,c:*const u16,flags:u32)->i32;
 fn PostQuitMessage(code:i32);
}
const CLASS:&str="PegasusFocusedRecorder";
const COMMAND:u32=0x8060;const LOST:u32=0x8061;const CLOSE:u32=0x8062;
const START:usize=300;const STOP:usize=301;const APPEND:usize=302;const REPLACE:usize=303;const CANCEL:usize=304;const MODE:usize=305;const MOTION:usize=306;
const CHILD:u32=0x40000000;const VISIBLE:u32=0x10000000;const TAB:u32=0x10000;
static REGISTERED:OnceLock<bool>=OnceLock::new();
static PAD_OLD:AtomicIsize=AtomicIsize::new(0);
fn w(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
unsafe fn set(h:H,text:&str){SetWindowTextW(h,w(text).as_ptr());}
unsafe fn get(h:H)->String{let mut b=[0u16;32];let n=GetWindowTextW(h,b.as_mut_ptr(),32).max(0) as usize;String::from_utf16_lossy(&b[..n])}
unsafe fn enable(h:H,on:bool){EnableWindow(h,on as i32);}
unsafe fn note(h:H,text:&str){MessageBoxW(h,w(text).as_ptr(),w("Macro recorder").as_ptr(),0x40);}
unsafe extern "system" fn proc(h:H,m:u32,a:W,b:L)->L{
 match m{
  0x111=>{
   let id=a&0xffff;let code=(a>>16)&0xffff;
   if ((START..=CANCEL).contains(&id)&&code==0)||(id==MODE&&code==1){PostMessageW(h,COMMAND,id,code as L);}
   else if id==2&&code==0{PostMessageW(h,CLOSE,0,0);} // Escape when not recording
   0
  },
  0x10=>{PostMessageW(h,CLOSE,0,0);0},
  0x6 if a&0xffff==0=>{PostMessageW(h,LOST,0,0);DefWindowProcW(h,m,a,b)},
  _=>DefWindowProcW(h,m,a,b)
 }
}
unsafe extern "system" fn pad_proc(h:H,m:u32,a:W,b:L)->L{
 if m==0x8{PostMessageW(GetParent(h),LOST,0,0);} // WM_KILLFOCUS
 CallWindowProcW(PAD_OLD.load(Ordering::Relaxed),h,m,a,b)
}
struct Controls{window:H,pad:H,mode:H,delay:H,motion:H,start:H,stop:H,status:H,preview:H,append:H,replace:H,cancel:H}
impl Controls{
 unsafe fn make(owner:H,inst:H,scale:i32,font:H)->Option<Self>{
  if !*REGISTERED.get_or_init(||{
   let name=w(CLASS);
   let wc=WndClass{style:0,proc:Some(proc),cls_extra:0,wnd_extra:0,instance:inst,icon:null_mut(),cursor:LoadCursorW(null_mut(),32512 as *const u16),background:GetSysColorBrush(15),menu:null(),class:name.as_ptr()};
   RegisterClassW(&wc)!=0
  }){return None;}
  let s=|v:i32|v*scale/96;
  let window=CreateWindowExW(0,w(CLASS).as_ptr(),w("Record macro events").as_ptr(),0x00c80000,i32::MIN,i32::MIN,s(720),s(580),owner,null_mut(),inst,null_mut());
  if window.is_null(){return None;}
  let c=|class:&str,text:&str,style:u32,ex:u32,id:usize,x:i32,y:i32,cx:i32,cy:i32|{
   let h=CreateWindowExW(ex,w(class).as_ptr(),w(text).as_ptr(),CHILD|VISIBLE|style,s(x),s(y),s(cx),s(cy),window,id as H,inst,null_mut());
   if !h.is_null(){SendMessageW(h,0x30,font as W,1);}h
  };
  let labels=[
   c("STATIC","Start recording, then press/release keys or click inside the recording area.",0,0,0,18,12,670,24),
   c("STATIC","Timing",0,0,0,18,48,70,24),
   c("STATIC","Fixed ms",0,0,0,330,48,80,24),
   c("STATIC","Movement uses cursor pixels, not raw counts; path and replay are approximate. Wheel unsupported. OS-reserved keys may need manual events.",0,0,0,18,145,670,38),
   c("STATIC","Recorded events (review before appending or replacing)",0,0,0,18,288,670,24),
  ];
  let mode=c("COMBOBOX","",TAB|3|0x200000,0,MODE,92,44,225,160);
  for name in ["Measured delays","Fixed delay","No inserted delays"]{SendMessageW(mode,0x143,0,w(name).as_ptr() as L);}
  SendMessageW(mode,0x14e,0,0);
  let delay=c("EDIT","100",TAB|0x2000|0x80,0x200,0,411,44,75,27);
  SendMessageW(delay,0xc5,4,0);
  let start=c("BUTTON","Start",TAB,0,START,501,42,85,32);
  let stop=c("BUTTON","Stop",TAB,0,STOP,594,42,85,32);
  let status=c("STATIC","Ready. Recording never runs in the background.",0,0,0,18,84,670,36);
  let motion=c("BUTTON","Record cursor movement (approximate)",TAB|3,0,MOTION,18,118,650,24);
  let pad=c("STATIC","Recording area — press Start first",TAB|0x100|0x200|1,0x200,0,18,185,661,95);
  let preview=c("EDIT","",TAB|0x4|0x40|0x800|0x200000,0x200,0,18,313,661,166);
  let append=c("BUTTON","Append recording",TAB,0,APPEND,18,491,200,32);
  let replace=c("BUTTON","Replace events",TAB,0,REPLACE,232,491,200,32);
  let cancel=c("BUTTON","Cancel",TAB,0,CANCEL,479,491,200,32);
  if labels.into_iter().chain([mode,delay,motion,start,stop,status,pad,preview,append,replace,cancel]).any(|h|h.is_null()){
   DestroyWindow(window);return None;
  }
  let old=SetWindowLongPtrW(pad,-4,pad_proc as *const () as usize as L);
  if old==0{DestroyWindow(window);return None;}PAD_OLD.store(old,Ordering::Relaxed);
  Some(Self{window,pad,mode,delay,motion,start,stop,status,preview,append,replace,cancel})
 }
 unsafe fn state(&self,active:bool,ready:bool){
  enable(self.motion,!active);enable(self.start,!active);enable(self.stop,active);enable(self.mode,!active);
  enable(self.delay,!active&&SendMessageW(self.mode,0x147,0,0)==1);
  enable(self.append,!active&&ready);enable(self.replace,!active&&ready);enable(self.cancel,true);
  set(self.pad,if active&&SendMessageW(self.motion,0xf0,0,0)==1{"RECORDING — move, click or press keys here"}else if active{"RECORDING — press keys or click here"}else{"Recording stopped — press Start for a new take"});
 }
 unsafe fn update(&self,r:&Recorder){
  let text=editor::editor_text(&r.text());
  set(self.preview,&text);
  let end=text.encode_utf16().count();SendMessageW(self.preview,0xb1,end,end as L);SendMessageW(self.preview,0xb7,0,0);
  set(self.status,&format!("Recording • {} / 66 events including delays. Release all inputs before Stop.",r.count()));
 }
 unsafe fn stop(&self,r:&Recorder,why:&str)->Option<String>{
  let result=r.finish();
  self.state(false,result.is_ok());
  if GetFocus()==self.pad{SetFocus(self.start);}
  match result{
   Ok(text)=>{set(self.status,&format!("{why} {} events ready. Append, replace or cancel.",r.count()));Some(text)},
   Err(e)=>{set(self.status,&format!("{why} {e}"));None}
  }
 }
}
/// Interpret only a message delivered to the recording pad. The event grammar
/// excludes unsupported controls instead of mapping them to guessed HID codes.
fn input(msg:&Msg)->Result<Option<(Input,bool)>,&'static str>{
 let m=msg.message;let a=msg.wparam;let b=msg.lparam;
 match m{
  0x100|0x104|0x101|0x105=>{
   let down=m==0x100||m==0x104;
   if down&&((b as usize)&(1<<30))!=0{return Ok(None);}
   // Unverified numpad identity is never silently substituted.
   match recording::macro_key_name(a as u32,b as u32)?{
    Some(k)=>Ok(Some((Input::Key(k),down))),
    None=>if down{Err("Unsupported key. Start again using supported keys only.")}else{Ok(None)}
   }
  },
  0x201|0x202|0x203=>Ok(Some((Input::Mouse("LEFT"),m!=0x202))),
  0x204|0x205|0x206=>Ok(Some((Input::Mouse("RIGHT"),m!=0x205))),
  0x207|0x208|0x209=>Ok(Some((Input::Mouse("MIDDLE"),m!=0x208))),
  0x20b|0x20c|0x20d=>match (a>>16)&0xffff{
   1=>Ok(Some((Input::Mouse("BACK"),m!=0x20c))),
   2=>Ok(Some((Input::Mouse("FORWARD"),m!=0x20c))),
   _=>Err("Unsupported mouse button.")
  },
  0x20a|0x20e=>Err("Wheel events are not supported by the verified macro format."),
  _=>Ok(None)
 }
}
fn cursor_position(l:L)->(i16,i16){(l as i16,((l as usize>>16)&0xffff) as i16)}
unsafe fn in_pad(h:H,x:i16,y:i16)->bool{
 let mut rect:Rect=std::mem::zeroed();
 GetClientRect(h,&mut rect)!=0&&i32::from(x)>=rect.left&&i32::from(x)<rect.right&&i32::from(y)>=rect.top&&i32::from(y)<rect.bottom
}
unsafe fn track_leave(h:H)->bool{
 let mut t=TrackMouse{size:std::mem::size_of::<TrackMouse>() as u32,flags:2,hwnd:h,hover:0};
 TrackMouseEvent(&mut t)!=0
}
fn input_message(m:u32)->bool{matches!(m,0x100..=0x109|0x201..=0x20e)}
fn mouse_down(m:u32)->bool{matches!(m,0x201|0x203|0x204|0x206|0x207|0x209|0x20b|0x20d|0xa1|0xa3|0xa4|0xa6|0xa7|0xa9|0xab|0xad)}
unsafe fn modifier_held()->bool{[0x10,0x11,0x12,0x5b,0x5c].into_iter().any(|v|GetKeyState(v)<0)}

/// Modal only while explicitly opened from Macros; all state is stack-local.
pub unsafe fn run(owner:H,inst:H,scale:i32,font:H,old:&str)->Option<String>{
 let Some(c)=Controls::make(owner,inst,scale,font) else{note(owner,"Unable to open the macro recording window.");return None;};
 EnableWindow(owner,0);ShowWindow(c.window,5);SetForegroundWindow(c.window);c.state(false,false);SetFocus(c.start);
 let mut active:Option<Recorder>=None;let mut ready:Option<String>=None;let mut result=None;
 let mut motion=MotionSampler::default();let mut movement=false;let mut tracking=false;
 let mut msg:Msg=std::mem::zeroed();
 loop{
  let status=GetMessageW(&mut msg,null_mut(),0,0);
  if status<=0{if status==0{PostQuitMessage(msg.wparam as i32);}break;}
  // Focus or window loss always stops a take. An outside click is never recorded.
  if active.is_some()&&(GetFocus()!=c.pad||GetForegroundWindow()!=c.window||(msg.hwnd==c.window&&msg.message==LOST)||(mouse_down(msg.message)&&msg.hwnd!=c.pad)){
   let mut r=active.take().unwrap();
   if msg.hwnd==c.stop&&mouse_down(msg.message){if movement{let _=motion.flush(&mut r);}ready=c.stop(&r,"Stopped.");}
   else{r.invalidate("Focus left recording area. Partial take discarded.");ready=c.stop(&r,"Recording cancelled.");}
  }
  if msg.hwnd==c.window{
   match msg.message{
    CLOSE=>break,
    LOST=>continue,
    COMMAND=>{
     match msg.wparam{
      CANCEL=>break,
      START if active.is_none()=>{
       if modifier_held(){note(c.window,"Release Ctrl, Shift, Alt and Windows keys before starting.");continue;}
       let timing=if SendMessageW(c.mode,0x147,0,0)==1{
        match get(c.delay).parse::<u16>(){Ok(n)=>Timing::Fixed(n),Err(_)=>{note(c.window,"Enter a fixed delay of 10–3000 ms.");continue;}}
       }else if SendMessageW(c.mode,0x147,0,0)==2{Timing::None}else{Timing::Elapsed};
       match Recorder::new(timing){
        Ok(r)=>{
         ready=None;motion=MotionSampler::default();movement=SendMessageW(c.motion,0xf0,0,0)==1;tracking=false;set(c.preview,"");c.state(true,false);SetFocus(c.pad);
         if GetFocus()!=c.pad||GetForegroundWindow()!=c.window{c.state(false,false);set(c.status,"Could not focus the recording area. Try Start again.");}
         else{c.update(&r);active=Some(r);}
        },
        Err(e)=>note(c.window,&e)
       }
      },
      STOP=>{if let Some(mut r)=active.take(){if movement{let _=motion.flush(&mut r);}ready=c.stop(&r,"Stopped.");}},
      MODE if msg.lparam==1&&active.is_none()=>c.state(false,ready.is_some()),
      APPEND|REPLACE if active.is_none()=>{
       if let Some(take)=&ready{
        let mode=if msg.wparam==APPEND{Commit::Append}else{Commit::Replace};
        match recording::combine(old,take,mode){
         Ok(text)=>{
          if mode==Commit::Replace&&!old.trim().is_empty()&&MessageBoxW(c.window,w("Replace all existing events in the selected local macro?").as_ptr(),w("Replace macro events").as_ptr(),0x34|0x100)!=6{continue;}
          result=Some(text);break;
         },
         Err(e)=>note(c.window,&e)
        }
       }
      },
      _=>{}
     }
     continue;
    },
    _=>{}
   }
  }
  if movement&&active.is_some()&&((msg.hwnd==c.pad&&matches!(msg.message,0x200|0x2a3))||(msg.hwnd!=c.pad&&msg.message==0x200)){
   let r=active.as_mut().unwrap();
   let change=if msg.hwnd!=c.pad||msg.message==0x2a3{
    if msg.message==0x2a3{tracking=false;}
    motion.leave(r)
   }else{
    let (x,y)=cursor_position(msg.lparam);
    if !in_pad(c.pad,x,y){motion.leave(r)}
    else if !tracking&&!track_leave(c.pad){
     let e="Unable to track recording area exit. Start a new take.";r.invalidate(e);Err(e.into())
    }else{
     tracking=true;motion.position(r,x,y,msg.time)
    }
   };
   match change{Ok(true)=>c.update(r),Ok(false)=>{},Err(_)=>{let r=active.take().unwrap();ready=c.stop(&r,"Recording rejected.");}}
   if msg.hwnd==c.pad{continue;}
  }
  if msg.hwnd==c.pad&&active.is_some()&&input_message(msg.message){
   let r=active.as_mut().unwrap();
   let decoded=input(&msg);
   let change=match decoded{Ok(Some((key,down)))=>{
    let moved=if movement{
     // Capture a click's last in-pad position before its button event;
     // first in-pad position anchors rather than generating a jump.
     let pos=if matches!(key,Input::Mouse(_)){
      let (x,y)=cursor_position(msg.lparam);
      if in_pad(c.pad,x,y){
       if !tracking&&!track_leave(c.pad){let e="Unable to track recording area exit.";r.invalidate(e);Err(e.into())}
       else{tracking=true;motion.position(r,x,y,msg.time)}
      }else{motion.leave(r)}
     }else{Ok(false)};
     pos.and_then(|a|motion.flush(r).map(|b|a||b))
    }else{Ok(false)};
    moved.and_then(|a|r.event(key,down,msg.time).map(|b|a||b))
   },Ok(None)=>Ok(false),Err(e)=>{r.invalidate(e);Err(e.into())}};
   match change{Ok(true)=>c.update(r),Ok(false)=>{},Err(_)=>{let r=active.take().unwrap();ready=c.stop(&r,"Recording rejected.");}}
   continue; // Never translate or dispatch recorded keys/clicks.
  }
  if IsDialogMessageW(c.window,&mut msg)==0{TranslateMessage(&msg);DispatchMessageW(&msg);}
 }
 // Cancellation, close, or message-loop failure discards the volatile take.
 EnableWindow(owner,1);DestroyWindow(c.window);SetForegroundWindow(owner);
 result
}
#[cfg(test)]
mod tests{
 use super::*;
 fn m(message:u32,wparam:W,lparam:L)->Msg{Msg{hwnd:null_mut(),message,wparam,lparam,time:0,pt:Point{x:0,y:0},private:0}}
 #[test]fn modifier_message_translation(){
  assert_eq!(input(&m(0x100,0x11,1<<24)),Ok(Some((Input::Key("RCTRL"),true))));
  assert_eq!(input(&m(0x101,0x11,1<<24)),Ok(Some((Input::Key("RCTRL"),false))));
  assert_eq!(input(&m(0x104,0x12,1<<24)),Ok(Some((Input::Key("RALT"),true))));
  assert_eq!(input(&m(0x105,0x12,1<<24)),Ok(Some((Input::Key("RALT"),false))));
  assert_eq!(input(&m(0x100,0x10,0x36<<16)),Ok(Some((Input::Key("RSHIFT"),true))));
  assert!(input(&m(0x100,0x86,0)).is_err());
 }
 #[test]fn signed_cursor_coordinates(){assert_eq!(cursor_position(0xfffe_ffffusize as L),(-1,-2));assert_eq!(cursor_position(0x0064_0032),(50,100));}
 #[test]fn input_translation(){
  assert_eq!(input(&m(0x100,0x41,0)),Ok(Some((Input::Key("A"),true))));
  assert_eq!(input(&m(0x101,0x41,0)),Ok(Some((Input::Key("A"),false))));
  assert_eq!(input(&m(0x100,0x41,1<<30)),Ok(None));
  assert_eq!(input(&m(0x20b,2<<16,0)),Ok(Some((Input::Mouse("FORWARD"),true))));
  assert_eq!(input(&m(0x20c,1<<16,0)),Ok(Some((Input::Mouse("BACK"),false))));
  assert_eq!(input(&m(0x203,0,0)),Ok(Some((Input::Mouse("LEFT"),true))));
  assert_eq!(input(&m(0x100,0x11,0)),Ok(Some((Input::Key("LCTRL"),true))));assert!(input(&m(0x20a,0,0)).is_err());
  assert!(input(&m(0x100,0x0d,1<<24)).is_err());
 }
}
