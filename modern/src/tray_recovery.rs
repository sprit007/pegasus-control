//! A private local handoff journal, distinct from a saved profile.
//! Raw, possibly invalid editor text is recoverable but never applied to HID.
//! No text travels in the native tray's command line.
use crate::model::{State,Resume,Placement};
use pegasus_control::{profiles,settings::Draft,buttons,macros};
use std::{path::{Path,PathBuf},io::{Read,Write}};
const NAME:&str="PegasusControl.modern.tray-recovery.bin";
const MAGIC:&[u8]=b"PEGASUS-TRAY-RECOVERY-1\n";
const LIMIT:usize=4*1024*1024;
const TEXT_LIMIT:usize=65536;

#[derive(Debug,PartialEq,Eq)]
pub struct Recovery{
 pub resume:Resume,
 base:String,draft:Draft,dpi:[String;6],scroll:String,
 event_line:String,event_text:String,pub profile_name:String,
}
pub fn path(directory:&Path)->PathBuf{directory.join(NAME)}
pub fn pending(directory:&Path)->bool{path(directory).exists()}
impl Recovery{
 pub fn capture(s:&State,connection:i32,page:i32,profile_name:&str,placement:Placement)->Result<Self,String>{
  s.store.as_ref().ok_or("Profile storage unavailable")?.verify_unchanged()?;
  // The native sidecar only needs bounded view coordinates. The raw line
  // number and editor text are stored in the journal, not in its arguments.
  let r=Resume{connection,page,button:s.button,macro_slot:s.macro_slot,profile_slot:s.profile_slot,
   event_line:1,event_from_line:false,placement};
  let resume=Resume::decode(&r.encode()).ok_or("Invalid window or view state")?;
  let result=Self{resume,base:profiles::encode_bank(&s.bank)?,draft:s.draft.clone(),dpi:s.dpi.clone(),scroll:s.scroll.clone(),
   event_line:s.event_line.clone(),event_text:s.event_text.clone(),profile_name:profile_name.into()};
  let encoded=result.encode()?;
  if Self::decode(&encoded)?!=result{return Err("Tray recovery round-trip mismatch".into());}
  Ok(result)
 }
 fn encode(&self)->Result<Vec<u8>,String>{
  // Validate the numeric settings through the existing profile parser, while
  // preserving unfinished text and even an all-disabled DPI draft separately.
  let mut numeric=self.draft.clone();
  let mask=self.draft.dpi.iter().enumerate().fold(0u8,|m,(i,s)|m|(u8::from(s.enabled)<<i));
  for stage in &mut numeric.dpi{stage.enabled=true;}
  numeric.buttons=buttons::defaults();numeric.macros=macros::defaults();
  numeric.validate()?;
  let mut fields=vec![self.resume.encode(),self.base.clone(),profiles::encode_draft(&numeric),mask.to_string(),
   self.profile_name.clone(),self.scroll.clone(),self.event_line.clone(),self.event_text.clone()];
  fields.extend(self.dpi.iter().cloned());
  for a in &self.draft.buttons{fields.push(a.action.to_string());fields.push(a.parameter.clone());}
  for m in &self.draft.macros{fields.push(m.name.clone());fields.push(m.text.clone());}
  let mut bytes=MAGIC.to_vec();
  for (i,f) in fields.iter().enumerate(){
   if (i!=1&&f.len()>TEXT_LIMIT)||f.len()>LIMIT||bytes.len()+4+f.len()>LIMIT{return Err("Tray recovery is too large".into());}
   bytes.extend_from_slice(&(f.len() as u32).to_le_bytes());bytes.extend_from_slice(f.as_bytes());
  }
  Ok(bytes)
 }
 fn decode(bytes:&[u8])->Result<Self,String>{
  if bytes.len()>LIMIT || !bytes.starts_with(MAGIC){return Err("Invalid tray recovery header".into());}
  let mut rest=&bytes[MAGIC.len()..];let mut index=0;
  let mut take=||->Result<String,String>{
   let len=u32::from_le_bytes(rest.get(..4).ok_or("Truncated tray recovery")?.try_into().unwrap()) as usize;
   if index!=1&&len>TEXT_LIMIT{return Err("Tray recovery field too large".into());}
   index+=1;
   if len>rest.len().saturating_sub(4){return Err("Truncated tray recovery field".into());}
   let value=rest.get(4..4+len).ok_or("Truncated tray recovery field")?;
   rest=&rest[4+len..];String::from_utf8(value.to_vec()).map_err(|_|"Invalid tray recovery text".into())
  };
  let resume=Resume::decode(&take()?).ok_or("Invalid tray recovery view")?;
  let base=take()?;let mut draft=profiles::decode_draft(&take()?)?;
  let mask=take()?.parse::<u8>().ok().filter(|v|*v<64).ok_or("Invalid DPI flags")?;
  for (i,d) in draft.dpi.iter_mut().enumerate(){d.enabled=mask&(1<<i)!=0;}
  let profile_name=take()?;let scroll=take()?;let event_line=take()?;let event_text=take()?;
  let mut dpi:[String;6]=Default::default();for d in &mut dpi{*d=take()?;}
  for b in &mut draft.buttons{
   let action=take()?.parse::<usize>().map_err(|_|"Invalid button action")?;
   if buttons::name(action).is_none(){return Err("Unknown button action in recovery".into());}
   b.action=action;b.parameter=take()?;
  }
  for m in &mut draft.macros{m.name=take()?;m.text=take()?;}
  if !rest.is_empty(){return Err("Unexpected tray recovery data".into());}
  Ok(Self{resume,base,draft,dpi,scroll,event_line,event_text,profile_name})
 }
 pub fn write(&self,directory:&Path)->Result<(),String>{
  let data=self.encode()?;let file=path(directory);
  // Never overwrite an unresolved earlier recovery. A failed handoff may
  // remove only its own successfully-created journal.
  let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&file).map_err(|e|format!("Unable to create tray recovery: {e}"))?;
  let result=f.write_all(&data).and_then(|_|f.sync_all());drop(f);
  if let Err(e)=result{let _=std::fs::remove_file(&file);return Err(format!("Unable to write tray recovery: {e}"));}
  Ok(())
 }
 pub fn read(directory:&Path)->Result<Option<Self>,String>{
  let f=match std::fs::File::open(path(directory)){Ok(f)=>f,Err(e)if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())};
  let mut bytes=Vec::new();f.take((LIMIT+1)as u64).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
  Self::decode(&bytes).map(Some)
 }
 pub fn restore(self,s:&mut State)->Result<(Resume,String),String>{
  s.store.as_ref().ok_or("Profile storage unavailable")?.verify_unchanged()?;
  if profiles::encode_bank(&s.bank)?!=self.base || self.resume.profile_slot>=s.bank.profiles.len(){
   return Err("Saved profiles changed; tray recovery file preserved without applying it".into());
  }
  let r=self.resume;
  s.button=r.button;s.macro_slot=r.macro_slot;s.profile_slot=r.profile_slot;
  s.draft=self.draft;s.dpi=self.dpi;s.scroll=self.scroll;s.event_line=self.event_line;s.event_text=self.event_text;
  Ok((r,self.profile_name))
 }
}
pub fn remove(directory:&Path)->Result<(),String>{
 std::fs::remove_file(path(directory)).map_err(|e|format!("Unable to remove tray recovery: {e}"))
}
#[cfg(test)]mod tests{
 use super::*;
 fn scratch()->PathBuf{
  let id=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
  let p=std::env::temp_dir().join(format!("pegasus-recovery-{}-{id}",std::process::id()));
  std::fs::create_dir(&p).unwrap();p
 }
 fn place()->Placement{Placement{left:0,top:0,right:1200,bottom:850,maximized:true}}
 #[test]fn dirty_and_invalid_editor_state_roundtrips_without_saving_profile(){
  let p=scratch();let mut s=State::open(p.clone());s.save().unwrap();
  let saved=std::fs::read(p.join("PegasusControl.modern.profiles.txt")).unwrap();
  s.draft.rate=500;s.dpi[0]="x".into();s.scroll="".into();
  for d in &mut s.draft.dpi{d.enabled=false;}
  s.draft.buttons[0].parameter="invalid 😀".into();
  s.draft.macros[2].name="".into();s.draft.macros[2].text="PRESS A\n".into();
  s.macro_slot=2;s.event_line="abc".into();s.event_text="PRESS B".into();
  let r=Recovery::capture(&s,1,4,"unsaved name",place()).unwrap();
  r.write(&p).unwrap();assert!(r.write(&p).is_err());
  assert_eq!(std::fs::read(p.join("PegasusControl.modern.profiles.txt")).unwrap(),saved);
  let mut reopened=State::open(p.clone());let (resume,name)=Recovery::read(&p).unwrap().unwrap().restore(&mut reopened).unwrap();
  assert_eq!(name,"unsaved name");assert_eq!(resume.page,4);assert_eq!(reopened.draft,s.draft);
  assert_eq!(reopened.dpi,s.dpi);assert_eq!(reopened.scroll,s.scroll);assert_eq!(reopened.event_line,s.event_line);assert_eq!(reopened.event_text,s.event_text);
  assert!(reopened.dirty());assert!(reopened.collect().is_err());remove(&p).unwrap();assert!(!pending(&p));
  std::fs::remove_dir_all(p).unwrap();
 }
 #[test]fn valid_unsaved_polling_rate_remains_dirty_and_reload_restores_saved(){
  let p=scratch();let mut s=State::open(p.clone());s.save().unwrap();s.draft.rate=500;
  let r=Recovery::capture(&s,0,0,"Default",place()).unwrap();r.write(&p).unwrap();
  let mut reopened=State::open(p.clone());Recovery::read(&p).unwrap().unwrap().restore(&mut reopened).unwrap();
  assert_eq!(reopened.collect().unwrap().rate,500);assert_eq!(reopened.bank.active().draft.rate,1000);
  reopened.reload().unwrap();assert_eq!(reopened.draft.rate,1000);
  std::fs::remove_dir_all(p).unwrap();
 }
 #[test]fn changed_profile_and_corrupt_file_are_never_consumed(){
  let p=scratch();let mut s=State::open(p.clone());s.save().unwrap();s.draft.rate=500;
  Recovery::capture(&s,0,0,"Default",place()).unwrap().write(&p).unwrap();
  s.draft.rate=250;s.save().unwrap();
  assert!(Recovery::read(&p).unwrap().unwrap().restore(&mut s).is_err());
  assert!(pending(&p));assert_eq!(s.draft.rate,250);
  std::fs::write(path(&p),b"bad").unwrap();assert!(Recovery::read(&p).is_err());
  std::fs::remove_dir_all(p).unwrap();
 }
}
