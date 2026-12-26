//! Presentation state for the existing, verified focused chord engine.
//! Never sends HID reports or modifies a profile.
use pegasus_control::chords::{Capture,Captured,Input,Kind,virtual_key};

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct View {pub listening:bool,pub ready:bool,pub label:String,pub status:String,pub error:bool}

pub struct Session{
 pub kind:Kind,
 take:Option<Capture>,ready:Option<Captured>,label:String,status:String,error:bool,
}
impl Session{
 pub fn new(kind:Kind)->Self{Self{kind,take:None,ready:None,label:String::new(),status:"Select Start capture when ready.".into(),error:false}}
 pub fn view(&self)->View{View{listening:self.take.is_some(),ready:self.ready.is_some(),label:self.label.clone(),status:self.status.clone(),error:self.error}}
 pub fn listening(&self)->bool{self.take.is_some()}
 pub fn selected(&self)->Option<Captured>{self.ready}
 pub fn start(&mut self,allowed:bool){
  self.take=None;self.ready=None;self.label.clear();self.error=!allowed;
  if allowed{
   self.take=Some(Capture::new(self.kind));
   self.status=if self.kind==Kind::Fire{"Click and release inside the capture area."}else{"Press the input, then release every key."}.into();
  }else{self.status="Release all modifiers and mouse buttons and keep Pegasus focused, then start again.".into();}
 }
 pub fn reject(&mut self,message:&str){
  if self.take.is_some(){self.take=None;self.ready=None;self.status=message.into();self.error=true;}
 }
 pub fn focus_lost(&mut self){self.reject("Capture interrupted. Start again with Pegasus focused.")}
 pub fn input(&mut self,input:Input,down:bool,repeat:bool){
  let Some(take)=self.take.as_mut() else{return;};
  let result=take.event(input,down,repeat);
  self.label=take.label();
  match result{
   Ok(None)=>{},
   Ok(Some(value))=>{self.take=None;self.ready=Some(value);self.status="Selection ready. Review it before using it.".into();self.error=false;},
   Err(e)=>self.reject(e),
  }
 }
 pub fn key_message(&mut self,message:u32,key:usize,flags:isize){
  if !self.listening(){return;}
  if self.kind==Kind::Fire{self.reject("Use a mouse button for Fire Key.");return;}
  let flags=flags as u32;
  match virtual_key(key as u32,flags){
   Ok(key)=>{let down=matches!(message,0x100|0x104);self.input(Input::Key(key),down,down&&flags&(1<<30)!=0);},
   Err(e)=>self.reject(e),
  }
 }
 pub fn mouse(&mut self,button:usize,down:bool){
  if !self.listening(){return;}
  if self.kind!=Kind::Fire{self.reject("Use the keyboard for this action.");}
  else if button>=3{self.reject("Only Left, Right and Middle clicks are supported.");}
  else{self.input(Input::Mouse(button),down,false);}
 }
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn capture_live_label_and_explicit_review(){
  let mut s=Session::new(Kind::Combo);s.start(true);
  s.key_message(0x100,0x11,0);s.key_message(0x100,0x41,0);
  assert_eq!(s.view().label,"CTRL + A");assert!(!s.view().ready);
  s.key_message(0x101,0x41,0);assert!(!s.view().ready);
  s.key_message(0x101,0x11,0);assert!(s.view().ready);assert!(!s.listening());
  assert!(s.selected().is_some());s.start(true);assert!(s.selected().is_none());
 }
 #[test]fn interruptions_and_invalid_input_never_commit(){
  let mut s=Session::new(Kind::Single);s.start(false);assert!(s.view().error);
  s.start(true);s.key_message(0x100,0x41,0);s.focus_lost();s.key_message(0x101,0x41,0);
  assert!(s.selected().is_none());assert!(s.view().error);
  s.start(true);s.key_message(0x100,0x41,1<<30);assert!(s.view().error);
  s.start(true);s.mouse(0,true);assert!(s.selected().is_none());
 }
 #[test]fn fire_mouse_release_and_restart(){
  let mut s=Session::new(Kind::Fire);s.start(true);s.mouse(2,true);
  assert_eq!(s.view().label,"Middle");assert!(s.selected().is_none());s.mouse(2,false);
  assert_eq!(s.selected(),Some(Captured::Mouse(2)));
  s.start(true);s.mouse(3,true);assert!(s.view().error);assert!(s.selected().is_none());
  s.start(true);s.key_message(0x100,0x41,0);assert!(s.view().error);
 }
 #[test]fn unsupported_chords_and_sided_modifiers(){
  let mut s=Session::new(Kind::Combo);s.start(true);
  for k in [0x11,0x41,0x42]{s.key_message(0x100,k,0);}
  for k in [0x42,0x41,0x11]{s.key_message(0x101,k,0);}
  assert!(s.view().error);assert!(s.selected().is_none());
  s.start(true);s.key_message(0x100,0x11,0);s.key_message(0x100,0x11,1<<24);s.key_message(0x100,0x41,0);
  s.key_message(0x101,0x41,0);s.key_message(0x101,0x11,0);assert!(s.selected().is_none());
  s.key_message(0x101,0x11,1<<24);assert!(s.selected().is_some());
 }
}
