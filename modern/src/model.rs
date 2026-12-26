//! Pure presentation state; all packet plans and file validation use the established core.
use pegasus_control::{buttons, editor, profiles, protocol::{self,Mode}, settings::{self,Draft,Group,Effect}};
use std::path::{Path,PathBuf};
pub const RATES:[u16;4]=[125,250,500,1000];
pub const EFFECT_NAMES:[&str;10]=["Off","Static","Breathing","Seven-colour breathing","Neon","Wave","Responsive","Go without trace","Yo-Yo","Marbles"];
pub const DPI_NAMES:[&str;6]=["Yellow","Green","Cyan","Pink","Blue","Red"];
pub const DPI_RGB:[[u8;3];6]=[[239,200,86],[109,206,158],[80,202,219],[233,143,190],[110,153,244],[227,125,125]];

#[path="telemetry.rs"] mod telemetry;
pub use telemetry::{connection_display,battery_display,tray_tooltip};
#[path="tray_session.rs"] pub mod tray_session;
pub use tray_session::{Placement,Resume};

pub struct State{
 pub draft:Draft,pub dpi:[String;6],pub scroll:String,pub bank:profiles::Bank,pub store:Option<profiles::Store>,
 pub button:usize,pub macro_slot:usize,pub profile_slot:usize,pub event_line:String,pub event_text:String,
 pub notice:String,notice_until:Option<std::time::Instant>,macro_save_due:Option<std::time::Instant>,pub directory:PathBuf,pub trigger:f32,
}
impl State{
 pub fn open(directory:PathBuf)->Self{
  let path=directory.join("PegasusControl.modern.profiles.txt");
  let (store,bank,notice)=match profiles::Store::open(path,&directory.join("PegasusControl.modern.draft.txt")){
   Ok((s,b,_))=>(Some(s),b,String::new()),
   Err(e)=>(None,profiles::Bank::single(Draft::default()),format!("Profile storage unavailable: {e}")),
  };
  let draft=bank.active().draft.clone();let profile_slot=bank.active;
  Self{dpi:draft.dpi.map(|s|s.dpi.to_string()),scroll:draft.scroll.to_string(),draft,bank,store,button:0,macro_slot:0,profile_slot,event_line:"1".into(),event_text:"PRESS A".into(),notice,notice_until:None,macro_save_due:None,directory,trigger:0.}
 }
 /// Only release the graphical process if every editable value can be recovered.
 pub fn tray_resume(&self,connection:i32,page:i32,profile_name:&str,placement:Placement)->Option<Resume>{
  if self.dirty() || self.store.as_ref()?.verify_unchanged().is_err(){return None;}
  if !self.directory.join("PegasusControl.modern.profiles.txt").exists() && self.directory.join("PegasusControl.modern.draft.txt").exists(){return None;}
  let saved=&self.bank.active().draft;
  if self.scroll!=saved.scroll.to_string() || self.dpi!=saved.dpi.map(|s|s.dpi.to_string()){return None;}
  if profile_name!=self.bank.profiles.get(self.profile_slot)?.name{return None;}
  let line=self.event_line.parse::<usize>().ok()?;
  if line.to_string()!=self.event_line || line==0{return None;}
  let from_line=if self.event_text=="PRESS A"{false}else{
   if self.draft.macros.get(self.macro_slot)?.text.lines().nth(line-1)!=Some(self.event_text.as_str()){return None;} true
  };
  let r=Resume{connection,page,button:self.button,macro_slot:self.macro_slot,profile_slot:self.profile_slot,event_line:line,event_from_line:from_line,placement};
  Resume::decode(&r.encode())
 }
 pub fn restore_tray_session(&mut self,r:Resume){
  self.button=r.button;self.macro_slot=r.macro_slot;
  self.profile_slot=if r.profile_slot<self.bank.profiles.len(){r.profile_slot}else{self.bank.active};
  self.event_line=r.event_line.to_string();
  self.event_text="PRESS A".into();
  if r.event_from_line{let _=self.select_event(r.event_line-1);}
 }
 pub fn collect(&self)->Result<Draft,String>{
  let mut d=self.draft.clone();
  d.scroll=self.scroll.trim().parse().map_err(|_|"Scroll speed must be 1–20")?;
  for i in 0..6{d.dpi[i].dpi=self.dpi[i].trim().parse().map_err(|_|format!("Invalid DPI at stage {}",i+1))?;}
  d.validate()?;
  for (i,m) in d.macros.iter().enumerate(){validate_definition(m).map_err(|e|format!("Macro {} ({}): {}",i+1,m.name,e))?;}
  buttons::macro_records(&d.buttons,&d.macros)?;
  Ok(d)
 }
 pub fn dirty(&self)->bool{self.collect().map_or(true,|d|d!=self.bank.active().draft)}
 /// Local macro persistence is independent of the live draft's other settings.
 pub fn unsaved_macro_slots(&self)->Vec<usize>{
  self.draft.macros.iter().zip(&self.bank.active().draft.macros).enumerate()
   .filter_map(|(i,(a,b))|if a!=b{Some(i)}else{None}).collect()
 }
 pub fn macro_unsaved(&self,slot:usize)->bool{
  self.draft.macros[slot]!=self.bank.active().draft.macros[slot]
 }
 pub fn macro_save_status(&self)->String{
  let slots=self.unsaved_macro_slots();
  if slots.is_empty(){return String::new();}
  if self.macro_save_due.is_some(){return "Saving macro edits…".into();}
  if slots.len()==1{format!("Macro {}: unsaved edits",slots[0]+1)}else{format!("{} macros have unsaved edits",slots.len())}
 }
 pub fn queue_macro_save(&mut self,now:std::time::Instant){
  self.macro_save_due=Some(now+std::time::Duration::from_millis(700));
 }
 pub fn macro_save_ready(&self,now:std::time::Instant)->bool{
  self.macro_save_due.is_some_and(|due|now>=due)
 }
 /// Try every modified macro independently. Invalid definitions, or
 /// definitions incompatible with saved assignments, stay in the live
 /// editor; unrelated valid macros can still be saved. One atomic bank
 /// write, retaining the saved non-macro fields (not the live draft).
 pub fn flush_macro_save(&mut self)->Result<usize,String>{
  self.macro_save_due=None;
  let slots=self.unsaved_macro_slots();
  if slots.is_empty(){return Ok(0);}
  let mut next=self.bank.clone();
  let mut saved=0;
  let mut blocked=None;
  for slot in slots{
   let m=&self.draft.macros[slot];
   if validate_definition(m).is_err(){continue;}
   let mut d=next.active().draft.clone();
   d.macros[slot]=m.clone();
   match next.update(d){
    Ok(())=>saved+=1,
    Err(e)=>{if blocked.is_none(){blocked=Some(format!("Macro {} not saved: {e}",slot+1));}}
   }
  }
  if saved!=0{self.commit_bank(next)?;}
  if let Some(e)=blocked{return Err(e);}
  Ok(saved)
 }

 pub fn reset(&mut self,d:Draft){self.dpi=d.dpi.map(|s|s.dpi.to_string());self.scroll=d.scroll.to_string();self.draft=d;self.event_line="1".into();self.macro_save_due=None;}
 pub fn commit_bank(&mut self,next:profiles::Bank)->Result<(),String>{
  self.store.as_mut().ok_or("Profile storage is unavailable; existing files were not modified.")?.save(&next)?;
  self.bank=next;Ok(())
 }
 pub fn save(&mut self)->Result<(),String>{
  let mut next=self.bank.clone();next.update(self.collect()?)?;self.commit_bank(next)?;self.macro_save_due=None;Ok(())
 }
 /// Persist only fields acknowledged by the completed transaction.
 /// Leave unsent edits in the live draft, and never update on failed writes.
 pub fn save_applied(&mut self,active:usize,group:Group,sent:&Draft)->Result<(),String>{
  if self.bank.active!=active{return Err("Active profile changed during apply.".into());}
  let mut next=self.bank.clone();let mut d=next.active().draft.clone();
  match group{
   Group::Performance|Group::Lighting=>{
    d.rate=sent.rate;d.lod=sent.lod;d.motion_sync=sent.motion_sync;d.scroll=sent.scroll;
    d.sleep=sent.sleep;d.move_off=sent.move_off;d.active_dpi=sent.active_dpi;d.effect=sent.effect;
    if group==Group::Lighting{
     d.static_colour=sent.static_colour;d.breathing_colour=sent.breathing_colour;
     for e in settings::EFFECT_ORDER{
      if e.has_brightness(){d.brightness[e.index()]=sent.brightness[e.index()];}
      if e.has_speed(){d.speed[e.index()]=sent.speed[e.index()];}
     }
    }
   },
   Group::Dpi=>d.dpi=sent.dpi,
   Group::Buttons=>{
    d.buttons=sent.buttons.clone();
    for b in &sent.buttons{
     if buttons::name(b.action)==Some("Macro"){
      let (slot,_)=pegasus_control::macros::assignment(&b.parameter)?;
      d.macros[slot]=sent.macros[slot].clone();
     }
    }
   },
  }
  next.update(d)?;self.commit_bank(next)
 }
 pub fn set_notice(&mut self,message:String,temporary:bool){
  self.notice_until=if temporary&&!message.is_empty(){Some(std::time::Instant::now()+std::time::Duration::from_secs(12))}else{None};
  self.notice=message;
 }
 pub fn expire_notice(&mut self,now:std::time::Instant)->Option<String>{
  if self.notice_until.is_some_and(|until|now>=until){
   self.notice_until=None;Some(std::mem::take(&mut self.notice))
  }else{None}
 }
 pub fn load_profile(&mut self)->Result<(),String>{
  if self.profile_slot==self.bank.active{return Ok(());}
  if !self.unsaved_macro_slots().is_empty(){return Err("Unsaved macro edits. Fix them or use Restore macro before switching profiles.".into());}
  if self.dirty(){return Err("Save the active draft or use Reload before switching profiles.".into());}
  let mut next=self.bank.clone();next.select(self.profile_slot)?;self.commit_bank(next)?;
  self.reset(self.bank.active().draft.clone());Ok(())
 }
 /// Create a saved profile without discarding the current, potentially unfinished draft.
 pub fn new_profile(&mut self,name:&str,d:Draft)->Result<(),String>{
  let mut next=self.bank.clone();let active=next.active;next.add(name,d)?;
  let selected=next.active;next.select(active)?;self.commit_bank(next)?;
  self.profile_slot=selected;Ok(())
 }
 pub fn suggested_name(&self,requested:&str,fallback:&str)->String{
  let base=if requested.trim().is_empty()||self.bank.profiles.iter().any(|p|p.name.eq_ignore_ascii_case(requested.trim())){fallback}else{requested.trim()};
  if !self.bank.profiles.iter().any(|p|p.name.eq_ignore_ascii_case(base)){return base.to_string();}
  for n in 2..=17{let prefix:String=base.chars().take(16).collect();let candidate=format!("{prefix} {n}");if !self.bank.profiles.iter().any(|p|p.name.eq_ignore_ascii_case(&candidate)){return candidate;}}
  base.to_string()
 }
 pub fn macro_lines(&self)->Vec<String>{
  self.draft.macros[self.macro_slot].text.lines().enumerate().map(|(i,line)|format!("{}  {}",i+1,line)).collect()
 }
 pub fn selected_line(&self)->usize{self.event_line.parse::<usize>().unwrap_or(1).saturating_sub(1)}
 pub fn select_event(&mut self,index:usize)->Result<(),String>{
  let text=self.draft.macros[self.macro_slot].text.lines().nth(index).ok_or("Select an existing line")?.to_string();
  self.event_line=(index+1).to_string();self.event_text=text;Ok(())
 }
 pub fn replace_macro_text(&mut self,text:&str){
  self.draft.macros[self.macro_slot].text=editor::normalize_lines(text);
  self.clamp_event();
 }
 pub fn clamp_event(&mut self){
  let count=self.draft.macros[self.macro_slot].text.lines().count();
  if count==0{self.event_line="1".into();}
  else if self.selected_line()>=count{let _=self.select_event(count-1);}
 }
 pub fn restore_macro(&mut self){
  self.draft.macros[self.macro_slot]=self.bank.active().draft.macros[self.macro_slot].clone();
  self.event_line="1".into();let _=self.select_event(0);
 }

 pub fn reload(&mut self)->Result<(),String>{
  self.store.as_ref().ok_or("Profile storage unavailable")?.verify_unchanged()?;
  self.reset(self.bank.active().draft.clone());Ok(())
 }
 pub fn set_assignment(&mut self,action:usize){
  let parameter=match buttons::name(action){Some("Single Key")=>"A",Some("Combo Key")=>"CTRL+A",Some("Fire Key")=>"Left,3,100",Some("Keyboard Repeat")=>"A,3,100",Some("Macro")=>"1,1",_=>""};
  self.draft.buttons[self.button]=buttons::Assignment{action,parameter:parameter.into()};
 }
 /// Accept only a capture for the exact original assignment and profile.
 pub fn accept_capture(&mut self,active:usize,slot:usize,original:&buttons::Assignment,captured:pegasus_control::chords::Captured)->Result<(),String>{
  if self.bank.active!=active||self.draft.buttons.get(slot)!=Some(original){return Err("Assignment changed while capturing; selection discarded.".into());}
  let candidate=captured_assignment(original,captured)?;
  self.draft.buttons[slot]=candidate;Ok(())
 }
 pub fn edit_event(&mut self,op:usize)->Result<(),String>{
  let row=self.event_line.trim().parse::<usize>().map_err(|_|"Enter a line number starting at 1")?.checked_sub(1).ok_or("Enter a line number starting at 1")?;
  let op=[editor::Edit::Append,editor::Edit::Insert,editor::Edit::Replace,editor::Edit::Delete,editor::Edit::Up,editor::Edit::Down].get(op).copied().ok_or("Unknown edit")?;
  let m=&mut self.draft.macros[self.macro_slot];
  if !matches!(op,editor::Edit::Append|editor::Edit::Insert) && row>=m.text.lines().count(){return Err("Select an existing line".into());}
  let (s,i)=editor::edit_line(&m.text,row,op,&self.event_text)?;m.text=s;self.event_line=(i+1).to_string();let _=self.select_event(i);Ok(())
 }
 pub fn preview(&self,mode:Mode,group:Group)->Result<String,String>{
  let plan=settings::preview(mode,&self.collect()?,group,None)?;
  let mut s=String::from("Offline draft preview — no mouse reports sent.\r\n\r\n");
  for p in &plan{s.push_str(&format!("TX {}\r\nRX {}\r\n",protocol::hex(&p.tx),protocol::hex(&p.rx)));}
  Ok(s)
 }
 pub fn import_macro(&mut self,path:&Path)->Result<(),String>{
  self.draft.macros[self.macro_slot]=pegasus_control::macro_files::import(path)?;self.event_line="1".into();let _=self.select_event(0);Ok(())
 }
 pub fn validate_macro(&self)->Result<(),String>{validate_definition(&self.draft.macros[self.macro_slot])}
 /// A native recording may only replace the exact draft that started it.
 pub fn accept_recording(&mut self,active:usize,slot:usize,original:&str,text:&str)->Result<(),String>{
  if self.bank.active!=active||self.macro_slot!=slot||slot>=self.draft.macros.len()||self.draft.macros[slot].text!=original{return Err("Macro changed while recording; recording discarded.".into());}
  let mut candidate=self.draft.macros[slot].clone();candidate.text=editor::normalize_lines(text);
  validate_definition(&candidate)?;self.draft.macros[slot]=candidate;
  self.event_line="1".into();let _=self.select_event(0);Ok(())
 }
}
/// Retain the core validator as authority, but explain common balance errors
/// using the original source line and key name. No events are repaired silently.
fn validate_definition(m:&pegasus_control::macros::Definition)->Result<(),String>{
 use pegasus_control::macros::{self,Event};
 let Err(original)=m.validate() else{return Ok(());};
 if !original.contains("Unbalanced key event")&&!original.contains("Unbalanced mouse event")&&!original.contains("All keys/buttons must be released"){return Err(original);}
 let events=macros::parse(&m.text)?;
 let mut keys=[None::<(usize,&str)>;256];let mut mouse=[None::<(usize,&str)>;32];
 for ((line,source),event) in m.text.lines().enumerate().filter(|(_,l)|!l.trim().is_empty()).zip(events){
  let name=source.split_whitespace().nth(1).unwrap_or("input");
  let (held,down,press,release)=match event{
   Event::KeyDown(k)=>(Some(&mut keys[k as usize]),true,"PRESS","RELEASE"),
   Event::KeyUp(k)=>(Some(&mut keys[k as usize]),false,"PRESS","RELEASE"),
   Event::MouseDown(k)=>(Some(&mut mouse[k as usize]),true,"MOUSEPRESS","MOUSERELEASE"),
   Event::MouseUp(k)=>(Some(&mut mouse[k as usize]),false,"MOUSEPRESS","MOUSERELEASE"),
   _=>(None,false,"","")
  };
  if let Some(held)=held{
   if down{
    if held.is_some(){return Err(format!("Line {}: {name} already pressed. Add {release} {name} before another {press}.",line+1));}
    *held=Some((line+1,name));
   }else{
    if held.is_none(){return Err(format!("Line {}: {name} not pressed. Add {press} {name} before {release}.",line+1));}
    *held=None;
   }
  }
 }
 if let Some((line,name))=keys.into_iter().flatten().next(){return Err(format!("Line {line}: {name} still held. Add RELEASE {name}."));}
 if let Some((line,name))=mouse.into_iter().flatten().next(){return Err(format!("Line {line}: {name} still held. Add MOUSERELEASE {name}."));}
 Err(original)
}
pub fn capture_kind(action:usize)->Option<pegasus_control::chords::Kind>{
 buttons::name(action).and_then(pegasus_control::chords::Kind::from_action)
}
fn captured_assignment(original:&buttons::Assignment,captured:pegasus_control::chords::Captured)->Result<buttons::Assignment,String>{
 use pegasus_control::chords::Captured;
 use editor::Parameter;
 let value=match (buttons::name(original.action),captured){
  (Some("Single Key"),Captured::Key(p@Parameter::Single{..}))=>p,
  (Some("Combo Key"),Captured::Key(p@Parameter::Combo{..}))=>p,
  (Some("Keyboard Repeat"),Captured::Key(Parameter::Single{key}))=>{
   let Parameter::Repeat{count,interval,..}=editor::decode(original)? else{return Err("Invalid keyboard repeat parameters.".into());};
   Parameter::Repeat{key,count,interval}
  },
  (Some("Fire Key"),Captured::Mouse(button))=>{
   let Parameter::Fire{count,delay,..}=editor::decode(original)? else{return Err("Invalid fire key parameters.".into());};
   Parameter::Fire{button,count,delay}
  },
  _=>return Err("Captured input does not match the selected assignment.".into()),
 };
 editor::encode(original.action,value)
}
pub fn hint(action:usize)->&'static str{match buttons::name(action){Some("Single Key")=>"Key (e.g. A, F1, ENTER)",Some("Combo Key")=>"Chord (e.g. CTRL+SHIFT+A)",Some("Fire Key")=>"Mouse button, repeats, interval ms (Left,3,100)",Some("Keyboard Repeat")=>"Key, repeats, interval ms (A,3,100)",Some("Macro")=>"Macro slot, playback (1,3 / 1,hold / 1,toggle)",_=>""}}
const PALETTE:[[u8;3];7]=[[72,220,145],[74,128,255],[245,214,66],[240,90,185],[72,222,240],[240,240,240],[245,69,75]];
fn rgb_at(h:f32)->[u8;3]{let h=h.rem_euclid(1.)*6.;let x=((1.-(h.rem_euclid(2.)-1.).abs())*255.) as u8;match h as u8{0=>[255,x,0],1=>[x,255,0],2=>[0,255,x],3=>[0,x,255],4=>[x,0,255],_=>[255,0,x]}}
pub fn light(d:&Draft,time:f32,trigger:f32)->[[u8;3];12]{
 let e=d.effect;let i=e.index();let t=time*(0.3+d.speed[i] as f32*0.18);
 let b=if e.has_brightness(){d.brightness[i] as f32/3.}else{1.};
 let fixed=if e==Effect::Breathing{d.breathing_colour}else{d.static_colour};
 let c=PALETTE[settings::COLOURS.iter().position(|v|*v==fixed).unwrap_or(0)];
 std::array::from_fn(|i|{let x=i as f32/12.;let (rgb,level)=match e{
  Effect::Off=>([0,0,0],0.),Effect::Static=>(c,1.),
  Effect::Breathing=>(c,0.12+0.88*(0.5+0.5*(t*3.14159).sin())),
  Effect::SevenColourBreathing=>(PALETTE[t.floor() as usize%7],0.12+0.88*(t.fract()*3.14159).sin()),
  Effect::Neon=>(rgb_at(t*0.24),1.),Effect::Wave=>(rgb_at(x-t*0.25),1.),
  Effect::Responsive=>(rgb_at(x),trigger.clamp(0.,1.)),
  Effect::GoWithoutTrace=>(rgb_at(x+t*0.15),(1.-((x-t*0.7).rem_euclid(1.)*3.)).max(0.)),
  Effect::YoYo=>(rgb_at(x), (1.-((x-(0.5+0.5*(t*3.).sin())).abs()*4.)).max(0.)),
  Effect::Marbles=>(rgb_at(x+0.3*t),(0.25+0.75*((x*15.+t*4.).sin().abs())).min(1.)),
 };rgb.map(|v|(v as f32*level*b) as u8)})
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn captured_assignments_preserve_parameters_and_validate(){
  use pegasus_control::chords::Captured;
  use editor::Parameter;
  let a=|name,parameter:&str|buttons::Assignment{action:buttons::by_name(name).unwrap(),parameter:parameter.into()};
  let key=Captured::Key(Parameter::Single{key:1});
  assert_eq!(captured_assignment(&a("Single Key","A"),key).unwrap().parameter,"B");
  assert_eq!(captured_assignment(&a("Combo Key","CTRL+A"),Captured::Key(Parameter::Combo{key:1,mask:3})).unwrap().parameter,"CTRL+SHIFT+B");
  assert_eq!(captured_assignment(&a("Fire Key","Left,7,230"),Captured::Mouse(2)).unwrap().parameter,"Middle,7,230");
  assert_eq!(captured_assignment(&a("Keyboard Repeat","A,7,230"),key).unwrap().parameter,"B,7,230");
  assert!(captured_assignment(&a("Fire Key","Left,0,230"),Captured::Mouse(2)).is_err());
  assert!(captured_assignment(&a("Combo Key","CTRL+A"),key).is_err());
  assert!(captured_assignment(&a("Forward",""),key).is_err());
  assert!(captured_assignment(&a("Single Key","A"),Captured::Key(Parameter::Single{key:999})).is_err());
  assert!(capture_kind(a("Macro","1,1").action).is_none());
 }
 #[test]fn capture_changes_only_target_local_assignment(){
  use pegasus_control::chords::Captured;
  use editor::Parameter;
  let mut s=State::open(std::env::temp_dir().join("pegasus-366-nonexistent-dir"));
  let original=buttons::Assignment{action:buttons::by_name("Single Key").unwrap(),parameter:"A".into()};
  s.draft.buttons[1]=original.clone();let before=s.draft.clone();
  let bank_before=s.bank.active().draft.clone();
  let value=Captured::Key(Parameter::Single{key:1});
  assert!(s.accept_capture(1,1,&original,value).is_err());
  assert!(s.accept_capture(0,0,&original,value).is_err());
  assert_eq!(s.draft,before);
  s.accept_capture(0,1,&original,value).unwrap();
  let mut expected=before;expected.buttons[1].parameter="B".into();
  assert_eq!(s.draft,expected);assert_eq!(s.bank.active().draft,bank_before);
  assert!(s.accept_capture(0,1,&original,value).is_err());
 }
 #[test]fn applied_groups_persist_without_saving_unrelated_edits(){
  use std::time::{SystemTime,UNIX_EPOCH};
  let dir=std::env::temp_dir().join(format!("pegasus-364-save-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
  std::fs::create_dir_all(&dir).unwrap();
  let mut s=State::open(dir.clone());let mut sent=Draft::default();
  sent.rate=125;sent.scroll=12;sent.effect=Effect::Neon;sent.dpi[0].dpi=400;sent.speed[Effect::Neon.index()]=1;
  sent.macros[7].name="Unsaved local".into();
  s.draft=sent.clone();s.dpi[0]="400".into();s.scroll="12".into();
  s.save_applied(0,Group::Performance,&sent).unwrap();
  let d=State::open(dir.clone()).draft;assert_eq!(d.rate,125);assert_eq!(d.scroll,12);assert_eq!(d.effect,Effect::Neon);
  assert_eq!(d.dpi[0].dpi,800);assert_eq!(d.speed[Effect::Neon.index()],5);assert_ne!(d.macros[7].name,sent.macros[7].name);
  assert_eq!(s.draft,sent);assert!(s.dirty());
  s.save_applied(0,Group::Dpi,&sent).unwrap();s.save_applied(0,Group::Lighting,&sent).unwrap();
  let d=State::open(dir.clone()).draft;assert_eq!(d.dpi[0].dpi,400);assert_eq!(d.speed[Effect::Neon.index()],1);
  sent.macros[0].text="PRESS A\nRELEASE A".into();sent.buttons[0]=buttons::Assignment{action:buttons::by_name("Macro").unwrap(),parameter:"1,1".into()};
  s.save_applied(0,Group::Buttons,&sent).unwrap();let d=State::open(dir.clone()).draft;
  assert_eq!(d.buttons[0],sent.buttons[0]);assert_eq!(d.macros[0],sent.macros[0]);assert_ne!(d.macros[7].name,sent.macros[7].name);
  assert!(s.save_applied(1,Group::Performance,&sent).is_err());
  let before=std::fs::read(dir.join("PegasusControl.modern.profiles.txt")).unwrap();
  sent.scroll=0;assert!(s.save_applied(0,Group::Performance,&sent).is_err());
  assert_eq!(before,std::fs::read(dir.join("PegasusControl.modern.profiles.txt")).unwrap());
  std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn success_notice_expires_but_error_remains(){
  use std::time::{Instant,Duration};
  let mut s=State::open(std::env::temp_dir().join("pegasus-stage364-nonexistent-dir"));
  s.set_notice("Saved".into(),true);assert!(s.expire_notice(Instant::now()+Duration::from_secs(5)).is_none());
  assert_eq!(s.expire_notice(Instant::now()+Duration::from_secs(13)),Some("Saved".into()));assert!(s.notice.is_empty());
  s.set_notice("Saved".into(),true);s.set_notice("Error".into(),false);
  assert!(s.expire_notice(Instant::now()+Duration::from_secs(20)).is_none());assert_eq!(s.notice,"Error");
 }
 #[test]fn preview_unchanged_and_invalid_draft_rejected(){let mut s=State::open(std::env::temp_dir().join("pegasus-stage27-nonexistent-dir"));assert_eq!(s.collect().unwrap(),Draft::default());let p=s.preview(Mode::Wireless,Group::Performance).unwrap();assert!(p.contains("TX "));s.dpi[0]="x".into();assert!(s.preview(Mode::Wireless,Group::Dpi).is_err());}
 #[test]fn button_parameters_preserve_wire_grammar(){let mut s=State::open(std::env::temp_dir().join("pegasus-stage27-nonexistent-dir"));s.set_assignment(buttons::by_name("Keyboard Repeat").unwrap());assert!(s.collect().is_ok());s.draft.buttons[0].parameter="A,0,100".into();assert!(s.collect().is_err());}
 #[test]fn independent_button_rows_preserve_other_mappings(){
  let mut s=State::open(std::env::temp_dir().join("pegasus-stage28-nonexistent-dir"));
  let original=s.draft.buttons.clone();s.button=1;s.set_assignment(buttons::by_name("Single Key").unwrap());
  assert_eq!(s.draft.buttons[0],original[0]);assert_eq!(s.draft.buttons[2],original[2]);
  assert_eq!(s.draft.buttons[1].parameter,"A");assert!(s.collect().is_ok());
  s.button=2;s.set_assignment(buttons::by_name("Fire Key").unwrap());assert_eq!(s.draft.buttons[1].parameter,"A");assert!(s.collect().is_ok());
 }
 #[test]fn battery_display_matches_gauge_without_tilde(){
  use pegasus_control::{monitor::Reading,protocol::{Status,Power},bluetooth};
  let r=Reading::Status(Mode::Wireless,Status{power:Power::WirelessActive,raw:Some(946),flag7:0});
  let d=battery_display(&r);assert_eq!(d.percent,Some(70));assert_eq!(d.value,"70%");assert_eq!(d.band,"Kreo band 70%");assert_eq!(d.voltage,"3.902 V");
  for r in [Reading::Status(Mode::Wireless,Status{power:Power::ReceiverOnly,raw:None,flag7:0}),Reading::Bluetooth(bluetooth::State::Connected),Reading::Status(Mode::Wired,Status{power:Power::UsbPowered,raw:Some(946),flag7:0})]{
   let d=battery_display(&r);assert_eq!(d.percent,None);assert_eq!(d.value,"Unavailable");assert!(d.band.is_empty());assert!(d.voltage.is_empty());
  }
 }

 #[test]fn tray_tooltip_uses_same_estimate_as_dashboard(){
  use pegasus_control::{monitor::Reading,protocol::{Status,Power}};
  for raw in [900,946,977]{
   let r=Reading::Status(Mode::Wireless,Status{power:Power::WirelessActive,raw:Some(raw),flag7:0});
   let d=battery_display(&r);let tip=tray_tooltip(Some(&r),0);
   assert!(tip.contains("2.4 GHz wireless"));assert!(tip.contains(&format!("Estimated battery: {}",d.value)));
   assert!(tip.encode_utf16().count()<128);
  }
 }
 #[test]fn tray_tooltip_never_exposes_unavailable_or_old_charge(){
  use pegasus_control::{monitor::Reading,protocol::{Status,Power},bluetooth};
  for r in [Reading::Absent,Reading::Ambiguous,Reading::ScanError,Reading::Unverified(Mode::Wireless),
   Reading::Status(Mode::Wireless,Status{power:Power::ReceiverOnly,raw:Some(946),flag7:0}),
   Reading::Status(Mode::Wireless,Status{power:Power::WirelessActive,raw:None,flag7:0}),
   Reading::Status(Mode::Wired,Status{power:Power::UsbPowered,raw:Some(946),flag7:0}),
   Reading::Bluetooth(bluetooth::State::Connected)]{
   let tip=tray_tooltip(Some(&r),0);assert!(!tip.contains('%'));assert!(tip.contains("Battery unavailable")||tip.contains("Battery unknown"));assert!(tip.encode_utf16().count()<128);
  }
  assert_eq!(tray_tooltip(None,1),"Pegasus Control\nChecking connection\nBattery unavailable");
 }
 #[test]fn compact_connection_labels_do_not_authorize(){
  use pegasus_control::{monitor::Reading,protocol::{Status,Power},bluetooth};
  let r=Reading::Status(Mode::Wireless,Status{power:Power::ReceiverOnly,raw:None,flag7:0});
  assert_eq!(connection_display(&r,0),(1,"Receiver connected","Mouse unconfirmed",false));
  assert_eq!(r.mode(),None);
  assert_eq!(connection_display(&Reading::Bluetooth(bluetooth::State::Connected),3),(3,"Bluetooth","Connected",true));
  assert_eq!(connection_display(&Reading::Absent,0),(0,"No device found","",false));
 }
 #[test]fn all_effects_selectable_and_previewed(){
  let mut d=Draft::default();
  for (i,e) in settings::EFFECT_ORDER.iter().enumerate(){d.effect=*e;assert_eq!(d.effect.index(),i);let frame=light(&d,0.7,1.);assert_eq!(frame.iter().any(|rgb|*rgb!=[0;3]),i!=0);}
 }
 #[test]fn macro_move_tracks_selected_row(){
  let mut s=State::open(std::env::temp_dir().join("pegasus-stage32-nonexistent-dir"));
  s.draft.macros[0].text="PRESS A\nDELAY 100\nRELEASE A".into();
  s.select_event(1).unwrap();assert_eq!(s.event_text,"DELAY 100");
  s.edit_event(5).unwrap();assert_eq!(s.selected_line(),2);assert_eq!(s.draft.macros[0].text,"PRESS A\nRELEASE A\nDELAY 100");
  s.edit_event(4).unwrap();assert_eq!(s.selected_line(),1);assert_eq!(s.event_text,"DELAY 100");
 }
 #[test]fn cleared_macro_reinserts_and_moves_without_switching_slots(){
  let mut s=State::open(std::env::temp_dir().join("pegasus-stage33-nonexistent-dir"));
  s.replace_macro_text("PRESS A\r\nPRESS B\r\nPRESS C");
  s.select_event(2).unwrap();
  s.replace_macro_text("");
  assert_eq!(s.macro_lines().len(),0);assert_eq!(s.selected_line(),0);
  assert_eq!(s.event_text,"PRESS C"); // retain the event to insert
  s.event_text="PRESS A".into();s.edit_event(1).unwrap();
  assert_eq!(s.draft.macros[0].text,"PRESS A");
  s.event_text="PRESS B".into();s.edit_event(0).unwrap();
  s.event_text="PRESS C".into();s.edit_event(0).unwrap();
  assert_eq!(s.macro_lines(),vec!["1  PRESS A","2  PRESS B","3  PRESS C"]);
  s.edit_event(4).unwrap();
  assert_eq!(s.draft.macros[0].text,"PRESS A\nPRESS C\nPRESS B");assert_eq!(s.selected_line(),1);
  s.edit_event(4).unwrap();
  assert_eq!(s.macro_lines(),vec!["1  PRESS C","2  PRESS A","3  PRESS B"]);assert_eq!(s.selected_line(),0);
  assert!(s.edit_event(4).is_err());
  s.replace_macro_text("");s.event_text="DELAY 100".into();s.edit_event(1).unwrap();
  assert_eq!(s.draft.macros[0].text,"DELAY 100");
  assert_eq!(s.macro_lines(),vec!["1  DELAY 100"]);assert_eq!(s.macro_slot,0);
 }
 #[test]fn macro_balance_diagnostics_preserve_validation(){
  let mut s=State::open(std::env::temp_dir().join("pegasus-stage35-nonexistent-dir"));
  for (text,expected) in [("PRESS A\n\nPRESS A","Line 3: A already pressed"),("RELEASE B","Line 1: B not pressed"),("PRESS A","Add RELEASE A"),("MOUSEPRESS LEFT","Add MOUSERELEASE LEFT"),("MOUSERELEASE RIGHT","Line 1: RIGHT not pressed")]{
   s.replace_macro_text(text);assert!(s.validate_macro().unwrap_err().contains(expected));assert!(s.collect().unwrap_err().contains(expected));
  }
  s.replace_macro_text("PRESS A\nDELAY 100\nRELEASE A");assert!(s.validate_macro().is_ok());assert!(s.collect().is_ok());
 }
 #[test]fn recording_commit_requires_unchanged_target_and_balanced_text(){
  let mut s=State::open(std::env::temp_dir().join("pegasus-stage35-nonexistent-dir"));
  let take="PRESS A\nRELEASE A";
  assert!(s.accept_recording(0,0,"",take).is_ok());assert_eq!(s.draft.macros[0].text,take);
  assert!(s.accept_recording(0,0,"","PRESS B\nRELEASE B").is_err());
  assert!(s.accept_recording(0,0,take,"PRESS B").is_err());assert_eq!(s.draft.macros[0].text,take);
  s.macro_slot=1;assert!(s.accept_recording(0,0,take,take).is_err());assert!(s.draft.macros[1].text.is_empty());
 }
 #[test]fn independent_profile_operations_preserve_unfinished_macro(){
  let dir=std::env::temp_dir().join(format!("pegasus-stage32-model-{}",std::process::id()));
  let _=std::fs::remove_dir_all(&dir);std::fs::create_dir_all(&dir).unwrap();
  let mut s=State::open(dir.clone());s.draft.macros[0].text="PRESS A".into();
  assert!(s.save().unwrap_err().contains("Macro 1"));assert!(s.preview(Mode::Wireless,Group::Buttons).is_err());
  let saved=s.bank.active().draft.clone();let name=s.suggested_name("Default","New profile");
  s.new_profile(&name,Draft::default()).unwrap();assert_eq!(s.profile_slot,1);assert_eq!(s.bank.active,0);assert_eq!(s.draft.macros[0].text,"PRESS A");
  s.new_profile("Copy",saved).unwrap();assert_eq!(s.bank.profiles.len(),3);assert!(s.load_profile().is_err());
  s.restore_macro();assert!(s.save().is_ok());assert!(s.load_profile().is_ok());assert_eq!(s.bank.active,2);
  std::fs::remove_dir_all(dir).unwrap();
 }

 fn autosave_dir()->PathBuf{
  use std::time::{SystemTime,UNIX_EPOCH};
  let dir=std::env::temp_dir().join(format!("pegasus-3612-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
  std::fs::create_dir_all(&dir).unwrap();dir
 }
 #[test]fn tray_clean_session_roundtrip_and_edit_guards(){
  let dir=autosave_dir();let mut s=State::open(dir.clone());
  let p=Placement{left:-500,top:20,right:700,bottom:900,maximized:true};
  let name=s.bank.active().name.clone();
  let r=s.tray_resume(1,2,&name,p).expect("clean draft can release GUI");
  assert_eq!(r.connection,1);assert_eq!(r.page,2);
  s.draft.rate=125;assert!(s.tray_resume(1,0,&name,p).is_none());
  s.draft=s.bank.active().draft.clone();
  let original=s.dpi[0].clone();s.dpi[0]=format!("0{original}");
  assert!(s.tray_resume(1,1,&name,p).is_none()); // preserve even equivalent raw text
  s.dpi[0]="invalid".into();assert!(s.tray_resume(1,1,&name,p).is_none());
  s.dpi[0]=original;s.event_text="DELAY 321".into();assert!(s.tray_resume(1,4,&name,p).is_none());
  s.event_text="PRESS A".into();assert!(s.tray_resume(1,5,"New typed name",p).is_none());
  s.draft.macros[0].text="PRESS A".into();assert!(s.tray_resume(1,4,&name,p).is_none());
  s.draft=s.bank.active().draft.clone();s.draft.macros[0].text="PRESS A\nRELEASE A".into();
  s.save().unwrap();s.select_event(1).unwrap();s.button=2;
  let r=s.tray_resume(2,4,&name,p).unwrap();assert!(r.event_from_line);
  let mut reopened=State::open(dir.clone());reopened.restore_tray_session(r);
  assert_eq!(reopened.button,2);assert_eq!(reopened.event_line,"2");assert_eq!(reopened.event_text,"RELEASE A");
  // External modification must not cause silently losing local state.
  std::fs::write(dir.join("PegasusControl.modern.profiles.txt"),"external").unwrap();
  assert!(s.tray_resume(2,4,&name,p).is_none());
  std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn macro_autosave_debounce_and_local_only(){
  use std::time::{Instant,Duration};
  let dir=autosave_dir();let mut s=State::open(dir.clone());
  let baseline=s.bank.active().draft.clone();
  s.draft.rate=125;s.scroll="bad scroll".into();s.dpi[0]="400".into();s.draft.effect=Effect::Neon;
  s.draft.buttons[0].parameter="unapplied".into();
  s.macro_slot=2;s.draft.macros[2].name="ABC".into();s.replace_macro_text("PRESS A\nRELEASE A");
  let t=Instant::now();s.queue_macro_save(t);
  assert!(!s.macro_save_ready(t+Duration::from_millis(699)));
  s.queue_macro_save(t+Duration::from_millis(600));
  assert!(!s.macro_save_ready(t+Duration::from_millis(1000)));
  assert!(s.macro_save_ready(t+Duration::from_millis(1300)));
  assert_eq!(s.flush_macro_save().unwrap(),1);
  assert_eq!(s.flush_macro_save().unwrap(),0);assert!(s.macro_save_status().is_empty());
  let mut expected=baseline;expected.macros[2]=s.draft.macros[2].clone();
  assert_eq!(State::open(dir.clone()).draft,expected);
  assert_eq!(s.scroll,"bad scroll");assert_eq!(s.dpi[0],"400");assert!(s.dirty());
  std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn invalid_macro_never_replaces_last_valid_and_does_not_block_other_macros(){
  let dir=autosave_dir();let mut s=State::open(dir.clone());
  s.draft.macros[0].text="PRESS A\nRELEASE A".into();s.flush_macro_save().unwrap();
  s.draft.macros[0].text="PRESS B".into();
  s.draft.macros[1].name="Other".into();s.draft.macros[1].text="PRESS C\nRELEASE C".into();
  assert_eq!(s.flush_macro_save().unwrap(),1);assert_eq!(s.unsaved_macro_slots(),vec![0]);
  let reopened=State::open(dir.clone());assert_eq!(reopened.draft.macros[0].text,"PRESS A\nRELEASE A");assert_eq!(reopened.draft.macros[1],s.draft.macros[1]);
  assert_eq!(s.draft.macros[0].text,"PRESS B");assert!(s.macro_save_status().contains("unsaved"));
  s.new_profile("Another",Draft::default()).unwrap();assert!(s.load_profile().is_err());
  assert_eq!(s.draft.macros[0].text,"PRESS B");
  s.restore_macro();assert!(s.unsaved_macro_slots().is_empty());
  s.load_profile().unwrap();assert_eq!(s.bank.active().name,"Another");assert!(s.macro_save_status().is_empty());
  std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn autosave_preserves_saved_assignment_integrity(){
  let dir=autosave_dir();let mut s=State::open(dir.clone());
  s.draft.macros[0].text="PRESS A\nRELEASE A".into();
  s.draft.buttons[0]=buttons::Assignment{action:buttons::by_name("Macro").unwrap(),parameter:"1,hold".into()};
  s.save().unwrap();let before=s.bank.active().draft.clone();
  s.draft.macros[0].text="".into();
  s.draft.macros[1].name="Other".into();
  assert!(s.flush_macro_save().is_err());
  let saved=State::open(dir.clone()).draft;
  assert_eq!(saved.macros[0],before.macros[0]);assert_eq!(saved.buttons,before.buttons);
  assert_eq!(saved.macros[1].name,"Other");assert!(s.macro_unsaved(0));assert!(!s.macro_unsaved(1));
  s.draft.macros[0].text="PRESS LSHIFT\nMOUSEPRESS LEFT\nMOUSERELEASE LEFT\nRELEASE LSHIFT".into();
  assert!(s.flush_macro_save().is_err());assert_eq!(State::open(dir.clone()).draft.macros[0],before.macros[0]);
  std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn macro_autosave_never_overwrites_external_conflict(){
  let dir=autosave_dir();let mut s=State::open(dir.clone());
  s.draft.macros[0].name="Original".into();s.flush_macro_save().unwrap();
  let mut external=State::open(dir.clone());external.draft.macros[0].name="External".into();external.flush_macro_save().unwrap();
  s.draft.macros[0].name="Local unsaved".into();
  assert!(s.flush_macro_save().is_err());assert!(s.macro_unsaved(0));
  assert_eq!(s.draft.macros[0].name,"Local unsaved");assert_eq!(State::open(dir.clone()).draft.macros[0].name,"External");
  std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn macro_autosave_profiles_remain_isolated(){
  let dir=autosave_dir();let mut s=State::open(dir.clone());
  s.draft.macros[2].name="ABC".into();s.flush_macro_save().unwrap();
  s.new_profile("Second",Draft::default()).unwrap();s.load_profile().unwrap();
  s.draft.macros[2].name="DEF".into();s.flush_macro_save().unwrap();
  s.profile_slot=0;s.load_profile().unwrap();assert_eq!(s.draft.macros[2].name,"ABC");
  s.profile_slot=1;s.load_profile().unwrap();assert_eq!(s.draft.macros[2].name,"DEF");
  std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn off_and_static_preview(){let mut d=Draft::default();assert_eq!(light(&d,1.,0.),[[0;3];12]);d.effect=Effect::Static;assert!(light(&d,1.,0.).iter().all(|x|*x==light(&d,2.,0.)[0]));d.effect=Effect::Wave;assert_ne!(light(&d,0.,0.),light(&d,1.,0.));}
}
