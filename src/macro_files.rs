//! Standalone local macro files. No device access, assignments, or profile writes.
use crate::{editor,macros::{self,Definition}};
use std::{collections::BTreeMap,fs::OpenOptions,io::{Read,Write},path::Path};
const MAGIC:&str="PEGASUS-MACRO-1";
const MAX_FILE:usize=16384;

fn checked(name:String,text:String)->Result<Definition,String>{
 let text=editor::normalize_lines(&text);
 if !editor::fits(&text){return Err("Macro exceeds editor capacity".into());}
 let m=Definition{name,text};
 m.validate()?;m.compiled()?;Ok(m)
}
pub fn encode(m:&Definition)->Result<String,String>{
 let m=checked(m.name.clone(),m.text.clone())?;
 Ok(format!("{MAGIC}\n{}\n{}",m.name,m.text))
}
pub fn decode(bytes:&[u8])->Result<Definition,String>{
 let text=decode_text(bytes)?;
 let text=editor::normalize_lines(text);
 let (header,rest)=text.split_once('\n').ok_or("Missing macro file header")?;
 if header!=MAGIC{return Err("Unsupported Pegasus macro file version".into());}
 let (name,events)=rest.split_once('\n').ok_or("Missing macro name or events")?;
 checked(name.into(),events.into())
}
fn decode_text(bytes:&[u8])->Result<&str,String>{
 if bytes.len()>MAX_FILE{return Err("Macro file is too large (16 KiB maximum)".into());}
 let s=std::str::from_utf8(bytes).map_err(|_|"Macro file must be UTF-8 or ASCII")?;
 let s=s.strip_prefix('\u{feff}').unwrap_or(s);
 if s.contains('\0'){return Err("Invalid NUL in macro file".into());}
 Ok(s)
}
// Captured single-loop Kreo files, with explicit key, mouse, delay and
// single-axis movement records. Timing settings are editor metadata only:
// never insert implicit delays or follow an embedded MacroFilePath.
pub fn decode_kreo(bytes:&[u8],name:&str)->Result<Definition,String>{
 let text=decode_text(bytes)?;
 let mut lines=text.lines();
 if lines.next()!=Some("[Setting]"){return Err("Unsupported Kreo macro header".into());}
 let mut fields=BTreeMap::new();
 for l in lines{
  if l.is_empty(){continue;}
  let (k,v)=l.split_once('=').ok_or("Invalid Kreo macro field")?;
  if fields.insert(k,v).is_some(){return Err(format!("Duplicate Kreo field: {k}"));}
 }
 let _ignored_path=fields.remove("MacroFilePath").ok_or("Missing Kreo macro path field")?;
 for (k,v) in [("LoopType","0"),("LoopTime","1")]{
  if fields.remove(k)!=Some(v){return Err(format!("Unsupported Kreo macro setting: {k} (only verified single-loop files)"));}
 }
 let default:u16=fields.remove("DefaultDelay").ok_or("Missing Kreo default delay")?.parse().map_err(|_|"Invalid Kreo default delay")?;
 if !(10..=3000).contains(&default)||default%10!=0{return Err("Unsupported Kreo default delay (10–3000 ms, step 10)".into());}
 if !matches!(fields.remove("DelayType"),Some("0"|"1"|"2")){return Err("Unsupported Kreo timing mode".into());}
 if !matches!(fields.remove("WriteSign"),Some("0"|"1")){return Err("Unsupported Kreo WriteSign".into());}
 let count:usize=fields.remove("Count").ok_or("Missing event count")?.parse().map_err(|_|"Invalid Kreo event count")?;
 if !(1..=66).contains(&count){return Err("Kreo macro requires 1–66 events".into());}
 let mut events=Vec::with_capacity(count);
 for i in 0..count{
  let mut number=|field:&str|->Result<u8,String>{
   let k=format!("{field}_{i}");
   fields.remove(k.as_str()).ok_or_else(||format!("Missing Kreo field {k}"))?.parse().map_err(|_|format!("Invalid byte in Kreo field {k}"))
  };
  let map=number("Map")?;let hi=number("DataH")?;let lo=number("DataL")?;
  let event=match (map,hi){
   (132,0)|(4,0)=>{
    let action=if map==132{"PRESS"}else{"RELEASE"};
    let key=editor::KEYS.iter().chain(macros::MODIFIER_KEYS.iter()).find(|k|macros::keycode(k)==Ok(lo)).ok_or_else(||format!("Unsupported Kreo key code {lo}"))?;
    format!("{action} {key}")
   },
   (129,0)|(1,0)=>{
    let action=if map==129{"MOUSEPRESS"}else{"MOUSERELEASE"};
    let button=match lo{1=>"LEFT",2=>"RIGHT",4=>"MIDDLE",8=>"FORWARD",16=>"BACKWARD",_=>return Err(format!("Unsupported Kreo mouse button code {lo}"))};
    format!("{action} {button}")
   },
   (6,_)=>{
    let units=u16::from_le_bytes([lo,hi]);
    if !(1..=300).contains(&units){return Err(format!("Kreo event {}: delay must be 10–3000 ms",i+1));}
    format!("DELAY {}",units*10)
   },
   (2,_)=>{
    let (x,y)=(lo as i8,hi as i8);
    if (x==0)==(y==0)||x==i8::MIN||y==i8::MIN{return Err(format!("Kreo event {}: movement must be one axis, 1–127 signed units",i+1));}
    format!("MOVE {x} {y}")
   },
   _=>return Err(format!("Unsupported Kreo event {} (Map={map}, DataH={hi})",i+1))
  };
  events.push(event);
 }
 if !fields.is_empty(){return Err("Unknown or extra Kreo macro fields".into());}
 checked(name.into(),events.join("\n"))
}
pub fn import(path:&Path)->Result<Definition,String>{
 let extension=path.extension().and_then(|s|s.to_str()).unwrap_or("").to_ascii_lowercase();
 if extension!="pgmacro"&&extension!="msmacro"{return Err("Select a .pgmacro or supported .MSMACRO file".into());}
 let mut bytes=Vec::new();
 std::fs::File::open(path).map_err(|e|e.to_string())?.take((MAX_FILE+1) as u64).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
 if extension=="pgmacro"{decode(&bytes)}else{
  let name=path.file_stem().and_then(|s|s.to_str()).ok_or("Invalid macro filename")?;
  decode_kreo(&bytes,name)
 }
}
pub fn export_new(path:&Path,m:&Definition)->Result<(),String>{
 if !path.extension().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("pgmacro")){return Err("Use the .pgmacro extension".into());}
 let text=encode(m)?;
 let mut f=OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|format!("Choose a new macro export filename: {e}"))?;
 let result=f.write_all(text.as_bytes()).and_then(|_|f.sync_all());drop(f);
 if result.is_err(){let _=std::fs::remove_file(path);}
 result.map_err(|e|e.to_string())
}
#[cfg(test)]mod tests{
 use super::*;
 fn sample()->Definition{Definition{name:"Chord – test".into(),text:"PRESS LCTRL\nPRESS A\nPRESS D\nRELEASE D\nDELAY 10\nRELEASE A\nRELEASE LCTRL\nDELAY 10".into()}}
 fn kreo()->String{
  let mut s=String::from("[Setting]\r\nMacroFilePath=C:/unused.MSMACRO\r\nDefaultDelay=10\r\nDelayType=0\r\nLoopType=0\r\nLoopTime=1\r\nCount=4\r\nWriteSign=1\r\n");
  for (i,(m,k)) in [(132,228),(4,228),(132,231),(4,231)].into_iter().enumerate(){s+=&format!("Map_{i}={m}\r\nDataH_{i}=0\r\nDataL_{i}={k}\r\n");}
  s
 }
 #[test]fn native_roundtrip_and_wire_bytes(){
  let m=sample();let s=encode(&m).unwrap();
  let imported=decode(s.replace('\n',"\r\n").as_bytes()).unwrap();
  assert_eq!(imported,m);assert_eq!(m.compiled().unwrap(),imported.compiled().unwrap());
  let mut d=crate::settings::Draft::default();
  d.macros[0]=imported;d.buttons[0]=crate::buttons::Assignment{action:crate::buttons::by_name("Macro").unwrap(),parameter:"1,1".into()};
  let plan=crate::settings::preview(crate::protocol::Mode::Wireless,&d,crate::settings::Group::Buttons,None).unwrap();
  let raw=include_bytes!("modifier_sessions.bin");
  assert_eq!(plan.len(),25);
  for (i,p) in plan.iter().enumerate(){assert_eq!(&p.tx,&raw[i*66..i*66+33]);assert_eq!(&p.rx,&raw[i*66+33..i*66+66]);}
 }
 #[test]fn native_mixed_event_roundtrip(){
  let m=Definition{name:"Mixed".into(),text:"MOUSEPRESS LEFT\nDELAY 200\nMOUSERELEASE LEFT\nMOVE -10 0\nPRESS RSHIFT\nPRESS X\nRELEASE X\nRELEASE RSHIFT".into()};
  assert_eq!(decode(encode(&m).unwrap().as_bytes()).unwrap(),m);
 }
 #[test]fn rejects_invalid_native_files(){
  for s in ["other\nName\nPRESS A\nRELEASE A","PEGASUS-MACRO-1\nName\nPRESS A","PEGASUS-MACRO-1\n\nPRESS A\nRELEASE A","PEGASUS-MACRO-1\nName\n","PEGASUS-MACRO-1\nName\0\nPRESS A\nRELEASE A","PEGASUS-MACRO-1\nName\nPRESS F23\nRELEASE F23"]{assert!(decode(s.as_bytes()).is_err(),"{s}");}
  assert!(decode(&vec![b'a';MAX_FILE+1]).is_err());assert!(decode(&[0xff]).is_err());
 }
 #[test]fn right_modifier_kreo_records(){
  let m=decode_kreo(kreo().as_bytes(),"RightModifiers").unwrap();
  assert_eq!(m.text,"PRESS RCTRL\nRELEASE RCTRL\nPRESS RWIN\nRELEASE RWIN");
  assert_eq!(&m.compiled().unwrap()[..12],&[132,228,0,4,228,0,132,231,0,4,231,0]);
 }
 #[test]fn kreo_rejects_unknown_or_unsafe_records(){
  let s=kreo();
  for (old,new) in [("DelayType=0","DelayType=3"),("LoopTime=1","LoopTime=2"),("LoopType=0","LoopType=1"),("Count=4","Count=67"),("Count=4","Count=3"),("Map_1=4","Map_1=132"),("Map_0=132","Map_0=129"),("DataH_0=0","DataH_0=1"),("DataL_0=228","DataL_0=230"),("DataL_3=231","DataL_3=255"),("WriteSign=1","WriteSign=2")]{
   assert!(decode_kreo(s.replace(old,new).as_bytes(),"Test").is_err(),"{old} => {new}");
  }
  assert!(decode_kreo(format!("{s}Count=4\n").as_bytes(),"Test").is_err());
  assert!(decode_kreo(format!("{s}DataH_4=0\n").as_bytes(),"Test").is_err());
 }
 #[test]fn files_are_bounded_and_never_overwritten(){
  let p=std::env::temp_dir().join(format!("pegasus-macro-{}-{}.pgmacro",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let m=sample();export_new(&p,&m).unwrap();assert_eq!(import(&p).unwrap(),m);
  let old=std::fs::read(&p).unwrap();assert!(export_new(&p,&m).is_err());assert_eq!(std::fs::read(&p).unwrap(),old);
  std::fs::write(&p,vec![b'a';MAX_FILE+1]).unwrap();assert!(import(&p).is_err());std::fs::remove_file(p).unwrap();
 }
 const A_FILE:&[u8]=include_bytes!("kreo_examples/TestA.MSMACRO");
 const CLICKS_FILE:&[u8]=include_bytes!("kreo_examples/TestClicks.MSMACRO");
 const MOVE_FILE:&[u8]=include_bytes!("kreo_examples/TestMovement.MSMACRO");
 const INTERRUPT_FILE:&[u8]=include_bytes!("kreo_examples/InterruptTest.MSMACRO");
 #[test]fn captured_kreo_delay_files(){
  let a=decode_kreo(A_FILE,"TestA").unwrap();
  assert_eq!(a.text,"PRESS A\nDELAY 100\nRELEASE A\nDELAY 100\nPRESS B\nDELAY 100\nRELEASE B");
  let m=decode_kreo(INTERRUPT_FILE,"InterruptTest").unwrap();
  assert_eq!(m.text,"PRESS LSHIFT\nDELAY 1000\nPRESS A\nDELAY 50\nRELEASE A\nDELAY 3000\nRELEASE LSHIFT\nDELAY 2360\nPRESS B\nDELAY 50\nRELEASE B");
  assert_eq!(m.compiled().unwrap()[..33],[132,225,0,6,100,0,132,4,0,6,5,0,4,4,0,6,44,1,4,225,0,6,236,0,132,5,0,6,5,0,4,5,0]);
 }
 #[test]fn captured_kreo_click_and_move_files(){
  let clicks=decode_kreo(CLICKS_FILE,"TestClicks").unwrap();
  assert_eq!(clicks.text,"MOUSEPRESS LEFT\nMOUSERELEASE LEFT\nMOUSEPRESS MIDDLE\nMOUSERELEASE MIDDLE\nMOUSEPRESS RIGHT\nMOUSERELEASE RIGHT\nMOUSEPRESS FORWARD\nMOUSERELEASE FORWARD\nMOUSEPRESS BACKWARD\nMOUSERELEASE BACKWARD");
  // No synthetic delays: vendor sometimes adds these during upload, not
  // present in this exported event list.
  assert_eq!(clicks.compiled().unwrap()[..30],[129,1,0,1,1,0,129,4,0,1,4,0,129,2,0,1,2,0,129,8,0,1,8,0,129,16,0,1,16,0]);
  let m=decode_kreo(MOVE_FILE,"TestMovement").unwrap();
  assert_eq!(m.text,"MOVE -11 0\nMOVE 22 0\nMOVE 0 -33\nMOVE 0 44\nDELAY 3000");
  assert_eq!(m.compiled().unwrap()[..15],[2,245,0,2,22,0,2,0,223,2,0,44,6,44,1]);
 }
 #[test]fn file_events_match_historical_wire_payloads(){
  // First one-slot fixture and movement slot of final three-slot fixture.
  let raw=include_bytes!("macro_sessions.bin");
  let slot=|start:usize| {
   let mut data=Vec::new();
   for pair in raw[start..].chunks_exact(66).take(10){assert_eq!(pair[3],5);data.extend_from_slice(&pair[8..28]);}
   data
  };
  let a=decode_kreo(A_FILE,"TestA").unwrap();
  assert_eq!(a.compiled().unwrap().as_slice(),slot(13*66).as_slice());
  let end=raw.len()-2*66;let movement_start=end-20*66;
  let m=decode_kreo(MOVE_FILE,"TestMovement").unwrap();
  assert_eq!(m.compiled().unwrap().as_slice(),slot(movement_start).as_slice());
  let c=decode_kreo(CLICKS_FILE,"TestClicks").unwrap();
  let captured=slot(end-30*66);
  let filtered:Vec<_>=captured[..198].chunks_exact(3).filter(|r|matches!(r[0],129|1)).flatten().copied().collect();
  assert_eq!(c.compiled().unwrap()[..filtered.len()],filtered);
  assert_eq!(filtered.len(),30);
 }
 #[test]fn extended_kreo_rejects_invalid_values(){
  for (file,old,new) in [
   (A_FILE,"DataL_1=10","DataL_1=0"),
   (A_FILE,"DataH_1=0","DataH_1=255"),
   (A_FILE,"DefaultDelay=100","DefaultDelay=15"),
   (CLICKS_FILE,"DataL_0=1","DataL_0=3"),
   (CLICKS_FILE,"DataH_0=0","DataH_0=1"),
   (CLICKS_FILE,"Map_1=1","Map_1=129"),
   (MOVE_FILE,"DataL_0=245","DataL_0=128"),
   (MOVE_FILE,"DataH_0=0","DataH_0=1"),
   (MOVE_FILE,"DataL_0=245","DataL_0=0"),
   (MOVE_FILE,"DataL_4=44","DataL_4=45"),
   (INTERRUPT_FILE,"Map_10=4","Map_10=255"),
   (INTERRUPT_FILE,"WriteSign=0","WriteSign=2"),
  ]{
   let text=std::str::from_utf8(file).unwrap().replace(old,new);
   assert!(decode_kreo(text.as_bytes(),"Bad").is_err(),"{old} => {new}");
  }
 }
 #[test]fn extended_kreo_roundtrips_native_files(){
  for (file,name) in [(A_FILE,"TestA"),(CLICKS_FILE,"TestClicks"),(MOVE_FILE,"TestMovement"),(INTERRUPT_FILE,"InterruptTest")]{
   let m=decode_kreo(file,name).unwrap();
   let roundtrip=decode(encode(&m).unwrap().as_bytes()).unwrap();
   assert_eq!(roundtrip,m);
   assert_eq!(roundtrip.compiled().unwrap(),m.compiled().unwrap());
  }
 }
}
