//! Portable local profiles; no transport or HID access.
use crate::{settings::{Draft,COLOURS,EFFECT_ORDER},buttons as bindings,macros};
use std::path::{Path,PathBuf};
pub fn encode_draft(d:&Draft)->String{
 let mut values=vec![d.rate.to_string(),d.lod.to_string(),d.sleep.to_string(),d.scroll.to_string(),(d.motion_sync as u8).to_string(),(d.move_off as u8).to_string(),d.active_dpi.to_string(),(d.effect as u8).to_string(),(COLOURS.iter().position(|c|*c==d.static_colour).unwrap()).to_string(),(COLOURS.iter().position(|c|*c==d.breathing_colour).unwrap()).to_string(),d.brightness[5].to_string(),d.speed[5].to_string()];
 for stage in &d.dpi{values.push((stage.enabled as u8).to_string());values.push(stage.dpi.to_string());}
 for v in d.brightness.into_iter().chain(d.speed){values.push(v.to_string());}
 for b in &d.buttons{values.push(b.action.to_string());values.push(if b.parameter.is_empty(){"-".to_string()}else{b.parameter.as_bytes().iter().map(|x|format!("{x:02x}")).collect::<Vec<_>>().join("")});}
 for m in &d.macros{values.push(hex_text(&m.name));values.push(hex_text(&m.text));}
 format!("PEGASUS-DRAFT-4\n{}\n",values.join(" "))
}
fn hex_text(s:&str)->String{if s.is_empty(){"-".into()}else{s.as_bytes().iter().map(|x|format!("{x:02x}")).collect::<Vec<_>>().join("")}}
fn unhex_text(token:&str,limit:usize)->Result<String,String>{
 if token=="-"{return Ok(String::new());}
 if token.len()>limit*2||token.len()%2!=0||!token.bytes().all(|x|x.is_ascii_hexdigit()){return Err("Invalid profile text".into());}
 let bytes=(0..token.len()).step_by(2).map(|j|u8::from_str_radix(&token[j..j+2],16)).collect::<Result<Vec<_>,_>>().map_err(|_|"Invalid profile text")?;
 String::from_utf8(bytes).map_err(|_|"Invalid UTF-8".into())
}
pub fn save_at(path:&std::path::Path,d:&Draft)->Result<(),String>{
 use std::io::Write;
 validate_draft(d)?;
 let encoded=encode_draft(d);
 let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
 let mut temp=path.to_path_buf();
 temp.set_extension(format!("tmp-{}-{nonce}",std::process::id()));
 let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|e.to_string())?;
 let result=file.write_all(encoded.as_bytes()).and_then(|_|file.sync_all());
 drop(file);
 let result=result.and_then(|_|std::fs::rename(&temp,path));
 if result.is_err(){let _=std::fs::remove_file(&temp);}
 result.map_err(|e|e.to_string())
}
pub fn load_at(path:&std::path::Path)->Result<Option<Draft>,String>{
 use std::io::Read;
 let file=match std::fs::File::open(path){
  Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())
 };
 let mut data=String::new();
 file.take(65537).read_to_string(&mut data).map_err(|e|e.to_string())?;
 if data.len()>65536{return Err("Profile exceeds maximum supported size".into());}
 decode_draft(&data).map(Some)
}
pub fn decode_draft(data:&str)->Result<Draft,String>{
 let mut t=data.split_whitespace();let version=match t.next(){Some("PEGASUS-DRAFT-1")=>1,Some("PEGASUS-DRAFT-2")=>2,Some("PEGASUS-DRAFT-3")=>3,Some("PEGASUS-DRAFT-4")=>4,_=>return Err("Unknown draft format".into())};
 let parts:Vec<_>=t.collect();let n=if version==1{24}else{44};
 if parts.len()!=n+(if version>=3{6}else{0})+(if version==4{2*macros::LIBRARY_SIZE}else{0}){return Err("Invalid draft length".into());}
 let v:Vec<u16>=parts[..n].iter().map(|s|s.parse::<u16>()).collect::<Result<_,_>>().map_err(|_|"Invalid draft numbers")?;
 if v.len()!=(if version==1{24}else{44})||v[1]>2||v[2]>9||v[3]>20||v[4]>1||v[5]>1||v[6]>5||!(1..=10).contains(&v[7])||v[8]>6||v[9]>6||v[10]>3||v[11]>5{return Err("Invalid draft fields".into());}
 let mut d=Draft::default();d.rate=v[0];d.lod=v[1] as u8;d.sleep=v[2] as u8;d.scroll=v[3] as u8;d.motion_sync=v[4]!=0;d.move_off=v[5]!=0;d.active_dpi=v[6] as u8;d.effect=EFFECT_ORDER[v[7] as usize-1];d.static_colour=COLOURS[v[8] as usize];d.breathing_colour=COLOURS[v[9] as usize];d.brightness[5]=v[10] as u8;d.speed[5]=v[11] as u8;
 for i in 0..6{if v[12+2*i]>1{return Err("Invalid stage flag".into());}d.dpi[i].enabled=v[12+2*i]!=0;d.dpi[i].dpi=v[13+2*i];}
 if version>=2{
 for i in 0..10{if !(1..=3).contains(&v[24+i])||!(1..=5).contains(&v[34+i]){return Err("Invalid lighting parameter".into());}d.brightness[i]=v[24+i] as u8;d.speed[i]=v[34+i] as u8;}
 if d.brightness[5] as u16!=v[10]||d.speed[5] as u16!=v[11]{return Err("Inconsistent Wave parameters".into());}
 }
 if version>=3{
 for i in 0..3{
 let action:usize=parts[44+i*2].parse().map_err(|_|"Invalid button action")?;
 let token=parts[45+i*2];let parameter=if token=="-"{String::new()}else{
 if token.len()>320||token.len()%2!=0||!token.bytes().all(|x|x.is_ascii_hexdigit()){return Err("Invalid button parameter".into());}
 let bytes=(0..token.len()).step_by(2).map(|j|u8::from_str_radix(&token[j..j+2],16)).collect::<Result<Vec<_>,_>>().map_err(|_|"Invalid button parameter")?;
 String::from_utf8(bytes).map_err(|_|"Invalid button parameter")?};
 if parameter.contains('\0')||parameter.encode_utf16().count()>40{return Err("Invalid button parameter length".into());}
 d.buttons[i]=bindings::Assignment{action,parameter};
 }
 if version==3&&d.buttons.iter().any(|b|bindings::uses_macro_slot(b.action)){return Err("Legacy draft cannot contain macro bindings".into());}
 }
 if version==4{
 for i in 0..macros::LIBRARY_SIZE{
 let name=unhex_text(parts[50+2*i],160)?;
 let text=unhex_text(parts[51+2*i],macros::MAX_TEXT)?;
 if text.replace("\n","\r\n").encode_utf16().count()>2048{return Err("Macro text too long for editor".into());}
 d.macros[i]=macros::Definition{name,text};d.macros[i].validate()?;
 }
 }
 bindings::macro_records(&d.buttons,&d.macros)?;
 d.validate()?;Ok(d)
}

pub const MAX_PROFILES:usize=16;
const MAX_DRAFT:usize=65536;
const MAX_BANK:usize=MAX_PROFILES*(MAX_DRAFT*2+512)+128;

#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Profile{pub name:String,pub draft:Draft}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Bank{pub active:usize,pub profiles:Vec<Profile>}
impl Bank{
 pub fn single(draft:Draft)->Self{Self{active:0,profiles:vec![Profile{name:"Default".into(),draft}]}}
 pub fn active(&self)->&Profile{&self.profiles[self.active]}
 pub fn update(&mut self,draft:Draft)->Result<(),String>{
  validate_draft(&draft)?;self.profiles[self.active].draft=draft;Ok(())
 }
 fn name_for(&self,name:&str,except:Option<usize>)->Result<String,String>{
  let name=name.trim();
  if name.is_empty()||name.encode_utf16().count()>40||name.chars().any(char::is_control){return Err("Profile name must be 1–40 characters without control characters.".into());}
  if self.profiles.iter().enumerate().any(|(i,p)|Some(i)!=except&&p.name.to_lowercase()==name.to_lowercase()){return Err("A profile with that name already exists.".into());}
  Ok(name.into())
 }
 pub fn add(&mut self,name:&str,draft:Draft)->Result<(),String>{
  if self.profiles.len()>=MAX_PROFILES{return Err("Maximum 16 named profiles.".into());}
  let name=self.name_for(name,None)?;validate_draft(&draft)?;
  self.profiles.push(Profile{name,draft});self.active=self.profiles.len()-1;Ok(())
 }
 pub fn select(&mut self,index:usize)->Result<(),String>{
  if index>=self.profiles.len(){return Err("Select an existing profile.".into());}self.active=index;Ok(())
 }
 pub fn rename(&mut self,index:usize,name:&str)->Result<(),String>{
  if index>=self.profiles.len(){return Err("Select an existing profile.".into());}
  let name=self.name_for(name,Some(index))?;self.profiles[index].name=name;Ok(())
 }
 pub fn delete(&mut self,index:usize)->Result<(),String>{
  if index>=self.profiles.len(){return Err("Select an existing profile.".into());}
  if index==self.active{return Err("Switch to a different profile before deleting the active one.".into());}
  self.profiles.remove(index);if index<self.active{self.active-=1;}Ok(())
 }
 pub fn validate(&self)->Result<(),String>{
  if self.profiles.is_empty()||self.profiles.len()>MAX_PROFILES||self.active>=self.profiles.len(){return Err("Invalid profile count or active selection.".into());}
  for (i,p) in self.profiles.iter().enumerate(){
   if self.name_for(&p.name,Some(i))?!=p.name{return Err("Invalid profile name spacing.".into());}
   validate_draft(&p.draft)?;
  }Ok(())
 }
}
fn validate_draft(d:&Draft)->Result<(),String>{
 d.validate()?;for m in &d.macros{m.validate()?;}bindings::macro_records(&d.buttons,&d.macros)?;
 let encoded=encode_draft(d);
 if encoded.len()>MAX_DRAFT{return Err("Profile exceeds maximum supported size.".into());}
 if decode_draft(&encoded)?!=*d{return Err("Profile round-trip mismatch".into());}
 Ok(())
}
pub fn encode_bank(bank:&Bank)->Result<String,String>{
 bank.validate()?;
 let mut text=format!("PEGASUS-PROFILES-1\n{} {}\n",bank.active,bank.profiles.len());
 for p in &bank.profiles{text.push_str(&format!("{} {}\n",hex_text(&p.name),hex_text(&encode_draft(&p.draft))));}
 if text.len()>MAX_BANK{return Err("Profile store exceeds maximum size.".into());}Ok(text)
}
pub fn decode_bank(text:&str)->Result<Bank,String>{
 if text.len()>MAX_BANK{return Err("Profile store exceeds maximum size.".into());}
 let mut t=text.split_whitespace();
 if t.next()!=Some("PEGASUS-PROFILES-1"){return Err("Unknown profile store version.".into());}
 let active=t.next().and_then(|s|s.parse::<usize>().ok()).ok_or("Invalid active profile.")?;
 let count=t.next().and_then(|s|s.parse::<usize>().ok()).ok_or("Invalid profile count.")?;
 if !(1..=MAX_PROFILES).contains(&count)||active>=count{return Err("Invalid active profile or count.".into());}
 let mut profiles=Vec::with_capacity(count);
 for _ in 0..count{
  let name=unhex_text(t.next().ok_or("Missing name.")?,160)?;
  let text=unhex_text(t.next().ok_or("Missing draft.")?,MAX_DRAFT)?;
  profiles.push(Profile{name,draft:decode_draft(&text)?});
 }
 if t.next().is_some(){return Err("Unexpected profile data.".into());}
 let bank=Bank{active,profiles};bank.validate()?;Ok(bank)
}
fn read_bounded(path:&Path,max:usize)->Result<Option<Vec<u8>>,String>{
 use std::io::Read;
 let f=match std::fs::File::open(path){Ok(f)=>f,Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e.to_string())};
 let mut bytes=Vec::new();f.take((max+1) as u64).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
 if bytes.len()>max{return Err("Profile file exceeds maximum size.".into());}Ok(Some(bytes))
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]pub enum Origin{Bank,Legacy,Defaults}
/// Snapshot of the file at startup (or last save); reject external modifications.
/// Legacy file is only read for migration and is never rewritten by this store.
pub struct Store{path:PathBuf,expected:Option<Vec<u8>>}
impl Store{
 pub fn open(path:PathBuf,legacy:&Path)->Result<(Self,Bank,Origin),String>{
  let expected=read_bounded(&path,MAX_BANK)?;
  let (bank,origin)=match expected.as_ref(){
   Some(raw)=>(decode_bank(std::str::from_utf8(raw).map_err(|_|"Invalid profile store UTF-8.")?)?,Origin::Bank),
   None=>match load_at(legacy)?{Some(d)=>(Bank::single(d),Origin::Legacy),None=>(Bank::single(Draft::default()),Origin::Defaults)}
  };
  Ok((Self{path,expected},bank,origin))
 }
 pub fn verify_unchanged(&self)->Result<(),String>{
  if read_bounded(&self.path,MAX_BANK)?!=self.expected{return Err("Profile store changed outside Pegasus Control. Restart to reload it; nothing was overwritten.".into());}Ok(())
 }
 pub fn save(&mut self,bank:&Bank)->Result<(),String>{
  self.verify_unchanged()?;
  let text=encode_bank(bank)?;
  if decode_bank(&text)?!=*bank{return Err("Profile store round-trip mismatch.".into());}
  if self.expected.as_deref()==Some(text.as_bytes()){return Ok(());}
  use std::io::Write;
  let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
  let mut temp=self.path.clone();temp.set_extension(format!("tmp-{}-{nonce}",std::process::id()));
  let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|e.to_string())?;
  let written=f.write_all(text.as_bytes()).and_then(|_|f.sync_all());drop(f);
  let result=written.map_err(|e|e.to_string()).and_then(|_|self.verify_unchanged()).and_then(|_|std::fs::rename(&temp,&self.path).map_err(|e|e.to_string()));
  if result.is_err(){let _=std::fs::remove_file(&temp);}else{self.expected=Some(text.into_bytes());}
  result
 }
}
/// A standalone portable draft, compatible with prior versions. Refuse to
/// overwrite ANY existing file, including the store or the original legacy file.
pub fn export_new(path:&Path,draft:&Draft)->Result<(),String>{
 use std::io::Write;
 validate_draft(draft)?;
 let encoded=encode_draft(draft);
 let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|format!("Choose a new export filename: {e}"))?;
 let result=f.write_all(encoded.as_bytes()).and_then(|_|f.sync_all());
 drop(f);if result.is_err(){let _=std::fs::remove_file(path);}
 result.map_err(|e|e.to_string())
}
pub fn import(path:&Path)->Result<Draft,String>{load_at(path)?.ok_or("Profile file does not exist.".into())}

#[cfg(test)]mod bank_tests{
 use super::*;
 fn scratch()->PathBuf{
  let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
  let p=std::env::temp_dir().join(format!("pegasus-bank-{}-{nonce}",std::process::id()));
  std::fs::create_dir(&p).unwrap();p
 }
 #[test]fn named_profiles_round_trip_and_isolation(){
  let mut bank=Bank::single(Draft::default());let mut d=Draft::default();d.rate=500;
  d.macros[2]=macros::Definition{name:"Test".into(),text:"PRESS A\nRELEASE A".into()};
  bank.add("Gaming 🐭",d.clone()).unwrap();
  assert_eq!(bank.active().draft,d);assert_eq!(bank.profiles[0].draft,Draft::default());
  bank.select(0).unwrap();bank.rename(1,"Gaming 2").unwrap();
  assert_eq!(decode_bank(&encode_bank(&bank).unwrap()).unwrap(),bank);
 }
 #[test]fn name_and_count_guards(){
  let mut b=Bank::single(Draft::default());
  for name in ["","   ","DEFAULT","Bad\nName"]{assert!(b.add(name,Draft::default()).is_err());}
  assert!(b.add(&"😀".repeat(21),Draft::default()).is_err());
  for i in 1..MAX_PROFILES{b.add(&format!("P{i}"),Draft::default()).unwrap();}
  assert!(b.add("Overflow",Draft::default()).is_err());assert!(b.rename(1,"Default").is_err());
 }
 #[test]fn active_removal_and_invalid_draft(){
  let mut b=Bank::single(Draft::default());b.add("Second",Draft::default()).unwrap();
  assert!(b.delete(1).is_err());b.delete(0).unwrap();assert_eq!(b.active,0);assert_eq!(b.active().name,"Second");
  let mut invalid=Draft::default();invalid.dpi[0].dpi=51;
  assert!(b.update(invalid).is_err());assert_eq!(b.active().draft,Draft::default());
  assert!(b.select(7).is_err());
 }
 #[test]fn migration_legacy_untouched_and_restart(){
  let root=scratch();let legacy=root.join("draft.txt");let path=root.join("profiles.txt");
  let mut d=Draft::default();d.sleep=7;save_at(&legacy,&d).unwrap();let old=std::fs::read(&legacy).unwrap();
  let (mut s,mut b,origin)=Store::open(path.clone(),&legacy).unwrap();
  assert_eq!(origin,Origin::Legacy);assert_eq!(b.active().draft,d);assert!(!path.exists());
  b.add("New",Draft::default()).unwrap();s.save(&b).unwrap();
  assert_eq!(std::fs::read(&legacy).unwrap(),old);
  let (_,restored,origin)=Store::open(path,&legacy).unwrap();assert_eq!(origin,Origin::Bank);assert_eq!(restored,b);
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn external_conflict_and_corrupt_store_protected(){
  let root=scratch();let legacy=root.join("draft.txt");let path=root.join("profiles.txt");
  let (mut s,mut b,origin)=Store::open(path.clone(),&legacy).unwrap();assert_eq!(origin,Origin::Defaults);
  s.save(&b).unwrap();b.add("Next",Draft::default()).unwrap();s.save(&b).unwrap();
  std::fs::write(&path,b"broken").unwrap();assert!(s.save(&b).is_err());assert!(Store::open(path.clone(),&legacy).is_err());
  assert_eq!(std::fs::read(&path).unwrap(),b"broken");
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn import_export_no_overwrite_and_legacy_versions(){
  let root=scratch();let path=root.join("export.txt");let mut d=Draft::default();d.sleep=8;
  export_new(&path,&d).unwrap();assert_eq!(import(&path).unwrap(),d);
  let old=std::fs::read(&path).unwrap();assert!(export_new(&path,&Draft::default()).is_err());assert_eq!(std::fs::read(&path).unwrap(),old);
  let oldpath=root.join("v1.txt");let v1=encode_draft(&d).split_whitespace().skip(1).take(24).collect::<Vec<_>>().join(" ");
  std::fs::write(&oldpath,format!("PEGASUS-DRAFT-1\n{v1}")).unwrap();assert_eq!(import(&oldpath).unwrap(),d);
  std::fs::write(&oldpath,"[official file]").unwrap();assert!(import(&oldpath).is_err());
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn damaged_bank_rejected(){
  let b=Bank::single(Draft::default());let t=encode_bank(&b).unwrap();
  assert!(decode_bank(&t.replace("0 1","2 1")).is_err());
  assert!(decode_bank(&(t.clone()+"junk")).is_err());
  assert!(decode_bank("PEGASUS-PROFILES-1\n0 1000\n").is_err());
  assert!(decode_bank("PEGASUS-PROFILES-2\n0 1\n").is_err());
 }
 #[test]fn invalid_bank_save_keeps_old_bytes_and_corrupt_legacy(){
  let root=scratch();let legacy=root.join("draft.txt");let path=root.join("profiles.txt");
  std::fs::write(&legacy,"bad legacy").unwrap();assert!(Store::open(path.clone(),&legacy).is_err());assert!(!path.exists());
  assert_eq!(std::fs::read_to_string(&legacy).unwrap(),"bad legacy");std::fs::remove_file(&legacy).unwrap();
  let (mut store,mut bank,_)=Store::open(path.clone(),&legacy).unwrap();store.save(&bank).unwrap();let prev=std::fs::read(&path).unwrap();
  bank.profiles[0].draft.macros[0].text="PRESS A".into();assert!(store.save(&bank).is_err());assert_eq!(std::fs::read(&path).unwrap(),prev);
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test]fn restored_profile_preserves_all_wireless_preview_bytes(){
  use crate::{protocol::Mode,settings::{self,Group,Effect}};
  let mut d=Draft::default();d.rate=500;d.effect=Effect::Static;d.dpi[0].dpi=1200;
  d.macros[0]=macros::Definition{name:"AB".into(),text:"PRESS A\nDELAY 100\nRELEASE A".into()};
  d.buttons[0]=bindings::Assignment{action:bindings::by_name("Macro").unwrap(),parameter:"1,3".into()};
  let mut bank=Bank::single(Draft::default());bank.add("Test",d.clone()).unwrap();
  let restored=decode_bank(&encode_bank(&bank).unwrap()).unwrap();
  for g in [Group::Performance,Group::Dpi,Group::Lighting,Group::Buttons]{
   let a=settings::preview(Mode::Wireless,&d,g,None).unwrap();
   let b=settings::preview(Mode::Wireless,&restored.active().draft,g,None).unwrap();
   assert_eq!(a.len(),b.len());for (a,b) in a.iter().zip(&b){assert_eq!(a.tx,b.tx);assert_eq!(a.rx,b.rx);}
  }
 }

}
