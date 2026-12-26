//! Focused, local-only assignment capture. No transport or input APIs here.
//! A chord is one simultaneous press/release group, not a macro.
use crate::{editor::{self,Parameter},recording};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind { Single, Combo, Fire }
impl Kind {
 pub fn from_action(name:&str)->Option<Self>{match name{"Single Key"|"Keyboard Repeat"=>Some(Self::Single),"Combo Key"=>Some(Self::Combo),"Fire Key"=>Some(Self::Fire),_=>None}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Captured { Key(Parameter), Mouse(usize) }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Input { Key(u32), Mouse(usize) }
fn modifier(v:u32)->Option<usize>{
 match v{0x11|0xa2|0xa3=>Some(0),0x10|0xa0|0xa1=>Some(1),0x12|0xa4|0xa5=>Some(2),0x5b|0x5c=>Some(3),_=>None}
}
/// Resolve generic Win32 modifier identities so two physical sides do not
/// finish a chord prematurely. Numpad Enter and numpad navigation are excluded
/// rather than silently substituted by ordinary keys.
pub fn virtual_key(v:u32,flags:u32)->Result<u32,&'static str>{
 let extended=flags&(1<<24)!=0;
 Ok(match v{
  0x10=>if (flags>>16)&0xff==0x36{0xa1}else{0xa0},
  0x11=>if extended{0xa3}else{0xa2},
  0x12=>if extended{0xa5}else{0xa4},
  0x0d if extended=>return Err("Numpad Enter is not supported."),
  0x21..=0x28|0x2e if !extended=>return Err("Numpad navigation is not supported."),
  _=>v
 })
}
pub struct Capture {
 kind:Kind, held:Vec<Input>, seen:Vec<Input>, released:bool, done:bool,
}
impl Capture {
 pub fn new(kind:Kind)->Self{Self{kind,held:vec![],seen:vec![],released:false,done:false}}
 pub fn label(&self)->String{
  let mut mask=0u8;let mut keys=vec![];
  for input in &self.seen{match *input{
   Input::Key(v)=>if let Some(i)=modifier(v){mask|=1<<i;}else if let Some(k)=recording::key_name(v){keys.push(k);},
   Input::Mouse(i)=>if let Some(k)=editor::MOUSE.get(i){keys.push(k);},
  }}
  editor::MODIFIERS.iter().enumerate().filter(|(i,_)|mask&(1<<i)!=0).map(|(_,m)|*m).chain(keys).collect::<Vec<_>>().join(" + ")
 }
 pub fn event(&mut self,input:Input,down:bool,repeat:bool)->Result<Option<Captured>,&'static str>{
  if self.done{return Err("Take already ended. Start a new capture.");}
  let result=self.accept(input,down,repeat);
  if result.is_err()||matches!(result,Ok(Some(_))){self.done=true;}
  result
 }
 fn accept(&mut self,input:Input,down:bool,repeat:bool)->Result<Option<Captured>,&'static str>{
  match (self.kind,input){
   (Kind::Fire,Input::Mouse(i)) if i<editor::MOUSE.len()=>{},
   (Kind::Single|Kind::Combo,Input::Key(v)) if modifier(v).is_some()||recording::key_name(v).is_some()=>{},
   _=>return Err("Unsupported input for this action. Start again."),
  }
  if down{
   if self.held.contains(&input){return if repeat{Ok(None)}else{Err("Duplicate press. Start again.")};}
   if repeat{return Err("A key was already held. Release all keys, then start again.");}
   if self.released{return Err("Press the whole chord before releasing any key.");}
   self.held.push(input);self.seen.push(input);return Ok(None);
  }
  let Some(i)=self.held.iter().position(|k|*k==input) else{return Err("Unmatched release. Release all inputs and start again.");};
  self.held.remove(i);self.released=true;
  if !self.held.is_empty(){return Ok(None);}
  let mut mask=0u8;
  let mut keys=vec![];
  let mut mice=vec![];
  for input in &self.seen{match *input{
   Input::Key(v)=>if let Some(i)=modifier(v){mask|=1<<i;}else{
    let name=recording::key_name(v).ok_or("Unsupported key")?;
    keys.push(editor::KEYS.iter().position(|k|*k==name).ok_or("Unsupported key")?);
   },
   Input::Mouse(i)=>mice.push(i),
  }}
  match self.kind{
   Kind::Single if mask==0&&keys.len()==1=>Ok(Some(Captured::Key(Parameter::Single{key:keys[0]}))),
   Kind::Combo if mask!=0&&keys.len()==1=>Ok(Some(Captured::Key(Parameter::Combo{key:keys[0],mask}))),
   Kind::Fire if mice.len()==1=>Ok(Some(Captured::Mouse(mice[0]))),
   Kind::Single=>Err("Single Key requires exactly one ordinary key without modifiers."),
   Kind::Combo if keys.len()>1=>Err("Multiple ordinary keys are not supported by the verified Combo Key protocol. Nothing selected."),
   Kind::Combo=>Err("Combo Key requires at least one modifier and exactly one ordinary key."),
   Kind::Fire=>Err("Fire Key requires one supported mouse button."),
  }
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 use crate::buttons;
 fn take(kind:Kind,inputs:&[Input])->(String,Result<Option<Captured>,&'static str>){
  let mut c=Capture::new(kind);for &k in inputs{assert_eq!(c.event(k,true,false),Ok(None));}
  let mut r=Ok(None);for &k in inputs.iter().rev(){r=c.event(k,false,false);}
  (c.label(),r)
 }
 #[test]fn combo_preserves_existing_wire_encoding(){
  for mask in 1..16u8{
   let mut input=vec![];for (i,v) in [0xa2,0xa1,0xa4,0x5b].into_iter().enumerate(){if mask&(1<<i)!=0{input.push(Input::Key(v));}}
   input.push(Input::Key(0x41));
   let (_,r)=take(Kind::Combo,&input);
   let Some(Captured::Key(p))=r.unwrap() else{panic!()};
   let a=editor::encode(buttons::by_name("Combo Key").unwrap(),p).unwrap();
   assert_eq!(buttons::encode(&a).unwrap(),[0x8f,mask,4,0]);
  }
 }
 #[test]fn multikey_is_displayed_but_never_committed(){
  let (label,r)=take(Kind::Combo,&[Input::Key(0xa2),Input::Key(0x41),Input::Key(0x44)]);
  assert_eq!(label,"CTRL + A + D");assert!(r.is_err());
 }
 #[test]fn single_and_fire(){
  assert_eq!(take(Kind::Single,&[Input::Key(0x58)]).1,Ok(Some(Captured::Key(Parameter::Single{key:23}))));
  for i in 0..3{assert_eq!(take(Kind::Fire,&[Input::Mouse(i)]).1,Ok(Some(Captured::Mouse(i))));}
  assert!(take(Kind::Single,&[Input::Key(0xa2),Input::Key(0x41)]).1.is_err());
  assert!(take(Kind::Combo,&[Input::Key(0x41)]).1.is_err());
  assert!(take(Kind::Combo,&[Input::Key(0xa2)]).1.is_err());
  assert!(take(Kind::Fire,&[Input::Mouse(0),Input::Mouse(1)]).1.is_err());
 }
 #[test]fn repeat_and_incomplete_rejected_or_ignored(){
  let mut c=Capture::new(Kind::Single);let k=Input::Key(0x41);
  assert_eq!(c.event(k,true,false),Ok(None));assert_eq!(c.event(k,true,true),Ok(None));
  assert_eq!(c.event(k,false,false),Ok(Some(Captured::Key(Parameter::Single{key:0}))));
  assert!(c.event(k,true,false).is_err());
  assert!(Capture::new(Kind::Single).event(k,true,true).is_err());
  assert!(Capture::new(Kind::Single).event(k,false,false).is_err());
  assert!(Capture::new(Kind::Fire).event(k,true,false).is_err());
  assert!(Capture::new(Kind::Single).event(Input::Key(0x60),true,false).is_err());
 }
 #[test]fn physical_sides_and_rollover(){
  assert_eq!(virtual_key(0x11,1<<24),Ok(0xa3));
  assert_eq!(virtual_key(0x10,0x36<<16),Ok(0xa1));
  assert!(virtual_key(0x0d,1<<24).is_err());assert!(virtual_key(0x25,0).is_err());
  assert_eq!(virtual_key(0x25,1<<24),Ok(0x25));
  let (label,r)=take(Kind::Combo,&[Input::Key(0xa2),Input::Key(0xa3),Input::Key(0x41)]);
  assert_eq!(label,"CTRL + A");assert!(r.is_ok());
  let mut c=Capture::new(Kind::Combo);
  c.event(Input::Key(0xa2),true,false).unwrap();c.event(Input::Key(0x41),true,false).unwrap();
  c.event(Input::Key(0x41),false,false).unwrap();assert!(c.event(Input::Key(0x44),true,false).is_err());
 }
}
