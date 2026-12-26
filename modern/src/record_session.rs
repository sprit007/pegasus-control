//! Presentation state for the verified macro recording engine. No device I/O.
use pegasus_control::recording::{self,Commit,Input,MotionSampler,Recorder,Timing};
pub struct View{pub listening:bool,pub ready:bool,pub error:bool,pub text:String,pub status:String}
struct Take{recorder:Recorder,motion:MotionSampler,movement:bool}
pub struct Session{take:Option<Take>,ready:Option<String>,text:String,status:String,error:bool}
impl Session{
 pub fn new()->Self{Self{take:None,ready:None,text:String::new(),status:"Choose timing, then select Start recording.".into(),error:false}}
 pub fn listening(&self)->bool{self.take.is_some()}
 pub fn view(&self)->View{View{listening:self.listening(),ready:self.ready.is_some(),error:self.error,text:self.text.clone(),status:self.status.clone()}}
 pub fn start(&mut self,allowed:bool,mode:i32,fixed:&str,movement:bool){
  self.take=None;self.ready=None;self.text.clear();self.error=false;
  if !allowed{self.fail("Release modifiers and mouse buttons, then start with Pegasus focused.");return;}
  let timing=match mode{0=>Timing::Elapsed,1=>match fixed.parse::<u16>(){Ok(n)=>Timing::Fixed(n),Err(_)=>{self.fail("Enter a fixed delay of 10–3000 ms, in steps of 10.");return;}},2=>Timing::None,_=>{self.fail("Invalid timing option.");return;}};
  match Recorder::new(timing){Ok(recorder)=>{self.take=Some(Take{recorder,motion:MotionSampler::default(),movement});self.update();},Err(e)=>self.fail(&e)}
 }
 fn fail(&mut self,e:&str){self.take=None;self.ready=None;self.error=true;self.status=e.into();}
 pub fn interrupt(&mut self){if self.listening(){self.fail("Recording interrupted. Partial take discarded; start again.");}}
 fn update(&mut self){if let Some(t)=&self.take{self.text=t.recorder.text();self.status=format!("Recording • {} / 66 events. Release all inputs before Stop.",t.recorder.count());}}
 fn process(&mut self,f:impl FnOnce(&mut Take)->Result<bool,String>){
  if let Some(t)=self.take.as_mut(){match f(t){Ok(true)=>self.update(),Ok(false)=>{},Err(e)=>self.fail(&e)}}
 }
 pub fn position(&mut self,pos:Option<(i16,i16)>,time:u32){
  self.process(|t|if !t.movement{Ok(false)}else if let Some((x,y))=pos{t.motion.position(&mut t.recorder,x,y,time)}else{t.motion.leave(&mut t.recorder)});
 }
 pub fn input(&mut self,input:Input,down:bool,time:u32,pos:Option<(i16,i16)>){
  self.process(|t|{
   let mut changed=false;
   if t.movement{
    if let Some((x,y))=pos{changed|=t.motion.position(&mut t.recorder,x,y,time)?;}
    changed|=t.motion.flush(&mut t.recorder)?;
   }
   Ok(t.recorder.event(input,down,time)?||changed)
  });
 }
 pub fn key_message(&mut self,m:u32,a:usize,b:isize,time:u32){
  if !self.listening(){return;}
  let down=matches!(m,0x100|0x104);
  if down&&(b as u32)&(1<<30)!=0{return;}
  match recording::macro_key_name(a as u32,b as u32){
   Ok(Some(key))=>self.input(Input::Key(key),down,time,None),
   Ok(None) if !down=>{},
   Ok(None)=>self.fail("Unsupported key. Start again using supported keys only."),
   Err(e)=>self.fail(e),
  }
 }
 pub fn mouse_message(&mut self,m:u32,a:usize,time:u32,pos:(i16,i16)){
  if !self.listening(){return;}
  let input=match m{
   0x201|0x202|0x203=>("LEFT",m!=0x202),
   0x204|0x205|0x206=>("RIGHT",m!=0x205),
   0x207|0x208|0x209=>("MIDDLE",m!=0x208),
   0x20b|0x20c|0x20d=>match (a>>16)&0xffff{1=>("BACK",m!=0x20c),2=>("FORWARD",m!=0x20c),_=>{self.fail("Unsupported mouse button.");return;}},
   0x20a|0x20e=>{self.fail("Wheel events are not supported by the verified macro format.");return;},
   _=>return,
  };
  self.input(Input::Mouse(input.0),input.1,time,Some(pos));
 }
 pub fn stop(&mut self){
  if let Some(mut t)=self.take.take(){
   let result=(||{if t.movement{t.motion.flush(&mut t.recorder)?;}t.recorder.finish()})();
   self.text=t.recorder.text();
   match result{Ok(text)=>{self.ready=Some(text);self.error=false;self.status=format!("{} events ready. Append or replace the selected macro.",t.recorder.count());},Err(e)=>self.fail(&e)}
  }
 }
 pub fn combined(&mut self,old:&str,mode:Commit)->Option<String>{
  let text=self.ready.as_ref()?;
  match recording::combine(old,text,mode){Ok(v)=>Some(v),Err(e)=>{self.status=e;self.error=true;None}}
 }
}
#[cfg(test)]mod tests{
 use super::*;
 fn key(s:&mut Session,down:bool,t:u32){s.key_message(if down{0x100}else{0x101},0x41,0,t);}
 #[test]fn measured_and_fixed_timing(){
  let mut s=Session::new();s.start(true,0,"",false);key(&mut s,true,100);key(&mut s,false,225);s.stop();
  assert_eq!(s.combined("",Commit::Replace).unwrap(),"PRESS A\nDELAY 130\nRELEASE A");
  s.start(true,1,"200",false);key(&mut s,true,1);key(&mut s,false,2);s.stop();
  assert_eq!(s.combined("PRESS B\nRELEASE B",Commit::Append).unwrap(),"PRESS B\nRELEASE B\nPRESS A\nDELAY 200\nRELEASE A");
 }
 #[test]fn no_delay_and_sided_inputs(){
  let mut s=Session::new();s.start(true,2,"",false);
  s.key_message(0x100,0x11,1<<24,0);key(&mut s,true,1);key(&mut s,false,2);s.key_message(0x101,0x11,1<<24,3);
  s.mouse_message(0x20b,2<<16,4,(10,10));s.mouse_message(0x20c,2<<16,5,(10,10));s.stop();
  assert_eq!(s.combined("",Commit::Replace).unwrap(),"PRESS RCTRL\nPRESS A\nRELEASE A\nRELEASE RCTRL\nMOUSEPRESS FORWARD\nMOUSERELEASE FORWARD");
 }
 #[test]fn rejects_held_invalid_and_focus_loss(){
  let mut s=Session::new();s.start(true,1,"51",false);assert!(s.view().error);
  s.start(true,2,"",false);key(&mut s,true,1);s.stop();assert!(s.combined("",Commit::Replace).is_none());
  s.start(true,2,"",false);key(&mut s,true,1);key(&mut s,false,2);s.interrupt();assert!(s.combined("",Commit::Replace).is_none());
  s.start(true,2,"",false);s.mouse_message(0x20a,0,3,(0,0));assert!(s.view().error);assert!(!s.listening());
 }
 #[test]fn movement_leave_reanchors_and_flushes(){
  let mut s=Session::new();s.start(true,2,"",true);s.position(Some((10,10)),1);s.position(Some((20,10)),10);s.position(None,11);
  s.position(Some((100,100)),20);s.position(Some((100,120)),30);s.stop();
  assert_eq!(s.combined("",Commit::Replace).unwrap(),"MOVE 10 0\nMOVE 0 20");
 }
 #[test]fn failed_append_keeps_take_for_replace(){
  let mut s=Session::new();s.start(true,2,"",false);key(&mut s,true,0);key(&mut s,false,1);s.stop();
  assert!(s.combined("PRESS B",Commit::Append).is_none());assert!(s.view().ready);
  assert_eq!(s.combined("PRESS B",Commit::Replace).unwrap(),"PRESS A\nRELEASE A");
 }
}

// These logical regions match the centered 680 x 626 Slint card.
pub fn regions(w:i32,h:i32,scale:f32,x:i16,y:i16)->(bool,bool){
 let x=f32::from(x)/scale-(w as f32/scale-680.)/2.;
 let y=f32::from(y)/scale-(h as f32/scale-626.)/2.;
 let in_pad=(24.0..656.0).contains(&x)&&(237.0..320.0).contains(&y);
 let stop_or_cancel=((540.0..656.0).contains(&x)&&(185.0..221.0).contains(&y))||((24.0..112.0).contains(&x)&&(566.0..602.0).contains(&y));
 (in_pad,stop_or_cancel)
}
#[cfg(test)]mod geometry_tests{
 use super::*;
 #[test]fn pad_geometry_at_multiple_scales(){
  for scale in [1.,1.25,1.5,2.]{
   let w=(1120.*scale) as i32;let h=(850.*scale) as i32;
   let at=|x:f32,y:f32|regions(w,h,scale,((220.+x)*scale) as i16,((112.+y)*scale) as i16);
   // Pad interior/boundaries, the stop/cancel buttons, and all gaps.
   assert_eq!(at(28.,241.),(true,false));
   assert_eq!(at(652.,316.),(true,false));
   assert_eq!(at(20.,241.),(false,false));
   assert_eq!(at(660.,316.),(false,false));
   assert_eq!(at(40.,233.),(false,false));
   assert_eq!(at(40.,324.),(false,false));
   assert_eq!(at(596.,204.),(false,true));
   assert_eq!(at(40.,584.),(false,true));
   assert_eq!(at(458.,204.),(false,false)); // Start is not Stop.
   assert_eq!(at(596.,229.),(false,false));
   assert_eq!(at(40.,560.),(false,false));
   assert_eq!(at(570.,584.),(false,false)); // Append is not Cancel.
   assert_eq!(at(300.,102.),(false,false)); // timing selector
  }
 }
 #[test]fn old_regions_no_longer_capture(){
  // 1000 x 730 client: centered card origin is (160,52).
  assert_eq!(regions(1000,730,1.,184,259),(false,false));
  assert_eq!(regions(1000,730,1.,700,220),(false,false));
  assert_eq!(regions(1000,730,1.,184,568),(false,false));
 }
}
