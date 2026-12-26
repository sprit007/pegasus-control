//! Non-sensitive, bounded resume state. Unsaved text never enters arguments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement { pub left:i32,pub top:i32,pub right:i32,pub bottom:i32,pub maximized:bool }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resume{
 pub connection:i32,pub page:i32,pub button:usize,pub macro_slot:usize,pub profile_slot:usize,
 pub event_line:usize,pub event_from_line:bool,pub placement:Placement,
}
impl Resume{
 pub fn encode(self)->String{
  let p=self.placement;
  format!("{},{},{},{},{},{},{},{},{},{},{},{}",self.connection,self.page,self.button,self.macro_slot,self.profile_slot,self.event_line,self.event_from_line as u8,p.left,p.top,p.right,p.bottom,p.maximized as u8)
 }
 pub fn decode(s:&str)->Option<Self>{
  if s.len()>160{return None;}
  let v=s.split(',').map(|x|x.parse::<i32>()).collect::<Result<Vec<_>,_>>().ok()?;
  if v.len()!=12 || !(0..=3).contains(&v[0]) || !(0..=5).contains(&v[1]) ||
   !(0..=2).contains(&v[2]) || !(0..8).contains(&v[3]) || !(0..16).contains(&v[4]) ||
   !(1..=10000).contains(&v[5]) || !(0..=1).contains(&v[6]) || !(0..=1).contains(&v[11]) ||
   v[7..11].iter().any(|x|!(-100000..=100000).contains(x)) ||
   !(300..=30000).contains(&(v[9]-v[7])) || !(200..=30000).contains(&(v[10]-v[8])){return None;}
  Some(Self{connection:v[0],page:v[1],button:v[2] as usize,macro_slot:v[3] as usize,profile_slot:v[4] as usize,event_line:v[5] as usize,event_from_line:v[6]!=0,
   placement:Placement{left:v[7],top:v[8],right:v[9],bottom:v[10],maximized:v[11]!=0}})
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn round_trip_and_bounds(){
  let r=Resume{connection:3,page:5,button:2,macro_slot:7,profile_slot:15,event_line:5,event_from_line:true,placement:Placement{left:-1000,top:0,right:120,bottom:850,maximized:true}};
  assert_eq!(Resume::decode(&r.encode()),Some(r));
  for bad in ["","3,5,2,7,15,5,1,-1000,0,120,850,2","4,5,2,7,15,5,1,-1000,0,120,850,1","3,5,2,7,15,5,1,0,0,1,1,1"]{assert!(Resume::decode(bad).is_none());}
 }
}
