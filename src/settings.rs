//! Configuration encoders. Unknown fields come from captured
//! baselines, NOT current hardware readback. Do not send these plans blindly.
use crate::{protocol::{self,Mode,Pair},fixtures};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
#[repr(u8)]
pub enum Effect { Off=1,Static=2,Breathing=3,SevenColourBreathing=4,Neon=5,Wave=6,Responsive=7,GoWithoutTrace=8,YoYo=9,Marbles=10 }
pub const EFFECT_ORDER:[Effect;10]=[Effect::Off,Effect::Static,Effect::Breathing,Effect::SevenColourBreathing,Effect::Neon,Effect::Wave,Effect::Responsive,Effect::GoWithoutTrace,Effect::YoYo,Effect::Marbles];
impl Effect {
    pub const fn index(self)->usize {self as usize-1}
    pub const fn has_colour(self)->bool {matches!(self,Self::Static|Self::Breathing)}
    pub const fn has_brightness(self)->bool {matches!(self,Self::Static|Self::Neon|Self::Wave|Self::Responsive|Self::GoWithoutTrace|Self::YoYo|Self::Marbles)}
    pub const fn has_speed(self)->bool {matches!(self,Self::Breathing|Self::SevenColourBreathing|Self::Neon|Self::Wave|Self::GoWithoutTrace|Self::YoYo|Self::Marbles)}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Colour { Green,Blue,Yellow,Pink,Cyan,White,Red }
pub const COLOURS:[Colour;7]=[Colour::Green,Colour::Blue,Colour::Yellow,Colour::Pink,Colour::Cyan,Colour::White,Colour::Red];
pub const DPI_COLOURS:[Colour;6]=[Colour::Yellow,Colour::Green,Colour::Cyan,Colour::Pink,Colour::Blue,Colour::Red];
impl Colour {
    pub fn rgb(self)->[u8;3]{match self{
        Self::Green=>[0,255,0],Self::Blue=>[0,0,255],Self::Yellow=>[255,255,0],
        Self::Pink=>[255,0,255],Self::Cyan=>[0,255,255],Self::White=>[255,255,255],Self::Red=>[255,0,0]
    }}
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct DpiStage {pub enabled:bool,pub dpi:u16}
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Draft{
    pub rate:u16,pub lod:u8,pub motion_sync:bool,pub scroll:u8,pub sleep:u8,pub move_off:bool,
    pub active_dpi:u8,pub dpi:[DpiStage;6],pub effect:Effect,pub static_colour:Colour,
    pub breathing_colour:Colour,pub brightness:[u8;10],pub speed:[u8;10],
    pub buttons:[crate::buttons::Assignment;3],
    pub macros:[crate::macros::Definition;crate::macros::LIBRARY_SIZE],
}
impl Default for Draft{
    fn default()->Self{Self{rate:1000,lod:1,motion_sync:false,scroll:1,sleep:5,move_off:false,
        active_dpi:1,dpi:[800,1600,3200,6500,13000,26000].map(|dpi|DpiStage{enabled:true,dpi}),
        effect:Effect::Off,static_colour:Colour::Red,breathing_colour:Colour::Red,brightness:[3;10],speed:[5;10],buttons:crate::buttons::defaults(),macros:crate::macros::defaults()}}
}
impl Draft{
    pub fn validate(&self)->Result<(),String>{
        if protocol::rate_code(self.rate).is_none() || !matches!(self.lod,1|2) || !(1..=20).contains(&self.scroll) ||
            !(1..=9).contains(&self.sleep) || self.active_dpi>=6 ||
            self.brightness.iter().any(|v| !(1..=3).contains(v)) || self.speed.iter().any(|v| !(1..=5).contains(v)) {return Err("Unsupported draft value; sleep range 1–9 minutes".into());}
        if self.dpi.iter().any(|d|d.dpi<50||d.dpi>26000||d.dpi%50!=0) || !self.dpi.iter().any(|d|d.enabled){
            return Err("Invalid DPI: 50..26000 in steps of 50; at least one enabled".into());
        }
        // Active stage may be disabled without automatically selecting another.
        Ok(())
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Group{Performance,Dpi,Lighting,Buttons}
fn group_allowed(g:Group,cmd:u8)->bool{
    matches!(cmd,0x40|0x46)|| match g{
        Group::Performance=>cmd==1,Group::Dpi=>cmd==2,Group::Lighting=>matches!(cmd,1|4),Group::Buttons=>matches!(cmd,3|5)
    }
}
/// Full button record order in group 03 is rear, front, DPI. The three
/// primary buttons stay at their captured mappings.
pub fn button_action(name:&str)->Option<[u8;4]>{fixtures::BUTTON_CODES.iter().find(|(n,_)|*n==name).map(|(_,v)|*v)}
pub fn preview(mode:Mode,d:&Draft,g:Group,side_mapping:Option<[[u8;4];3]>)->Result<Vec<Pair>,String>{
    d.validate()?;
    if side_mapping.is_some(){return Err("Raw button overrides disabled; use typed assignments".into());}
    let (side_mapping,slots)=if g==Group::Buttons{
        let (records,slots)=crate::buttons::macro_records(&d.buttons,&d.macros)?;
        if mode!=Mode::Wireless && !slots.is_empty(){return Err("Macro reports are verified for wireless only".into());}
        (Some(records),slots)
    }else{(None,Vec::new())};
    let mut plan:Vec<Pair>=protocol::baseline(mode).iter().copied().filter(|p|group_allowed(g,p.tx[3])).collect();
    for pair in &mut plan {
        let cmd=pair.tx[3];let off=pair.tx[4];
        for p in [&mut pair.tx,&mut pair.rx] {
            if cmd==1 && off==0 {
                p[8]=d.scroll;p[13]=(p[13]&0x7c)|d.lod|if d.motion_sync{0x80}else{0};
                p[15]=if d.move_off{0}else{255};p[16]=d.sleep;p[19]=protocol::rate_code(d.rate).unwrap();
                p[25]=d.active_dpi;p[26]=d.effect as u8;
            }
            if cmd==2 && matches!(off,1|6|11|16|21|26){
                let s=d.dpi[((off-1)/5) as usize];p[8]=u8::from(s.enabled);
                let v=(s.dpi/50-1).to_le_bytes();p[9..11].copy_from_slice(&v);p[11..13].copy_from_slice(&v);
            }
            if cmd==3 && off==2{
                if let Some(records)=side_mapping {for (i,code) in records.iter().enumerate(){p[20+i*4..24+i*4].copy_from_slice(code);}}
            }
            if cmd==4 && off<=72 && matches!(off,0|24|48|72){
                // Each effect occupies one 8-byte record in group 04.
                // Static record 1 / breathing record 2 were independently captured.
                let mut set_byte=|idx:usize,value:u8| {let offset=usize::from(off);if idx>=offset && idx<offset+usize::from(p[6]){p[8+idx-offset]=value;}};
                for (idx,col) in [(1,d.static_colour),(2,d.breathing_colour)]{
                    for (j,v) in col.rgb().iter().enumerate(){set_byte(idx*8+1+j,*v);}
                }
                // Apply only supported fields; preserve unused bytes exactly.
                // Record index is effect code minus one. Capture confirms
                // brightness at +7 and speed at +5 for every supported mode.
                for effect in EFFECT_ORDER{
                    let i=effect.index();
                    if effect.has_speed(){set_byte(i*8+5,d.speed[i]);}
                    if effect.has_brightness(){set_byte(i*8+7,d.brightness[i]);}
                }
            }
        }
        if !protocol::valid(&pair.tx)||!protocol::valid(&pair.rx){return Err("Generated checksum mismatch".into());}
    }
    if !slots.is_empty(){
        let close=plan.pop().ok_or("Missing transaction close")?;
        if close.tx[3..5]!=[0x46,1]{return Err("Unexpected macro insertion point".into());}
        plan.extend(crate::macros::preview(&slots)?);plan.push(close);
    }
    Ok(plan)
}
/// Build exactly the same plan used by preview. Groups 01/02/04 are
/// selectable; button and macro writes are wireless-only.
pub fn apply_draft<L:protocol::Link>(link:&mut L,mode:Mode,d:&Draft,g:Group,log:impl FnMut(&str))->Result<usize,String>{
    if g==Group::Buttons&&mode!=Mode::Wireless{return Err("Button writes enabled only over verified 2.4 GHz receiver in this checkpoint".into());}
    let plan=preview(mode,d,g,None)?;
    let expected=match g{Group::Performance=>9,Group::Dpi=>17,Group::Lighting=>14,Group::Buttons=>{let n=d.buttons.iter().filter(|b|crate::buttons::uses_macro_slot(b.action)).count();14+if n==0{0}else{10*n+1}}};
    if plan.len()!=expected || plan.iter().any(|p|!group_allowed(g,p.tx[3])){
        return Err("Unexpected generated configuration scope; no settings sent".into());
    }
    protocol::replay_plan(link,mode,&plan,log)?;
    Ok(plan.len())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn all_effect_parameters_match_capture(){
        use Effect::*;
        let steps=[(Static,true),(Breathing,false),(SevenColourBreathing,false),(Neon,true),(Neon,false),(Responsive,true),(GoWithoutTrace,true),(GoWithoutTrace,false),(YoYo,true),(YoYo,false),(Marbles,true),(Marbles,false)];
        let mut d=Draft::default();d.static_colour=Colour::Green;
        let mut capture_index=0;
        for (effect,brightness) in steps{
            d.effect=effect;let i=effect.index();
            assert!(if brightness{effect.has_brightness()}else{effect.has_speed()});
            for value in [1,if brightness{3}else{5}]{
                if brightness{d.brightness[i]=value;}else{d.speed[i]=value;}
                let expected=fixtures::EFFECT_PARAMETER_DATA[capture_index];
                for mode in [Mode::Wireless,Mode::Wired]{
                    let plan=preview(mode,&d,Group::Lighting,None).unwrap();
                    let mut tx=Vec::new();let mut rx=Vec::new();
                    for p in plan.iter().filter(|p|p.tx[3]==4&&matches!(p.tx[4],0|24|48|72)){
                        let n=usize::from(p.tx[6]);tx.extend_from_slice(&p.tx[8..8+n]);rx.extend_from_slice(&p.rx[8..8+n]);
                    }
                    assert_eq!(tx.as_slice(),&expected[..]);assert_eq!(rx.as_slice(),&expected[..]);
                }
                capture_index+=1;
            }
        }
        assert_eq!(capture_index,24);
    }
    #[test]fn effect_support_matrix(){
        assert_eq!(EFFECT_ORDER.map(Effect::has_brightness),[false,true,false,false,true,true,true,true,true,true]);
        assert_eq!(EFFECT_ORDER.map(Effect::has_speed),[false,false,true,true,true,true,false,true,true,true]);
        assert_eq!(EFFECT_ORDER.map(Effect::has_colour),[false,true,true,false,false,false,false,false,false,false]);
        let mut d=Draft::default();d.brightness[1]=4;assert!(d.validate().is_err());
        d.brightness[1]=3;d.speed[2]=0;assert!(d.validate().is_err());
    }
    #[test]fn shared_off_preserved_across_polling_and_pages(){
        for mode in [Mode::Wireless,Mode::Wired]{
            for rate in [125,250,500,1000]{
                let mut d=Draft::default();d.rate=rate;d.effect=Effect::Off;
                for (g,count) in [(Group::Performance,9),(Group::Lighting,14)]{
                    let p=preview(mode,&d,g,None).unwrap();
                    assert_eq!(p.len(),count);
                    assert!(p.iter().all(|p|!matches!(p.tx[3],3|5)));
                    let q=p.iter().find(|p|p.tx[3]==1&&p.tx[4]==0).unwrap();
                    for r in [&q.tx,&q.rx]{
                        assert_eq!(r[19],protocol::rate_code(rate).unwrap());
                        assert_eq!(r[26],1);
                        assert_eq!(r[25],d.active_dpi);
                    }
                }
            }
        }
    }
    #[test]fn dpi_is_isolated_and_sleep_range(){
        for mode in [Mode::Wireless,Mode::Wired] {
            let mut d=Draft::default();d.dpi[1].enabled=false;
            let p=preview(mode,&d,Group::Dpi,None).unwrap();
            assert_eq!(p.len(),17);assert!(p.iter().all(|p|matches!(p.tx[3],2|0x40|0x46)));
            assert_eq!(p.iter().find(|p|p.tx[3]==2&&p.tx[4]==6).unwrap().tx[8],0);
            for mins in 1..=9 {d.sleep=mins;let p=preview(mode,&d,Group::Performance,None).unwrap();assert_eq!(p[1].tx[16],mins);assert_eq!(p[1].rx[16],mins);}
            d.sleep=10;assert!(d.validate().is_err());
        }
    }
    #[test]fn apply_exact_preview_and_reject_bad_draft(){
        struct Mock{rx:std::collections::VecDeque<protocol::Report>,tx:Vec<protocol::Report>}
        impl protocol::Link for Mock{
            fn write(&mut self,p:&protocol::Report)->Result<(),String>{self.tx.push(*p);Ok(())}
            fn read(&mut self,_:i32)->Result<Option<protocol::Report>,String>{Ok(self.rx.pop_front())}
        }
        for mode in [Mode::Wireless,Mode::Wired]{
            let mut d=Draft::default();d.rate=500;
            let mut status=protocol::STATUS_REQUEST;status[4..6].copy_from_slice(&1004u16.to_le_bytes());
            status[6]=u8::from(mode==Mode::Wired);status[8..11].copy_from_slice(&[1,0xfb,7]);status[1]=protocol::checksum(&status);
            for g in [Group::Performance,Group::Dpi,Group::Lighting,Group::Buttons]{
                if g==Group::Buttons&&mode==Mode::Wired{let mut mock=Mock{rx:Default::default(),tx:vec![]};assert!(apply_draft(&mut mock,mode,&d,g,|_|{}).is_err());assert!(mock.tx.is_empty());continue;}
                let plan=preview(mode,&d,g,None).unwrap();
                let mut mock=Mock{rx:std::iter::once(status).chain(plan.iter().map(|p|p.rx)).collect(),tx:vec![]};
                assert_eq!(apply_draft(&mut mock,mode,&d,g,|_|{}).unwrap(),plan.len());
                assert_eq!(mock.tx,std::iter::once(protocol::STATUS_REQUEST).chain(plan.iter().map(|p|p.tx)).collect::<Vec<_>>());
                let mut bad=Mock{rx:[status,plan[0].rx,[0;33]].into(),tx:vec![]};
                assert!(apply_draft(&mut bad,mode,&d,g,|_|{}).is_err());assert_eq!(bad.tx.len(),3);
            }
            d.rate=17;let mut mock=Mock{rx:Default::default(),tx:vec![]};
            assert!(apply_draft(&mut mock,mode,&d,Group::Performance,|_|{}).is_err());assert!(mock.tx.is_empty());
        }
    }
    #[test]fn order_and_dpi(){
        assert_eq!(EFFECT_ORDER[0],Effect::Off);assert_eq!(EFFECT_ORDER[9],Effect::Marbles);
        let mut d=Draft::default();d.dpi[1].enabled=false;
        let plan=preview(Mode::Wireless,&d,Group::Dpi,None).unwrap();
        assert_eq!(plan.iter().find(|p|p.tx[3]==2&&p.tx[4]==6).unwrap().tx[8],0);
        assert_eq!(d.active_dpi,1);
        assert_eq!(plan.iter().find(|p|p.tx[3]==2&&p.tx[4]==0).unwrap().tx[8],6);
    }
    #[test]fn shared_fields(){
        let mut d=Draft::default();d.motion_sync=true;d.scroll=20;d.lod=2;d.active_dpi=5;
        let p=preview(Mode::Wireless,&d,Group::Performance,None).unwrap();
        let r=&p[1].tx;assert_eq!((r[8],r[13],r[25]),(20,0x82,5));assert_eq!(p.len(),9);
    }
    #[test]fn seven_breathing_colours_match_capture(){
        let fixtures=[fixtures::BREATH_0,fixtures::BREATH_1,fixtures::BREATH_2,fixtures::BREATH_3,fixtures::BREATH_4,fixtures::BREATH_5,fixtures::BREATH_6];
        for (colour,captured) in [Colour::Red,Colour::Green,Colour::Blue,Colour::Cyan,Colour::Yellow,Colour::Pink,Colour::White].into_iter().zip(fixtures){
            let mut d=Draft::default();d.effect=Effect::Breathing;d.breathing_colour=colour;
            let plan=preview(Mode::Wireless,&d,Group::Lighting,None).unwrap();
            let p=plan.iter().find(|p|p.tx[3]==4&&p.tx[4]==0).unwrap();
            assert_eq!(&p.tx[25..28],&captured[0].tx[25..28]);
            assert_eq!(&p.rx[25..28],&captured[0].rx[25..28]);
        }
    }
}
