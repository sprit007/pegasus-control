//! Macro definitions and captured wireless macro encoder.
use crate::{protocol::{Pair,valid},fixtures};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Event { KeyDown(u8),KeyUp(u8),MouseDown(u8),MouseUp(u8),Delay(u16),Move(i8,i8) }
pub const LIBRARY_SIZE:usize=8;
pub const MAX_TEXT:usize=4096;
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Definition{pub name:String,pub text:String}
pub fn defaults()->[Definition;LIBRARY_SIZE]{std::array::from_fn(|i|Definition{name:format!("Macro {}",i+1),text:String::new()})}
impl Definition{
 pub fn validate(&self)->Result<(),String>{
  if self.name.trim().is_empty()||self.name.encode_utf16().count()>40||self.name.chars().any(char::is_control)||self.text.len()>MAX_TEXT||self.text.contains('\0'){return Err("Invalid macro name or text length".into());}
  if !self.text.trim().is_empty(){self.compiled()?;}
  Ok(())
 }
 pub fn compiled(&self)->Result<[u8;200],String>{
  if self.name.trim().is_empty()||self.name.encode_utf16().count()>40||self.name.chars().any(char::is_control){return Err("Invalid macro name".into());}
  if self.text.len()>MAX_TEXT||self.text.contains('\0'){return Err("Macro text too long or invalid".into());}
  encode(&parse(&self.text)?).map_err(|e|format!("{}: {e}",self.name))
 }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Playback{Loops(u16),Hold,Toggle}
impl Playback{
 pub fn record(self,slot:u8)->[u8;4]{
  let (flags,loops)=match self{Self::Loops(n)=>(0,n),Self::Hold=>(0x80,65535),Self::Toggle=>(0x40,65535)};
  let [lo,hi]=loops.to_le_bytes();[0x91,slot|flags,lo,hi]
 }
}
pub fn assignment(s:&str)->Result<(usize,Playback),String>{
 let (index,mode)=s.split_once(',').ok_or("Macro parameter: 1,3 (library number, loops); or 1,hold / 1,toggle")?;
 let i:usize=index.trim().parse().map_err(|_|"Invalid macro number")?;
 if !(1..=LIBRARY_SIZE).contains(&i){return Err("Macro number must be 1–8".into());}
 let play=match mode.trim().to_ascii_lowercase().as_str(){
  "hold"=>Playback::Hold,"toggle"=>Playback::Toggle,
  n=>{let loops:u16=n.parse().map_err(|_|"Use 1–100 loops, hold or toggle")?;if !(1..=100).contains(&loops){return Err("Macro loops must be 1–100".into());}Playback::Loops(loops)}
 };
 Ok((i-1,play))
}
/// Explicit left/right modifier names are macro-only. Single/Combo Key
/// encoders continue to use their original, independently verified grammar.
pub const MODIFIER_KEYS:[&str;8]=["LCTRL","LSHIFT","LALT","LWIN","RCTRL","RSHIFT","RALT","RWIN"];
pub fn keycode(name:&str)->Result<u8,String>{
 let upper=name.trim().to_ascii_uppercase();
 if let Some(i)=MODIFIER_KEYS.iter().position(|k|*k==upper){return Ok(0xe0+i as u8);}
 crate::buttons::keycode(name)
}
pub fn is_modifier(code:u8)->bool{(0xe0..=0xe7).contains(&code)}
pub fn has_modifiers(data:&[u8;200])->bool{
 data[..198].chunks_exact(3).any(|e|matches!(e[0],0x84|4)&&is_modifier(e[1]))
}
pub fn has_mouse_buttons(data:&[u8;200])->bool{
 data[..198].chunks_exact(3).any(|e|matches!(e[0],0x81|1))
}
pub fn parse(text:&str)->Result<Vec<Event>,String>{
 let mut out=Vec::new();
 for (i,line) in text.lines().enumerate(){
  let words:Vec<_>=line.split_whitespace().collect();if words.is_empty(){continue;}
  let result=(||->Result<Event,String>{
   let key=|s:&str|keycode(s);
   let mouse=|s:&str|->Result<u8,String>{match s.to_ascii_uppercase().as_str(){"LEFT"=>Ok(1),"RIGHT"=>Ok(2),"MIDDLE"=>Ok(4),"FORWARD"=>Ok(8),"BACK"|"BACKWARD"=>Ok(16),_=>Err("Invalid mouse button".into())}};
   match (words[0].to_ascii_uppercase().as_str(),words.as_slice()){
    ("PRESS",[_,s])=>Ok(Event::KeyDown(key(s)?)),
    ("RELEASE",[_,s])=>Ok(Event::KeyUp(key(s)?)),
    ("MOUSEPRESS",[_,s])=>Ok(Event::MouseDown(mouse(s)?)),
    ("MOUSERELEASE",[_,s])=>Ok(Event::MouseUp(mouse(s)?)),
    ("DELAY",[_,s])=>Ok(Event::Delay(s.parse().map_err(|_|"Invalid delay")?)),
    ("MOVE",[_,x,y])=>Ok(Event::Move(x.parse().map_err(|_|"Invalid X")?,y.parse().map_err(|_|"Invalid Y")?)),
    _=>Err("Use PRESS, RELEASE, MOUSEPRESS, MOUSERELEASE, DELAY or MOVE".into())
   }
  })().map_err(|e|format!("Line {}: {e}",i+1))?;
  out.push(result);if out.len()>66{return Err("Maximum 66 events".into());}
 }
 Ok(out)
}
pub fn encode(events:&[Event])->Result<[u8;200],String>{
    if events.is_empty()||events.len()>66{return Err("1..66 events required".into());}
    let mut out=[0u8;200];let mut keys=[false;256];let mut mouse=[false;32];
    for (i,e) in events.iter().enumerate(){
        let code=match *e {
            Event::KeyDown(k)|Event::KeyUp(k)=>{
                let down=matches!(e,Event::KeyDown(_));
                if k==0||keys[k as usize]==down{return Err("Unbalanced key event".into());}
                // The captured receiver keyboard report has six ordinary key slots;
                // modifiers are separate bits. Refuse rollover rather than drop keys.
                if down&&!is_modifier(k)&&keys.iter().enumerate().filter(|(i,v)|**v&&!is_modifier(*i as u8)).count()>=6{
                    return Err("Maximum six simultaneous ordinary macro keys".into());
                }
                keys[k as usize]=down;[if down{0x84}else{4},k,0]
            }
            Event::MouseDown(k)|Event::MouseUp(k)=>{
                let down=matches!(e,Event::MouseDown(_));
                if !matches!(k,1|2|4|8|16)||mouse[k as usize]==down{return Err("Unbalanced mouse event".into());}
                mouse[k as usize]=down;[if down{0x81}else{1},k,0]
            }
            Event::Delay(ms)=>{if !(10..=3000).contains(&ms)||ms%10!=0{return Err("Delay 10..3000 ms, step 10".into());}let v=(ms/10).to_le_bytes();[6,v[0],v[1]]}
            Event::Move(x,y)=>{if (x==0)==(y==0)||x==i8::MIN||y==i8::MIN{return Err("Move one axis, 1..127 units".into());}[2,x as u8,y as u8]}
        };
        out[i*3..i*3+3].copy_from_slice(&code);
    }
    if keys.contains(&true)||mouse.contains(&true){return Err("All keys/buttons must be released".into());}
    Ok(out)
}
/// Wireless macro report templates; wired macro acknowledgements not yet tested.
pub fn preview(slots:&[[u8;200]])->Result<Vec<Pair>,String>{
    if !(1..=3).contains(&slots.len()){return Err("One to three captured macro slots".into());}
    let mut result=Vec::new();
    for (slot,data) in slots.iter().enumerate(){
        for i in 0..10{
            let mut p=fixtures::MACRO[slot*10+i];
            p.tx[8..28].copy_from_slice(&data[i*20..i*20+20]);p.rx[8..28].copy_from_slice(&data[i*20..i*20+20]);
            if !valid(&p.tx)||!valid(&p.rx){return Err("Macro packet mismatch".into());}result.push(p);
        }
    }
    result.push(fixtures::MACRO[30]);Ok(result)
}
#[cfg(test)]mod tests{use super::*;#[test]fn macro_test(){
    let data=encode(&[Event::KeyDown(4),Event::Delay(100),Event::KeyUp(4)]).unwrap();
    assert_eq!(&data[..9],&[0x84,4,0,6,10,0,4,4,0]);
    assert!(encode(&[Event::KeyDown(4)]).is_err());assert_eq!(preview(&[data]).unwrap().len(),11);
}}

#[cfg(test)]
mod captured_tests {
 use super::*;
 use crate::{buttons::{self,Assignment},settings::{self,Draft,Group},protocol::{self,Mode,Link,Report}};
 const A:&str="PRESS A\nDELAY 100\nRELEASE A\nDELAY 100\nPRESS B\nDELAY 100\nRELEASE B";
 const B:&str="PRESS C\nDELAY 200\nRELEASE C\nDELAY 200\nPRESS D\nDELAY 200\nRELEASE D";
 const CLICKS:&str="MOUSEPRESS LEFT\nMOUSERELEASE LEFT\nMOUSEPRESS MIDDLE\nMOUSERELEASE MIDDLE\nDELAY 10\nMOUSEPRESS RIGHT\nMOUSERELEASE RIGHT\nMOUSEPRESS FORWARD\nMOUSERELEASE FORWARD\nDELAY 10\nMOUSEPRESS BACKWARD\nMOUSERELEASE BACKWARD\nDELAY 10";
 const MOVE:&str="MOVE -11 0\nMOVE 22 0\nMOVE 0 -33\nMOVE 0 44\nDELAY 3000";
 #[test]fn eight_complete_macro_transactions_match_captures(){
  // Capture order: 5 single, 2 double, 1 triple. Assign arbitrary local library entries,
  // deliberately not in physical order, to verify deterministic hardware slot allocation.
  let cases:Vec<(Vec<&str>,Vec<&str>)>=vec![
   (vec![A],vec!["1"]),(vec![A],vec!["3"]),(vec![A],vec!["hold"]),(vec![A],vec!["toggle"]),(vec![B],vec!["1"]),
   (vec![A,B],vec!["1","1"]),(vec![B,A],vec!["1","1"]),(vec![CLICKS,MOVE,A],vec!["1","1","1"])
  ];
  let expected=include_bytes!("macro_sessions.bin");let mut offset=0;
  for (texts,modes) in cases{
   let mut d=Draft::default();
   for (i,(text,mode)) in texts.iter().zip(modes.iter()).enumerate(){
    let lib=[7usize,2,5][i];d.macros[lib].text=(*text).into();
    d.buttons[i]=Assignment{action:buttons::by_name("Macro").unwrap(),parameter:format!("{},{}",lib+1,mode)};
   }
   let plan=settings::preview(Mode::Wireless,&d,Group::Buttons,None).unwrap();
   assert_eq!(plan.len(),15+10*texts.len());assert!(plan.iter().all(|p|matches!(p.tx[3],3|5|0x40|0x46)));
   for pair in &plan{for packet in [&pair.tx,&pair.rx]{assert_eq!(&packet[..],&expected[offset..offset+33]);offset+=33;}}
   assert!(settings::preview(Mode::Wired,&d,Group::Buttons,None).is_err());
  }
  assert_eq!(offset,expected.len());
 }
 #[test]fn invalid_macro_refused_before_writes(){
  struct NoWrite;impl Link for NoWrite{
   fn write(&mut self,_:&Report)->Result<(),String>{panic!("no hardware report may be sent")}
   fn read(&mut self,_:i32)->Result<Option<Report>,String>{panic!("no hardware read may be attempted")}
  }
  let mut d=Draft::default();d.buttons[0]=Assignment{action:buttons::by_name("Macro").unwrap(),parameter:"1,3".into()};
  for text in ["","PRESS A","RELEASE A","DELAY 0","MOVE 1 1","MOUSEPRESS LEFT","PRESS A\nPRESS A\nRELEASE A"]{
   d.macros[0].text=text.into();
   assert!(settings::apply_draft(&mut NoWrite,Mode::Wireless,&d,Group::Buttons,|_|{}).is_err());
  }
  d.macros[0].text=A.into();
  assert!(settings::apply_draft(&mut NoWrite,Mode::Wired,&d,Group::Buttons,|_|{}).is_err());
  for param in ["0,1","9,1","1,0","1,101","1,invalid","1","1,2,3"]{assert!(assignment(param).is_err());}
 }
 #[test]fn macro_reuse_and_scope(){
  let mut d=Draft::default();d.macros[0].text=A.into();
  let a=Assignment{action:buttons::by_name("Macro").unwrap(),parameter:"1,3".into()};
  d.buttons[0]=a.clone();d.buttons[2]=a;
  let (records,slots)=buttons::macro_records(&d.buttons,&d.macros).unwrap();
  assert_eq!(records[0],[0x84,0,0,0]);assert_eq!(records[1],[0x91,0,3,0]);assert_eq!(records[2],[0x91,1,3,0]);assert_eq!(slots[0],slots[1]);
  for g in [Group::Performance,Group::Dpi,Group::Lighting]{assert!(settings::preview(Mode::Wireless,&d,g,None).unwrap().iter().all(|p|!matches!(p.tx[3],3|5)));}
  // Replacing macro assignments never sends stale library content.
  d.buttons=buttons::defaults();let plan=settings::preview(Mode::Wireless,&d,Group::Buttons,None).unwrap();
  assert_eq!(plan.len(),14);assert!(plan.iter().all(|p|p.tx[3]!=5));
  assert!(plan.iter().all(|p|protocol::valid(&p.tx)&&protocol::valid(&p.rx)));
 }
}

#[cfg(test)]
mod modifier_tests{
 use super::*;
 use crate::{buttons::{self,Assignment},settings::{self,Draft,Group},protocol::Mode};
 const CHORD:&str="PRESS LCTRL\nPRESS A\nPRESS D\nRELEASE D\nDELAY 10\nRELEASE A\nRELEASE LCTRL\nDELAY 10";
 const MODS:&str="PRESS LSHIFT\nRELEASE LSHIFT\nPRESS LALT\nRELEASE LALT\nDELAY 10\nPRESS RSHIFT\nRELEASE RSHIFT\nPRESS RALT\nRELEASE RALT\nDELAY 10\nPRESS LWIN\nRELEASE LWIN\nDELAY 10";
 const RIGHT:&str="PRESS RCTRL\nRELEASE RCTRL\nPRESS RWIN\nRELEASE RWIN\nDELAY 10\nDELAY 10";
 fn draft(text:&str,mode:&str)->Draft{
  let mut d=Draft::default();d.macros[0].text=text.into();
  d.buttons[0]=Assignment{action:buttons::by_name("Macro").unwrap(),parameter:format!("1,{mode}")};d
 }
 #[test]fn three_modifier_transactions_match_capture(){
  let raw=include_bytes!("modifier_sessions.bin");let mut offset=0;
  for text in [CHORD,MODS,RIGHT]{
   let d=draft(text,"1");
   let restored=crate::profiles::decode_draft(&crate::profiles::encode_draft(&d)).unwrap();
   assert_eq!(restored.macros[0].text,text);
   let p=settings::preview(Mode::Wireless,&restored,Group::Buttons,None).unwrap();assert_eq!(p.len(),25);
   for pair in p{for bytes in [pair.tx,pair.rx]{assert_eq!(&bytes,&raw[offset..offset+33]);offset+=33;}}
  }assert_eq!(offset,raw.len());
 }
 #[test]fn captured_keyboard_states_match_event_order(){
  // Offline model of the observed boot-style report, not a firmware emulator.
  let expected=include_bytes!("modifier_playback.bin");let mut offset=0;
  for text in [CHORD,MODS,RIGHT]{
   let mut mask=0;let mut held=Vec::new();
   for event in parse(text).unwrap(){
    let (key,down)=match event{Event::KeyDown(k)=>(k,true),Event::KeyUp(k)=>(k,false),Event::Delay(_)=>continue,_=>panic!()};
    if is_modifier(key){if down{mask|=1<<(key-0xe0);}else{mask&=!(1<<(key-0xe0));}}
    else if down{held.push(key);}else{held.retain(|k|*k!=key);}
    let mut report=[0u8;8];report[0]=mask;report[2..2+held.len()].copy_from_slice(&held);
    assert_eq!(&report,&expected[offset..offset+8]);offset+=8;
   }assert_eq!(mask,0);assert!(held.is_empty());
  }
  assert_eq!(offset,expected.len());
 }
 #[test]fn modifier_grammar_does_not_extend_direct_key_mapping(){
  for (i,name) in MODIFIER_KEYS.iter().enumerate(){
   assert_eq!(keycode(name),Ok(0xe0+i as u8));
   assert!(buttons::keycode(name).is_err());
   let s=format!("PRESS {name}\nRELEASE {name}");
   assert!(has_modifiers(&encode(&parse(&s).unwrap()).unwrap()));
  }
  assert!(keycode("CTRL").is_err());assert!(keycode("F23").is_err());assert!(keycode("COPILOT").is_err());
 }
 #[test]fn modifier_balancing_rollover_and_playback_guards(){
  for text in ["PRESS LCTRL","RELEASE RWIN","PRESS LCTRL\nRELEASE RCTRL","PRESS LALT\nPRESS LALT\nRELEASE LALT","PRESS A\nPRESS B\nPRESS C\nPRESS D\nPRESS E\nPRESS F\nPRESS G\nRELEASE G\nRELEASE F\nRELEASE E\nRELEASE D\nRELEASE C\nRELEASE B\nRELEASE A"]{
   assert!(encode(&parse(text).unwrap()).is_err());
  }
  struct NoWrite;
  impl crate::protocol::Link for NoWrite{
   fn write(&mut self,_:&crate::protocol::Report)->Result<(),String>{panic!("invalid modifier mode must never write")}
   fn read(&mut self,_:i32)->Result<Option<crate::protocol::Report>,String>{panic!("invalid modifier mode must never read")}
  }
  const MIXED:&str="PRESS LSHIFT\nMOUSEPRESS LEFT\nMOUSERELEASE LEFT\nRELEASE LSHIFT";
  for mode in ["hold","toggle"]{
   assert!(settings::preview(Mode::Wireless,&draft(CHORD,mode),Group::Buttons,None).is_ok());
   for text in ["PRESS LCTRL","PRESS A\nPRESS LSHIFT\nRELEASE A",MIXED]{
    assert!(settings::preview(Mode::Wireless,&draft(text,mode),Group::Buttons,None).is_err());
    assert!(settings::apply_draft(&mut NoWrite,Mode::Wireless,&draft(text,mode),Group::Buttons,|_|{}).is_err());
   }
  }
  assert!(settings::preview(Mode::Wireless,&draft(MIXED,"1"),Group::Buttons,None).is_ok());
  assert!(settings::preview(Mode::Wireless,&draft(CHORD,"2"),Group::Buttons,None).is_ok());
  assert!(settings::preview(Mode::Wireless,&draft("PRESS A\nRELEASE A","hold"),Group::Buttons,None).is_ok());
 }
 /// Mode-only records captured independently from the physical interruption
 /// tests. Full upload uses existing verified macro templates.
 #[test]fn interruption_modes_match_captured_assignment_and_preserve_payload(){
  const TEXT:&str="PRESS LSHIFT\nDELAY 1000\nPRESS A\nDELAY 50\nRELEASE A\nDELAY 3000\nRELEASE LSHIFT\nDELAY 2360\nPRESS B\nDELAY 50\nRELEASE B";
  let evidence=include_bytes!("interrupt_modes.bin");
  let finite=settings::preview(Mode::Wireless,&draft(TEXT,"1"),Group::Buttons,None).unwrap();
  assert_eq!(finite.len(),25);assert_eq!(evidence.len(),132);
  for (i,mode) in ["hold","toggle"].into_iter().enumerate(){
   let d=draft(TEXT,mode);
   let restored=crate::profiles::decode_draft(&crate::profiles::encode_draft(&d)).unwrap();
   let plan=settings::preview(Mode::Wireless,&restored,Group::Buttons,None).unwrap();
   assert_eq!(plan.len(),25);
   for (p,f) in plan.iter().zip(&finite){
    if p.tx[3..5]==[3,2]{
     assert_eq!(p.tx.as_slice(),&evidence[i*66..i*66+33]);
     assert_eq!(p.rx.as_slice(),&evidence[i*66+33..i*66+66]);
    }else{assert_eq!(p.tx,f.tx);assert_eq!(p.rx,f.rx);}
   }
  }
 }
 #[test]fn interruptible_keyboard_modifier_variants(){
  for &key in MODIFIER_KEYS.iter(){
   let text=format!("PRESS {key}\nPRESS A\nDELAY 1000\nRELEASE A\nRELEASE {key}");
   for (mode,flag) in [("hold",0x80),("toggle",0x40)]{
    let d=draft(&text,mode);
    let (records,slots)=buttons::macro_records(&d.buttons,&d.macros).unwrap();
    assert_eq!(records[1],[0x91,flag,0xff,0xff]);
    assert_eq!(slots,vec![encode(&parse(&text).unwrap()).unwrap()]);
    assert!(settings::preview(Mode::Wireless,&d,Group::Buttons,None).is_ok());
    assert!(settings::preview(Mode::Wired,&d,Group::Buttons,None).is_err());
   }
  }
 }
 #[test]fn captured_interruption_reports_end_in_all_keys_up(){
  // These are actual host-side reports, not simulated firmware execution.
  let expected=[[2,0,0,0,0,0,0,0],[2,0,4,0,0,0,0,0],[2,0,0,0,0,0,0,0],[0;8]].concat();
  let reports=include_bytes!("interrupt_playback.bin");
  assert_eq!(&reports[..32],expected.as_slice());
  assert_eq!(&reports[32..],expected.as_slice());
 }
}
