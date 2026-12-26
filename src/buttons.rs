//! Verified group 03 action encoders. GUI order front, rear, DPI.
use crate::fixtures::BUTTON_CODES;
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Assignment{pub action:usize,pub parameter:String}
pub const ADVANCED:[&str;5]=["Single Key","Combo Key","Fire Key","Macro","Keyboard Repeat"];
pub fn actions()->Vec<&'static str>{BUTTON_CODES.iter().map(|(n,_)|*n).chain(ADVANCED).collect()}
pub fn name(i:usize)->Option<&'static str>{BUTTON_CODES.get(i).map(|(n,_)|*n).or_else(||i.checked_sub(BUTTON_CODES.len()).and_then(|n|ADVANCED.get(n).copied()))}
pub fn by_name(s:&str)->Option<usize>{actions().iter().position(|n|*n==s)}
pub fn defaults()->[Assignment;3]{["Forward","Back","DPI Switch"].map(|n|Assignment{action:by_name(n).unwrap(),parameter:String::new()})}
/// Categories are presentation-only; persisted action IDs are unchanged.
pub const CATEGORIES:[(&str,&[&str]);11]=[
 ("Disable",&["Button Off"]),
 ("Mouse",&["Left","Right","Middle","Forward","Back"]),
 ("Editing",&["Cut","Copy","Paste","Select All","Find","New","Print","Save"]),
 ("Windows",&["Switch Window","Close Window","My Computer","Run","Show Desktop","Lock PC","Boss Key"]),
 ("Browser",&["Browser Home","Browser Backward","Browser Forward","Browser Stop","Browser Refresh","Browser Search","Browser Favorite","Mail"]),
 ("Multimedia",&["Play/Pause","Stop","Previous Track","Next Track","Volume Up","Volume Down","Mute","Media Player"]),
 ("DPI",&["DPI Switch","DPI +","DPI -"]),
 ("Polling rate",&["Rate Switch","Rate +","Rate -"]),
 ("Lighting",&["LED Mode Switch"]),
 ("Advanced",&["Single Key","Combo Key","Fire Key","Keyboard Repeat"]),
 ("Macros",&["Macro"]),
];
pub fn category_position(action:usize)->Option<(usize,usize)>{
 let name=name(action)?;
 CATEGORIES.iter().enumerate().find_map(|(c,(_,items))|items.iter().position(|s|*s==name).map(|i|(c,i)))
}
pub fn category_action(c:usize,i:usize)->Option<usize>{by_name(CATEGORIES.get(c)?.1.get(i)?)}
/// Both named macros and automatic finite keyboard repetitions consume one
/// hardware macro slot per assigned button. Existing IDs are unchanged.
pub fn uses_macro_slot(action:usize)->bool{matches!(name(action),Some("Macro"|"Keyboard Repeat"))}
/// Typed automatic keyboard repetition. 20 ms pressed, then release and
/// wait for the remainder of the nominal press-to-press interval. The
/// device's existing finite-loop count, not an unverified keyboard Fire code,
/// repeats this balanced four-event payload.
pub const REPEAT_PRESS_MS:u16=20;
pub fn repeat_parameter(s:&str)->Result<(u8,u8,u16),String>{
 let parts:Vec<_>=s.split(',').map(str::trim).collect();
 if parts.len()!=3{return Err("Keyboard Repeat example: A,3,100".into());}
 let key=keycode(parts[0])?;
 let count:u8=parts[1].parse().map_err(|_|"Invalid key repeat count")?;
 let interval:u16=parts[2].parse().map_err(|_|"Invalid repeat interval")?;
 if !(1..=20).contains(&count)||!(100..=1000).contains(&interval)||interval%10!=0{
  return Err("Keyboard Repeat: 1–20 presses, 100–1000 ms interval in steps of 10".into());
 }
 Ok((key,count,interval))
}
fn repeat_macro(s:&str)->Result<([u8;200],crate::macros::Playback),String>{
 use crate::macros::{self,Event,Playback};
 let (k,count,interval)=repeat_parameter(s)?;
 let data=macros::encode(&[Event::KeyDown(k),Event::Delay(REPEAT_PRESS_MS),Event::KeyUp(k),Event::Delay(interval-REPEAT_PRESS_MS)])?;
 Ok((data,Playback::Loops(u16::from(count))))
}
/// Assign hardware slots in UI order, NOT group-03 record order.
/// Each assigned button receives its own slot even if it points to the same local macro.
pub fn macro_records(v:&[Assignment;3],library:&[crate::macros::Definition;crate::macros::LIBRARY_SIZE])->Result<([[u8;4];3],Vec<[u8;200]>),String>{
 let mut out=[[0;4];3];let mut slots=Vec::new();
 for (i,a) in v.iter().enumerate(){
   if name(a.action)==Some("Macro"){
     let (index,play)=crate::macros::assignment(&a.parameter)?;
     let data=library[index].compiled()?;
     // Receiver reports all-keys-up on interrupted Shift macros in both
     // Hold and Toggle. Keep mixed modifier + mouse-button sequences finite
     // pending interruption evidence on both USB report interfaces.
     if crate::macros::has_modifiers(&data)&&crate::macros::has_mouse_buttons(&data)&&!matches!(play,crate::macros::Playback::Loops(_)){
         return Err("Macros combining modifiers and mouse button events require Fixed loops; mixed-interface interruption is not verified.".into());
     }
     out[i]=play.record(slots.len() as u8);slots.push(data);
   }else if name(a.action)==Some("Keyboard Repeat"){
     let (data,play)=repeat_macro(&a.parameter)?;
     out[i]=play.record(slots.len() as u8);slots.push(data);
   }else{out[i]=encode(a)?;}
 }
 Ok(([out[1],out[0],out[2]],slots))
}
pub fn keycode(s:&str)->Result<u8,String>{
 let up=s.trim().to_ascii_uppercase();let b=up.as_bytes();
 if b.len()==1{let k=b[0];if k.is_ascii_uppercase(){return Ok(k-b'A'+4);}if k.is_ascii_digit(){return Ok(if k==b'0'{39}else{k-b'1'+30});}}
 if let Some(n)=up.strip_prefix('F').and_then(|s|s.parse::<u8>().ok()){if (1..=12).contains(&n){return Ok(57+n);}}
 match up.as_str(){"ENTER"=>Ok(40),"ESC"=>Ok(41),"BACKSPACE"=>Ok(42),"TAB"=>Ok(43),"SPACE"=>Ok(44),"DELETE"=>Ok(76),"HOME"=>Ok(74),"END"=>Ok(77),"PAGEUP"=>Ok(75),"PAGEDOWN"=>Ok(78),"UP"=>Ok(82),"DOWN"=>Ok(81),"LEFT"=>Ok(80),"RIGHT"=>Ok(79),_=>Err(format!("Unknown key: {s}"))}
}
pub fn encode(a:&Assignment)->Result<[u8;4],String>{
 if let Some((_,code))=BUTTON_CODES.get(a.action){return Ok(*code);}
 match name(a.action){
 Some("Single Key")=>Ok([0x90,0,keycode(&a.parameter)?,0]),
 Some("Combo Key")=>{
  let parts:Vec<_>=a.parameter.split('+').map(|s|s.trim().to_ascii_uppercase()).collect();
  if parts.len()<2||parts.len()>5{return Err("Combo example: CTRL+SHIFT+A".into());}
  let mut flags=0u8;
  for m in &parts[..parts.len()-1]{let bit=match m.as_str(){"CTRL"=>1,"SHIFT"=>2,"ALT"=>4,"WIN"=>8,_=>return Err("Use CTRL, SHIFT, ALT or WIN modifiers".into())};if flags&bit!=0{return Err("Duplicate modifier".into());}flags|=bit;}
  Ok([0x8f,flags,keycode(parts.last().unwrap())?,0])
 }
 Some("Fire Key")=>{
  let parts:Vec<_>=a.parameter.split(',').map(str::trim).collect();
  if parts.len()!=3{return Err("Fire Key example: Left,3,100".into());}
  let button=match parts[0].to_ascii_uppercase().as_str(){"LEFT"=>1,"RIGHT"=>2,"MIDDLE"=>4,_=>return Err("Use Left, Right or Middle".into())};
  let count:u8=parts[1].parse().map_err(|_|"Invalid click count")?;
  let delay:u16=parts[2].parse().map_err(|_|"Invalid delay")?;
  if !(1..=20).contains(&count)||!(100..=1000).contains(&delay)||delay%10!=0{return Err("Fire Key: 1–20 repeats, 100–1000 ms in steps of 10".into());}
  Ok([0x99,0x80|button,count,(delay/10) as u8])
 }
 Some("Macro")=>Err("Macro requires a named library entry and playback mode".into()),
 Some("Keyboard Repeat")=>Err("Keyboard Repeat requires a generated hardware macro slot".into()),
 _=>Err("Unknown button action".into())
 }
}
pub fn records(v:&[Assignment;3])->Result<[[u8;4];3],String>{Ok([encode(&v[1])?,encode(&v[0])?,encode(&v[2])?])}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn twenty_captured_mappings(){
    use crate::{settings::{self,Draft,Group},protocol::Mode};
    let cases=[
        (["Back","Forward","Middle"],["","",""],[0x85,0x00,0x00,0x00,0x84,0x00,0x00,0x00,0x83,0x00,0x00,0x00]),
        (["Cut","Copy","Paste"],["","",""],[0x8f,0x01,0x06,0x00,0x8f,0x01,0x1b,0x00,0x8f,0x01,0x19,0x00]),
        (["Select All","Find","New"],["","",""],[0x8f,0x01,0x09,0x00,0x8f,0x01,0x04,0x00,0x8f,0x01,0x11,0x00]),
        (["Print","Save","Switch Window"],["","",""],[0x8f,0x01,0x16,0x00,0x8f,0x01,0x13,0x00,0x8f,0x04,0x2b,0x00]),
        (["Close Window","My Computer","Run"],["","",""],[0x8f,0x08,0x08,0x00,0x8f,0x04,0x3d,0x00,0x8f,0x08,0x15,0x00]),
        (["Show Desktop","Lock PC","Browser Home"],["","",""],[0x8f,0x08,0x0f,0x00,0x8f,0x08,0x07,0x00,0x8e,0x01,0x23,0x02]),
        (["Browser Backward","Browser Forward","Browser Stop"],["","",""],[0x8e,0x01,0x25,0x02,0x8e,0x01,0x24,0x02,0x8e,0x01,0x26,0x02]),
        (["Browser Refresh","Browser Search","Browser Favorite"],["","",""],[0x8e,0x01,0x21,0x02,0x8e,0x01,0x27,0x02,0x8e,0x01,0x2a,0x02]),
        (["Mail","Boss Key","Play/Pause"],["","",""],[0x8f,0x08,0x10,0x00,0x8e,0x01,0x8a,0x01,0x8e,0x01,0xcd,0x00]),
        (["Stop","Previous Track","Next Track"],["","",""],[0x8e,0x01,0xb6,0x00,0x8e,0x01,0xb7,0x00,0x8e,0x01,0xb5,0x00]),
        (["Volume Up","Volume Down","Mute"],["","",""],[0x8e,0x01,0xea,0x00,0x8e,0x01,0xe9,0x00,0x8e,0x01,0xe2,0x00]),
        (["Media Player","DPI +","DPI -"],["","",""],[0x8a,0x00,0x00,0x00,0x8e,0x01,0x83,0x01,0x89,0x00,0x00,0x00]),
        (["Rate Switch","Rate +","Rate -"],["","",""],[0x97,0x00,0x00,0x00,0x97,0x01,0x00,0x00,0x98,0x00,0x00,0x00]),
        (["LED Mode Switch","Button Off","DPI Switch"],["","",""],[0x00,0x00,0x00,0x00,0x9b,0x08,0x00,0x00,0x88,0x00,0x00,0x00]),
        (["Forward","Back","DPI Switch"],["","",""],[0x84,0x00,0x00,0x00,0x85,0x00,0x00,0x00,0x88,0x00,0x00,0x00]),
        (["Single Key","Single Key","Single Key"],["A","B","F"],[0x90,0x00,0x05,0x00,0x90,0x00,0x04,0x00,0x90,0x00,0x09,0x00]),
        (["Combo Key","Combo Key","Combo Key"],["Ctrl+A","Shift+B","Alt+C"],[0x8f,0x02,0x05,0x00,0x8f,0x01,0x04,0x00,0x8f,0x04,0x06,0x00]),
        (["Combo Key","Combo Key","Combo Key"],["Ctrl+Shift+A","Ctrl+Alt+B","Ctrl+Shift+Alt+C"],[0x8f,0x05,0x05,0x00,0x8f,0x03,0x04,0x00,0x8f,0x07,0x06,0x00]),
        (["Fire Key","Fire Key","Fire Key"],["Left,3,100","Right,3,100","Middle,3,100"],[0x99,0x82,0x03,0x0a,0x99,0x81,0x03,0x0a,0x99,0x84,0x03,0x0a]),
        (["Fire Key","Fire Key","Fire Key"],["Left,5,100","Left,3,200","Left,5,200"],[0x99,0x81,0x03,0x14,0x99,0x81,0x05,0x0a,0x99,0x81,0x05,0x14]),
    ];
    for (names,params,expected) in cases{
        let mut d=Draft::default();
        d.buttons=std::array::from_fn(|i|Assignment{action:by_name(names[i]).unwrap(),parameter:params[i].into()});
        let plan=settings::preview(Mode::Wireless,&d,Group::Buttons,None).unwrap();
        assert_eq!(plan.len(),14);
        assert!(plan.iter().all(|p|matches!(p.tx[3],3|0x40|0x46)));
        let p=plan.iter().find(|p|p.tx[3]==3&&p.tx[4]==2).unwrap();
        assert_eq!(&p.tx[20..32],&expected[..]);assert_eq!(&p.rx[20..32],&expected[..]);
        assert_eq!(&p.tx[8..20],&[0x81,0,0,0,0x82,0,0,0,0x83,0,0,0]);
    }
 }
 #[test]fn categories_cover_every_action_once(){
  let mut seen=vec![0;actions().len()];
  for (c,(_,items)) in CATEGORIES.iter().enumerate(){for i in 0..items.len(){let a=category_action(c,i).unwrap();seen[a]+=1;assert_eq!(category_position(a),Some((c,i)));}}
  assert!(seen.iter().all(|n|*n==1));
 }
 #[test]fn advanced_and_invalid(){
  let a=|n:&str,p:&str|Assignment{action:by_name(n).unwrap(),parameter:p.into()};
  assert_eq!(encode(&a("Single Key","A")).unwrap(),[0x90,0,4,0]);
  assert_eq!(encode(&a("Combo Key","Ctrl+Shift+A")).unwrap(),[0x8f,3,4,0]);
  assert_eq!(encode(&a("Fire Key","Left,3,100")).unwrap(),[0x99,0x81,3,10]);
  assert!(encode(&a("Combo Key","Ctrl+Ctrl+A")).is_err());
  assert!(encode(&a("Fire Key","Left,21,100")).is_err());
  assert!(encode(&a("Single Key","NoSuchKey")).is_err());
 }
}

#[cfg(test)]
mod repeat_tests{
 use super::*;
 use crate::{editor::{self,Parameter},macros,profiles,protocol::{self,Mode,Report,Link},settings::{self,Draft,Group}};
 fn assign(name:&str,param:&str)->Assignment{Assignment{action:by_name(name).unwrap(),parameter:param.into()}}
 #[test]fn repeat_matches_explicit_macro_transaction(){
  let mut generated=Draft::default();generated.buttons[0]=assign("Keyboard Repeat","A,3,100");
  let mut manual=generated.clone();manual.macros[7].text="PRESS A\nDELAY 20\nRELEASE A\nDELAY 80".into();manual.buttons[0]=assign("Macro","8,3");
  let actual=settings::preview(Mode::Wireless,&generated,Group::Buttons,None).unwrap();
  assert_eq!(actual,settings::preview(Mode::Wireless,&manual,Group::Buttons,None).unwrap());
  assert_eq!(actual.len(),25);
  let (records,slots)=macro_records(&generated.buttons,&generated.macros).unwrap();
  assert_eq!(records,[[0x84,0,0,0],[0x91,0,3,0],[0x88,0,0,0]]);
  assert_eq!(&slots[0][..12],&[0x84,4,0,6,2,0,4,4,0,6,8,0]);assert!(slots[0][12..].iter().all(|&b|b==0));
  assert_eq!(generated.macros,macros::defaults());
  // No raw direct 0x99 keyboard encoding is exposed.
  assert!(encode(&generated.buttons[0]).is_err());
 }
 #[test]fn mixed_slot_order_and_scope(){
  let mut d=Draft::default();
  d.macros[5].text="PRESS B\nDELAY 100\nRELEASE B".into();
  d.buttons=[assign("Keyboard Repeat","A,2,100"),assign("Macro","6,1"),assign("Keyboard Repeat","C,20,1000")];
  let (records,slots)=macro_records(&d.buttons,&d.macros).unwrap();
  assert_eq!(records,[[0x91,1,1,0],[0x91,0,2,0],[0x91,2,20,0]]);
  assert_eq!(slots.len(),3);assert_eq!(slots[0][1],4);assert_eq!(slots[1][1],5);assert_eq!(slots[2][1],6);assert_eq!(slots[2][10],98);
  let plan=settings::preview(Mode::Wireless,&d,Group::Buttons,None).unwrap();
  assert_eq!(plan.len(),45);assert!(plan.iter().all(|p|matches!(p.tx[3],3|5|0x40|0x46)));
  for g in [Group::Dpi,Group::Performance,Group::Lighting]{
   assert_eq!(settings::preview(Mode::Wireless,&d,g,None).unwrap(),settings::preview(Mode::Wireless,&Draft::default(),g,None).unwrap());
  }
  d.buttons=defaults();assert_eq!(settings::preview(Mode::Wireless,&d,Group::Buttons,None).unwrap().len(),14);
 }
 #[test]fn bad_repeat_refused_before_any_io(){
  struct NoIo;impl Link for NoIo{
   fn write(&mut self,_:&Report)->Result<(),String>{panic!("invalid repeat must never write")}
   fn read(&mut self,_:i32)->Result<Option<Report>,String>{panic!("invalid repeat must never read")}
  }
  let mut d=Draft::default();
  for value in ["A,0,100","A,21,100","A,3,90","A,3,101","A,3,1010","A,3,0","A,3,65535","A,hold,100","A,toggle,100","RCTRL,3,100","CTRL+A,3,100","F23,3,100","A,3,100,4","A,3","A,3,-1"]{
   d.buttons[0]=assign("Keyboard Repeat",value);
   assert!(settings::apply_draft(&mut NoIo,Mode::Wireless,&d,Group::Buttons,|_|{}).is_err(),"{value}");
   assert!(profiles::decode_draft(&profiles::encode_draft(&d)).is_err());
  }
  d.buttons[0]=assign("Keyboard Repeat","A,3,100");
  assert!(settings::apply_draft(&mut NoIo,Mode::Wired,&d,Group::Buttons,|_|{}).is_err());
  assert!(settings::preview(Mode::Wired,&d,Group::Buttons,None).is_err());
 }
 #[test]fn repeat_editor_and_profile_roundtrip(){
  let action=by_name("Keyboard Repeat").unwrap();
  assert_eq!(action,BUTTON_CODES.len()+4);assert_eq!(by_name("Macro"),Some(BUTTON_CODES.len()+3));
  assert_eq!(crate::chords::Kind::from_action("Keyboard Repeat"),Some(crate::chords::Kind::Single));
  for key in 0..editor::KEYS.len(){
   for (count,interval) in [(1,100),(20,1000),(3,210)]{
    let p=Parameter::Repeat{key,count,interval};let a=editor::encode(action,p).unwrap();assert_eq!(editor::decode(&a).unwrap(),p);
   }
  }
  let mut d=Draft::default();d.buttons[2]=assign("Keyboard Repeat","X,7,210");
  assert_eq!(profiles::decode_draft(&profiles::encode_draft(&d)).unwrap(),d);
  let serialized=profiles::encode_draft(&d);let legacy=format!("PEGASUS-DRAFT-3\n{}\n",serialized.split_whitespace().skip(1).take(50).collect::<Vec<_>>().join(" "));
  assert!(profiles::decode_draft(&legacy).is_err());
 }
 #[test]fn exact_repeat_replay_and_mismatch_stop(){
  struct Mock{rx:std::collections::VecDeque<Report>,tx:Vec<Report>}
  impl Link for Mock{fn write(&mut self,p:&Report)->Result<(),String>{self.tx.push(*p);Ok(())}fn read(&mut self,_:i32)->Result<Option<Report>,String>{Ok(self.rx.pop_front())}}
  let mut d=Draft::default();d.buttons[0]=assign("Keyboard Repeat","A,3,100");
  let plan=settings::preview(Mode::Wireless,&d,Group::Buttons,None).unwrap();
  let mut status=protocol::STATUS_REQUEST;status[4..6].copy_from_slice(&1004u16.to_le_bytes());status[8..11].copy_from_slice(&[1,0xfb,7]);status[1]=protocol::checksum(&status);
  let mut mock=Mock{rx:std::iter::once(status).chain(plan.iter().map(|p|p.rx)).collect(),tx:vec![]};
  assert_eq!(settings::apply_draft(&mut mock,Mode::Wireless,&d,Group::Buttons,|_|{}).unwrap(),25);
  assert_eq!(mock.tx,std::iter::once(protocol::STATUS_REQUEST).chain(plan.iter().map(|p|p.tx)).collect::<Vec<_>>());
  let idx=plan.iter().position(|p|p.tx[3]==5).unwrap();
  let mut wrong=plan[idx].rx;wrong[9]^=1;
  let mut mock=Mock{rx:std::iter::once(status).chain(plan[..idx].iter().map(|p|p.rx)).chain([wrong]).collect(),tx:vec![]};
  assert!(settings::apply_draft(&mut mock,Mode::Wireless,&d,Group::Buttons,|_|{}).is_err());
  assert_eq!(mock.tx.len(),idx+2);
 }
}
