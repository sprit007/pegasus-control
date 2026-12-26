//! Presentation-only helpers. Existing persisted parameter grammar/packet encoders are authoritative.
use crate::{buttons,macros};
pub const KEYS:&[&str]=&[
 "A","B","C","D","E","F","G","H","I","J","K","L","M","N","O","P","Q","R","S","T","U","V","W","X","Y","Z",
 "0","1","2","3","4","5","6","7","8","9",
 "F1","F2","F3","F4","F5","F6","F7","F8","F9","F10","F11","F12",
 "ENTER","ESC","BACKSPACE","TAB","SPACE","DELETE","HOME","END","PAGEUP","PAGEDOWN","UP","DOWN","LEFT","RIGHT"
];
pub const MODIFIERS:[&str;4]=["CTRL","SHIFT","ALT","WIN"];
pub const MOUSE:[&str;3]=["Left","Right","Middle"];
pub const MAX_EDITOR_UTF16:usize=2048;
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Parameter{Single{key:usize},Combo{key:usize,mask:u8},Fire{button:usize,count:u8,delay:u16},Repeat{key:usize,count:u8,interval:u16},Macro{index:usize,play:macros::Playback},None}
pub fn decode(a:&buttons::Assignment)->Result<Parameter,String>{
 let key=|code|KEYS.iter().position(|k|buttons::keycode(k)==Ok(code)).ok_or_else(||"Unsupported key".to_string());
 Ok(match buttons::name(a.action){
   Some("Single Key")=>Parameter::Single{key:key(buttons::encode(a)?[2])?},
   Some("Combo Key")=>{let b=buttons::encode(a)?;Parameter::Combo{key:key(b[2])?,mask:b[1]}},
   Some("Fire Key")=>{let b=buttons::encode(a)?;Parameter::Fire{button:match b[1]&0x7f{1=>0,2=>1,4=>2,_=>return Err("Unsupported mouse button".into())},count:b[2],delay:u16::from(b[3])*10}},
   Some("Keyboard Repeat")=>{let(k,count,interval)=buttons::repeat_parameter(&a.parameter)?;Parameter::Repeat{key:key(k)?,count,interval}},
   Some("Macro")=>{let(index,play)=macros::assignment(&a.parameter)?;Parameter::Macro{index,play}},
   Some(_)=>Parameter::None,
   None=>return Err("Unknown action".into())
 })
}
pub fn encode(action:usize,p:Parameter)->Result<buttons::Assignment,String>{
 let parameter=match (buttons::name(action),p){
  (Some("Single Key"),Parameter::Single{key})=>KEYS.get(key).ok_or("Choose a key")?.to_string(),
  (Some("Combo Key"),Parameter::Combo{key,mask})=>{
   if mask==0||mask>15{return Err("Choose at least one modifier".into());}
   let mut parts:Vec<&str>=MODIFIERS.iter().enumerate().filter(|(i,_)|mask&(1<<i)!=0).map(|(_,m)|*m).collect();
   parts.push(KEYS.get(key).ok_or("Choose a key")?);parts.join("+")
  },
  (Some("Fire Key"),Parameter::Fire{button,count,delay})=>format!("{},{count},{delay}",MOUSE.get(button).ok_or("Choose a mouse button")?),
  (Some("Keyboard Repeat"),Parameter::Repeat{key,count,interval})=>format!("{},{count},{interval}",KEYS.get(key).ok_or("Choose a key")?),
  (Some("Macro"),Parameter::Macro{index,play})=>{
   if index>=macros::LIBRARY_SIZE{return Err("Choose a macro".into());}
   let p=match play{macros::Playback::Loops(n)=>n.to_string(),macros::Playback::Hold=>"hold".into(),macros::Playback::Toggle=>"toggle".into()};format!("{},{p}",index+1)
  },
  (Some(n),Parameter::None) if !buttons::ADVANCED.contains(&n)=>String::new(),
  _=>return Err("Missing or incompatible action parameter".into())
 };
 let a=buttons::Assignment{action,parameter};
 match buttons::name(action){Some("Macro")=>{macros::assignment(&a.parameter)?;},Some("Keyboard Repeat")=>{buttons::repeat_parameter(&a.parameter)?;},_=>{buttons::encode(&a)?;}}
 Ok(a)
}
pub fn normalize_lines(text:&str)->String{text.replace("\r\n","\n").replace('\r',"\n")}
pub fn editor_text(text:&str)->String{normalize_lines(text).replace('\n',"\r\n")}
pub fn fits(text:&str)->bool{normalize_lines(text).len()<=macros::MAX_TEXT&&editor_text(text).encode_utf16().count()<=MAX_EDITOR_UTF16&&!text.contains('\0')}
#[derive(Debug,Clone,Copy)]pub enum Edit{Append,Insert,Replace,Delete,Up,Down}
/// Manipulate a single line, keeping other edits and blank lines intact.
pub fn edit_line(text:&str,current:usize,op:Edit,event:&str)->Result<(String,usize),String>{
 let text=normalize_lines(text);
 let mut rows:Vec<String>=if text.is_empty(){vec![]}else{text.split('\n').map(str::to_string).collect()};
 let current=current.min(rows.len().saturating_sub(1));
 let new=||->Result<String,String>{
   if event.contains(['\n','\r'])||macros::parse(event)?.len()!=1{return Err("One event required".into());}
   Ok(event.to_string())
 };
 let selected=match op{
   Edit::Append=>{let event=new()?;if rows.last().is_some_and(|r|r.is_empty()){rows.pop();}rows.push(event);rows.len()-1},
   Edit::Insert=>{rows.insert(current,new()?);current},
   Edit::Replace=>{if rows.is_empty(){return Err("Select an existing event".into());}rows[current]=new()?;current},
   Edit::Delete=>{if rows.is_empty(){return Err("Select an existing event".into());}rows.remove(current);current.min(rows.len().saturating_sub(1))},
   Edit::Up=>{if current==0||rows.is_empty(){return Err("Already at first line".into());}rows.swap(current,current-1);current-1},
   Edit::Down=>{if current+1>=rows.len(){return Err("Already at last line".into());}rows.swap(current,current+1);current+1}
 };
 let result=rows.join("\n");if !fits(&result){return Err("Macro text limit reached".into());}
 // Intermediate edits may be intentionally unbalanced. Validate the complete definition before Apply/save.
 if result.lines().filter(|l|!l.trim().is_empty()).count()>66{return Err("Maximum 66 events".into());}
 Ok((result,selected))
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn parameter_code_round_trip(){
   for k in 0..KEYS.len(){for (name,p) in [("Single Key",Parameter::Single{key:k}),("Combo Key",Parameter::Combo{key:k,mask:15})]{
     let a=encode(buttons::by_name(name).unwrap(),p).unwrap();assert_eq!(decode(&a).unwrap(),p);
   }}
   for (name,p) in [("Fire Key",Parameter::Fire{button:2,count:20,delay:990}),("Macro",Parameter::Macro{index:7,play:macros::Playback::Loops(100)}),("Macro",Parameter::Macro{index:2,play:macros::Playback::Hold}),("Macro",Parameter::Macro{index:1,play:macros::Playback::Toggle})]{
     let a=encode(buttons::by_name(name).unwrap(),p).unwrap();assert_eq!(decode(&a).unwrap(),p);
   }
   assert!(encode(buttons::by_name("Combo Key").unwrap(),Parameter::Combo{key:0,mask:0}).is_err());
   assert!(encode(buttons::by_name("Fire Key").unwrap(),Parameter::Fire{button:0,count:0,delay:100}).is_err());
   assert!(encode(buttons::by_name("Macro").unwrap(),Parameter::Macro{index:8,play:macros::Playback::Hold}).is_err());
 }
 #[test]fn legacy_parameters_encode_same_packets(){
  for (name,parameter) in [("Single Key"," a "),("Combo Key","Shift+Ctrl+B"),("Fire Key","Right,3,100"),("Macro"," 2, TOGGLE ")]{
   let a=buttons::Assignment{action:buttons::by_name(name).unwrap(),parameter:parameter.into()};
   let b=encode(a.action,decode(&a).unwrap()).unwrap();
   if name=="Macro"{assert_eq!(macros::assignment(&a.parameter),macros::assignment(&b.parameter));}
   else{assert_eq!(buttons::encode(&a),buttons::encode(&b));}
  }
 }
 #[test]fn newline_and_edit_operations(){
  assert_eq!(editor_text("PRESS A\nDELAY 100\rRELEASE A\r\n"),"PRESS A\r\nDELAY 100\r\nRELEASE A\r\n");
  let (s,i)=edit_line("PRESS A\nRELEASE A",1,Edit::Insert,"DELAY 100").unwrap();assert_eq!(i,1);
  assert_eq!(s,"PRESS A\nDELAY 100\nRELEASE A");
  let(s,i)=edit_line(&s,i,Edit::Replace,"DELAY 200").unwrap();
  let(s,i)=edit_line(&s,i,Edit::Down,"").unwrap();assert_eq!(i,2);
  let(s,i)=edit_line(&s,i,Edit::Up,"").unwrap();assert_eq!(i,1);
  let(s,_)=edit_line(&s,i,Edit::Delete,"").unwrap();assert_eq!(s,"PRESS A\nRELEASE A");
  assert!(edit_line("",0,Edit::Append,"PRESS A\nRELEASE A").is_err());
  assert!(edit_line(&vec!["DELAY 10";66].join("\n"),0,Edit::Append,"DELAY 10").is_err());
 }
}
