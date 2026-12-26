//! Focused recorder model. No platform input hooks, file or HID access.
use crate::{editor,macros};
use std::collections::HashSet;

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub enum Input{Key(&'static str),Mouse(&'static str)}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Timing{Elapsed,Fixed(u16),None}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Commit{Append,Replace}
pub const LIMIT:usize=66;

/// Supported Windows virtual keys, deliberately restricted to existing macro grammar.
/// Direct assignment keys only. Macro modifier keys are handled separately.
pub fn key_name(v:u32)->Option<&'static str>{
 match v{
  0x41..=0x5a=>editor::KEYS.get((v-0x41) as usize).copied(),
  0x30..=0x39=>editor::KEYS.get((v-0x30+26) as usize).copied(),
  0x70..=0x7b=>editor::KEYS.get((v-0x70+36) as usize).copied(),
  0x0d=>Some("ENTER"),0x1b=>Some("ESC"),0x08=>Some("BACKSPACE"),
  0x09=>Some("TAB"),0x20=>Some("SPACE"),0x2e=>Some("DELETE"),
  0x24=>Some("HOME"),0x23=>Some("END"),0x21=>Some("PAGEUP"),0x22=>Some("PAGEDOWN"),
  0x26=>Some("UP"),0x28=>Some("DOWN"),0x25=>Some("LEFT"),0x27=>Some("RIGHT"),_=>None
 }
}

/// Resolve actual left/right identities from a focused keyboard message.
pub fn macro_key_name(v:u32,flags:u32)->Result<Option<&'static str>,&'static str>{
 let key=crate::chords::virtual_key(v,flags)?;
 Ok(match key{
  0xa2=>Some("LCTRL"),0xa0=>Some("LSHIFT"),0xa4=>Some("LALT"),0x5b=>Some("LWIN"),
  0xa3=>Some("RCTRL"),0xa1=>Some("RSHIFT"),0xa5=>Some("RALT"),0x5c=>Some("RWIN"),
  _=>key_name(key)
 })
}

pub struct Recorder{
 timing:Timing,lines:Vec<String>,held:HashSet<Input>,last:Option<u32>,error:Option<String>
}
impl Recorder{
 pub fn new(timing:Timing)->Result<Self,String>{
  if let Timing::Fixed(n)=timing{if !(10..=3000).contains(&n)||n%10!=0{return Err("Fixed delay must be 10–3000 ms, in steps of 10.".into());}}
  Ok(Self{timing,lines:Vec::new(),held:HashSet::new(),last:None,error:None})
 }
 pub fn count(&self)->usize{self.lines.len()}
 pub fn text(&self)->String{self.lines.join("\n")}
 pub fn invalidate(&mut self,reason:&str){if self.error.is_none(){self.error=Some(reason.into());}}
 pub fn event(&mut self,input:Input,down:bool,time:u32)->Result<bool,String>{
  if let Some(e)=&self.error{return Err(e.clone());}
  let held=self.held.contains(&input);
  // Ignore ordinary pre-Start releases, but an unmatched modifier release
  // indicates incomplete/synthetic input and must not become a valid take.
  if !down&&!held&&matches!(input,Input::Key(k) if macros::keycode(k).is_ok_and(macros::is_modifier)){
   let e="Unmatched modifier release. Release all keys and start again.";self.invalidate(e);return Err(e.into());
  }
  // Ignore auto-repeat and ordinary releases whose press predates Start.
  if (down&&held&&matches!(input,Input::Key(_)))||(!down&&!held){return Ok(false);}
  if down&&held{let e="Duplicate mouse press. Start a new recording.";self.invalidate(e);return Err(e.into());}
  let event=match (input,down){
   (Input::Key(k),true)=>format!("PRESS {k}"),(Input::Key(k),false)=>format!("RELEASE {k}"),
   (Input::Mouse(k),true)=>format!("MOUSEPRESS {k}"),(Input::Mouse(k),false)=>format!("MOUSERELEASE {k}")
  };
  if macros::parse(&event).is_err(){let e="Unsupported input. Start a new recording.";self.invalidate(e);return Err(e.into());}
  self.append_batch(vec![event],time)?;
  if down{self.held.insert(input);}else{self.held.remove(&input);}
  Ok(true)
 }
 fn delay_at(&self,last:Option<u32>,time:u32)->u64{
  last.map_or(0,|last|match self.timing{
   Timing::Fixed(n)=>u64::from(n),
   Timing::None=>0,
   Timing::Elapsed=>((u64::from(time.wrapping_sub(last))+5)/10)*10
  })
 }
 fn capacity_error(&mut self)->String{
  let e="66-event limit reached (including delays). Recording cannot be used; start a shorter take.";
  self.invalidate(e);e.into()
 }
 fn append_batch(&mut self,events:Vec<String>,time:u32)->Result<bool,String>{
  if let Some(e)=&self.error{return Err(e.clone());}
  if events.is_empty(){return Ok(false);}
  let first=self.delay_at(self.last,time);
  let later=self.delay_at(Some(time),time);
  let needed=(first+2999)/3000+1+(events.len() as u64-1)*((later+2999)/3000+1);
  if needed>LIMIT.saturating_sub(self.lines.len()) as u64{return Err(self.capacity_error());}
  for (i,event) in events.into_iter().enumerate(){
   let mut remaining=if i==0{first}else{later};
   while remaining>0{let d=remaining.min(3000);self.lines.push(format!("DELAY {d}"));remaining-=d;}
   self.lines.push(event);
  }
  self.last=Some(time);Ok(true)
 }
 /// Approximate cursor displacement, split into the verified single-axis
 /// MOVE grammar. Atomic per sample: reject a take rather than truncate it.
 pub fn movement(&mut self,dx:i32,dy:i32,time:u32)->Result<bool,String>{
  if let Some(e)=&self.error{return Err(e.clone());}
  let needed=(u64::from(dx.unsigned_abs())+126)/127+(u64::from(dy.unsigned_abs())+126)/127;
  if needed>LIMIT.saturating_sub(self.count()) as u64{return Err(self.capacity_error());}
  let mut events=Vec::with_capacity(needed as usize);
  for (axis,mut rest) in [dx,dy].into_iter().enumerate(){
   while rest!=0{
    let step=rest.clamp(-127,127);rest-=step;
    events.push(if axis==0{format!("MOVE {step} 0")}else{format!("MOVE 0 {step}")});
   }
  }
  self.append_batch(events,time)
 }
 pub fn finish(&self)->Result<String,String>{
  if let Some(e)=&self.error{return Err(e.clone());}
  if self.lines.is_empty(){return Err("No events recorded.".into());}
  if !self.held.is_empty(){return Err("Recording stopped with a key or button held. Start again and release every input before stopping.".into());}
  let text=self.text();validate_text(&text)?;Ok(text)
 }
}
/// Focused pad cursor positions are pixels, NOT raw HID counts. Sample net
/// displacement at ~50 ms or 127 pixels; flush before other input and on leave.
#[derive(Default)]
pub struct MotionSampler{
 anchor:Option<(i16,i16,u32)>,latest:Option<(i16,i16,u32)>
}
impl MotionSampler{
 pub fn position(&mut self,r:&mut Recorder,x:i16,y:i16,time:u32)->Result<bool,String>{
  let Some((ax,ay,at))=self.anchor else{
   self.anchor=Some((x,y,time));self.latest=self.anchor;return Ok(false);
  };
  if self.latest.is_some_and(|(lx,ly,_)|lx==x&&ly==y){return Ok(false);}
  self.latest=Some((x,y,time));
  if time.wrapping_sub(at)>=50||(i32::from(x)-i32::from(ax)).abs()>=127||(i32::from(y)-i32::from(ay)).abs()>=127{
   self.flush(r)
  }else{Ok(false)}
 }
 pub fn flush(&mut self,r:&mut Recorder)->Result<bool,String>{
  let (Some((ax,ay,_)),Some((x,y,time)))=(self.anchor,self.latest) else{return Ok(false);};
  let changed=r.movement(i32::from(x)-i32::from(ax),i32::from(y)-i32::from(ay),time)?;
  self.anchor=self.latest;Ok(changed)
 }
 pub fn leave(&mut self,r:&mut Recorder)->Result<bool,String>{
  let result=self.flush(r);self.anchor=None;self.latest=None;result
 }
}
fn validate_text(text:&str)->Result<(),String>{
 if !editor::fits(text){return Err("Macro text exceeds editor capacity.".into());}
 macros::encode(&macros::parse(text)?)?;Ok(())
}
/// Preserve old events/delays. A new take has no leading/trailing delay.
pub fn combine(old:&str,take:&str,mode:Commit)->Result<String,String>{
 validate_text(take)?;
 let old=editor::normalize_lines(old);
 let result=if mode==Commit::Append&&!old.trim().is_empty(){
  format!("{}{}{}",old,if old.ends_with('\n'){""}else{"\n"},take)
 }else{take.to_string()};
 validate_text(&result)?;Ok(result)
}

#[cfg(test)]
mod tests{
 use super::*;
 fn a()->Input{Input::Key("A")}
 fn b()->Input{Input::Key("B")}
 #[test]fn elapsed_rounding_and_long_gap(){
  let mut r=Recorder::new(Timing::Elapsed).unwrap();
  r.event(a(),true,12).unwrap();r.event(a(),false,107).unwrap();
  r.event(b(),true,3120).unwrap();r.event(b(),false,3123).unwrap();
  assert_eq!(r.finish().unwrap(),"PRESS A\nDELAY 100\nRELEASE A\nDELAY 3000\nDELAY 10\nPRESS B\nRELEASE B");
 }
 #[test]fn fixed_and_ignored_auto_repeat(){
  let mut r=Recorder::new(Timing::Fixed(100)).unwrap();
  assert!(!r.event(a(),false,0).unwrap());r.event(a(),true,100).unwrap();
  assert!(!r.event(a(),true,500).unwrap());r.event(a(),false,1000).unwrap();
  assert_eq!(r.finish().unwrap(),"PRESS A\nDELAY 100\nRELEASE A");
  assert!(Recorder::new(Timing::Fixed(15)).is_err());
 }
 #[test]fn wrap_and_mixed_inputs(){
  let mut r=Recorder::new(Timing::Elapsed).unwrap();let m=Input::Mouse("LEFT");
  r.event(a(),true,u32::MAX-4).unwrap();r.event(m,true,5).unwrap();r.event(m,false,15).unwrap();r.event(a(),false,25).unwrap();
  assert_eq!(r.finish().unwrap(),"PRESS A\nDELAY 10\nMOUSEPRESS LEFT\nDELAY 10\nMOUSERELEASE LEFT\nDELAY 10\nRELEASE A");
 }
 #[test]fn reject_incomplete_and_invalid(){
  let mut r=Recorder::new(Timing::Elapsed).unwrap();assert!(r.finish().is_err());
  r.event(a(),true,0).unwrap();assert!(r.finish().is_err());
  r.invalidate("lost focus");r.event(a(),false,10).unwrap_err();assert!(r.finish().is_err());
  let mut r=Recorder::new(Timing::Elapsed).unwrap();assert!(r.event(Input::Key("CTRL"),true,1).is_err());assert!(r.finish().is_err());
 }
 #[test]fn event_capacity_includes_delays(){
  let mut r=Recorder::new(Timing::Elapsed).unwrap();for _ in 0..33{r.event(a(),true,1).unwrap();r.event(a(),false,1).unwrap();}
  assert_eq!(r.count(),66);assert!(r.finish().is_ok());
  assert!(r.event(a(),true,1).is_err());assert!(r.finish().is_err());
  let mut r=Recorder::new(Timing::Elapsed).unwrap();r.event(a(),true,0).unwrap();assert!(r.event(a(),false,1_000_000).is_err());
  assert_eq!(r.count(),1);
 }
 #[test]fn combine_preserves_existing_events(){
  let old="PRESS B\r\nDELAY 50\r\nRELEASE B";let take="PRESS A\nDELAY 100\nRELEASE A";
  assert_eq!(combine(old,take,Commit::Append).unwrap(),"PRESS B\nDELAY 50\nRELEASE B\nPRESS A\nDELAY 100\nRELEASE A");
  assert_eq!(combine(old,take,Commit::Replace).unwrap(),take);assert!(combine("PRESS B",take,Commit::Append).is_err());
  assert!(combine(&vec!["DELAY 10";65].join("\n"),take,Commit::Append).is_err());
 }
 #[test]fn keys_all_supported_and_no_guesses(){
  let mut keys=Vec::new();for vk in 0..=255{if let Some(k)=key_name(vk){assert!(crate::buttons::keycode(k).is_ok());keys.push(k);}}
  assert_eq!(keys.len(),editor::KEYS.len());for vk in [0x10,0x11,0x12,0x5b,0x60,0xba]{assert!(key_name(vk).is_none());}
 }
}

#[cfg(test)]mod modifier_tests{
 use super::*;
 #[test]fn physical_modifier_translation(){
  for (v,flags,k) in [(0x11,0,"LCTRL"),(0x11,1<<24,"RCTRL"),(0x10,0x2a<<16,"LSHIFT"),(0x10,0x36<<16,"RSHIFT"),(0x12,0,"LALT"),(0x12,1<<24,"RALT"),(0x5b,0,"LWIN"),(0x5c,0,"RWIN")]{
   assert_eq!(macro_key_name(v,flags),Ok(Some(k)));
  }
  assert_eq!(macro_key_name(0x86,0),Ok(None)); // F23 / Copilot component
  assert!(macro_key_name(0xd,1<<24).is_err());
  assert!(macro_key_name(0x25,0).is_err());
  assert_eq!(macro_key_name(0x25,1<<24),Ok(Some("LEFT")));
 }
 #[test]fn simultaneous_recording_and_no_delay(){
  let mut r=Recorder::new(Timing::None).unwrap();
  for (key,down) in [("LCTRL",true),("A",true),("D",true),("D",false),("A",false),("LCTRL",false)]{
   r.event(Input::Key(key),down,1).unwrap();
  }
  assert_eq!(r.finish().unwrap(),"PRESS LCTRL\nPRESS A\nPRESS D\nRELEASE D\nRELEASE A\nRELEASE LCTRL");
  let mut r=Recorder::new(Timing::Fixed(100)).unwrap();
  r.event(Input::Key("RCTRL"),true,1).unwrap();r.event(Input::Key("A"),true,2).unwrap();
  r.event(Input::Key("A"),false,3).unwrap();r.event(Input::Key("RCTRL"),false,4).unwrap();
  assert_eq!(r.finish().unwrap(),"PRESS RCTRL\nDELAY 100\nPRESS A\nDELAY 100\nRELEASE A\nDELAY 100\nRELEASE RCTRL");
 }
 #[test]fn unmatched_modifier_release_poisoned(){
  let mut r=Recorder::new(Timing::None).unwrap();
  assert!(r.event(Input::Key("RCTRL"),false,1).is_err());assert!(r.finish().is_err());
  let mut r=Recorder::new(Timing::None).unwrap();
  r.event(Input::Key("LCTRL"),true,1).unwrap();assert!(r.finish().is_err());
  r.invalidate("Focus left");assert!(r.event(Input::Key("LCTRL"),false,2).is_err());
 }
}

#[cfg(test)]mod movement_tests{
 use super::*;
 #[test]fn axis_splitting_and_sign(){
  let mut r=Recorder::new(Timing::None).unwrap();
  assert!(!r.movement(0,0,0).unwrap());
  r.movement(300,-128,1).unwrap();
  assert_eq!(r.finish().unwrap(),"MOVE 127 0\nMOVE 127 0\nMOVE 46 0\nMOVE 0 -127\nMOVE 0 -1");
 }
 #[test]fn timing_and_input_order(){
  let mut r=Recorder::new(Timing::Elapsed).unwrap();let mut m=MotionSampler::default();
  r.event(Input::Key("A"),true,10).unwrap();
  assert!(!m.position(&mut r,5,5,20).unwrap());
  assert!(!m.position(&mut r,15,10,35).unwrap());
  m.flush(&mut r).unwrap();r.event(Input::Key("A"),false,45).unwrap();
  assert_eq!(r.finish().unwrap(),"PRESS A\nDELAY 30\nMOVE 10 0\nMOVE 0 5\nDELAY 10\nRELEASE A");
  let mut r=Recorder::new(Timing::Fixed(100)).unwrap();
  r.movement(128,-1,0).unwrap();
  assert_eq!(r.finish().unwrap(),"MOVE 127 0\nDELAY 100\nMOVE 1 0\nDELAY 100\nMOVE 0 -1");
 }
 #[test]fn coalesce_and_reanchor(){
  let mut r=Recorder::new(Timing::None).unwrap();let mut m=MotionSampler::default();
  m.position(&mut r,0,0,100).unwrap();m.position(&mut r,10,3,125).unwrap();
  assert!(m.position(&mut r,20,5,150).unwrap());
  m.position(&mut r,25,5,160).unwrap();m.leave(&mut r).unwrap();
  m.position(&mut r,200,100,170).unwrap();m.position(&mut r,190,100,180).unwrap();m.flush(&mut r).unwrap();
  assert_eq!(r.finish().unwrap(),"MOVE 20 0\nMOVE 0 5\nMOVE 5 0\nMOVE -10 0");
 }
 #[test]fn capacity_is_atomic_and_invalidates(){
  let mut r=Recorder::new(Timing::None).unwrap();r.movement(127*65,0,0).unwrap();
  assert!(r.movement(128,0,1).is_err());assert_eq!(r.count(),65);assert!(r.finish().is_err());
  let mut r=Recorder::new(Timing::None).unwrap();assert!(r.movement(i32::MIN,0,0).is_err());assert_eq!(r.count(),0);
  let mut r=Recorder::new(Timing::Fixed(100)).unwrap();r.movement(127*33,0,0).unwrap();assert_eq!(r.count(),65);
  assert!(r.movement(1,0,1).is_err());assert_eq!(r.count(),65);
 }
 #[test]fn cancelled_movement_never_commits(){
  let mut r=Recorder::new(Timing::None).unwrap();let mut m=MotionSampler::default();
  m.position(&mut r,0,0,u32::MAX-20).unwrap();assert!(m.position(&mut r,10,0,30).unwrap());
  r.invalidate("focus left");assert!(m.flush(&mut r).is_err());assert!(r.finish().is_err());
 }
}
