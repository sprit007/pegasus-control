//! Pure write routing and confirmation text. The core owns all report encoding.
use pegasus_control::{buttons,macros,monitor::{Reading,Selection},protocol::Mode,settings::{self,Draft,Group}};

pub fn target(page:i32,select_stage:bool,selected:Selection,reading:&Reading)->Option<(Mode,Group)>{
    let mode=reading.mode()?;
    match selected{
        Selection::Bluetooth=>return None,
        Selection::Wireless if mode!=Mode::Wireless=>return None,
        Selection::Wired if mode!=Mode::Wired=>return None,
        _=>{}
    }
    let group=match (page,select_stage){
        (1,true)=>Group::Performance,
        (0,false)=>Group::Performance,(1,false)=>Group::Dpi,(2,false)=>Group::Lighting,
        (3|4,false) if mode==Mode::Wireless=>Group::Buttons,
        _=>return None,
    };
    Some((mode,group))
}

pub fn confirmation(mode:Mode,group:Group,d:&Draft,select_stage:bool)->Result<String,String>{
    // Full packet/assignment validation still occurs before confirmation.
    settings::preview(mode,d,group,None)?;
    let connection=if mode==Mode::Wireless{"2.4 GHz"}else{"USB"};
    let effect=crate::model::EFFECT_NAMES[d.effect.index()];
    let mut text=match group{
        Group::Dpi=>format!("Apply DPI values and enabled stages over {connection}?"),
        Group::Performance if select_stage=>format!("Select Stage {} over {connection}?\nAlso applies performance settings and {effect} lighting.",d.active_dpi+1),
        Group::Performance=>format!("Apply performance settings over {connection}?\nAlso applies Stage {} and {effect} lighting.",d.active_dpi+1),
        Group::Lighting=>format!("Apply {effect} lighting over {connection}?\nAlso applies performance settings and Stage {}.",d.active_dpi+1),
        Group::Buttons=>format!("Apply button assignments over {connection}?\nPrimary buttons use their default mappings."),
    };
    if group==Group::Buttons{
        let mut repeated=false;let mut upload=false;
        for b in &d.buttons{
            if buttons::name(b.action)==Some("Macro"){
                let (_,play)=macros::assignment(&b.parameter)?;
                repeated|=!matches!(play,macros::Playback::Loops(_));upload=true;
            }else if buttons::name(b.action)==Some("Keyboard Repeat"){upload=true;}
        }
        if upload{text.push_str("\nAssigned macros and repeats will also be uploaded.");}
        if repeated{text.push_str("\nHold/toggle macros may repeat until stopped.");}
    }
    Ok(text)
}

pub fn refresh_message(r:&Reading)->&'static str{
    use pegasus_control::{bluetooth::State,protocol::Power};
    match r{
        Reading::Status(_,s) if s.power!=Power::ReceiverOnly=>"Status refreshed.",
        Reading::Status(_,_)=>"Receiver found; mouse unconfirmed.",
        Reading::Bluetooth(State::Connected)=>"Bluetooth connection refreshed.",
        Reading::Bluetooth(State::NotConnected)=>"Bluetooth mouse not connected.",
        Reading::Bluetooth(State::NotPaired)=>"Bluetooth mouse not paired.",
        Reading::Bluetooth(State::Ambiguous)|Reading::Ambiguous=>"Multiple connections found.",
        Reading::Absent=>"No matching device found.",
        _=>"Status check unavailable. Try again.",
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use pegasus_control::protocol::{Status,Power};
    fn active(m:Mode)->Reading{Reading::Status(m,Status{power:if m==Mode::Wireless{Power::WirelessActive}else{Power::UsbPowered},raw:Some(946),flag7:0})}
    #[test]fn routing_and_authority(){
        let w=active(Mode::Wireless);let u=active(Mode::Wired);
        assert_eq!(target(0,false,Selection::Auto,&w),Some((Mode::Wireless,Group::Performance)));
        assert_eq!(target(1,false,Selection::Auto,&w),Some((Mode::Wireless,Group::Dpi)));
        assert_eq!(target(1,true,Selection::Auto,&w),Some((Mode::Wireless,Group::Performance)));
        assert_eq!(target(2,false,Selection::Wired,&u),Some((Mode::Wired,Group::Lighting)));
        assert_eq!(target(3,false,Selection::Auto,&w),Some((Mode::Wireless,Group::Buttons)));
        assert_eq!(target(4,false,Selection::Auto,&w),Some((Mode::Wireless,Group::Buttons)));
        for (page,stage,sel,r) in [(5,false,Selection::Auto,&w),(0,true,Selection::Auto,&w),(3,false,Selection::Wired,&u),(0,false,Selection::Bluetooth,&w),(0,false,Selection::Wired,&w),(0,false,Selection::Auto,&Reading::Absent),(0,false,Selection::Auto,&Reading::Status(Mode::Wireless,Status{power:Power::ReceiverOnly,raw:None,flag7:0}))]{
            assert_eq!(target(page,stage,sel,r),None);
        }
    }
    #[test]fn confirmation_documents_shared_scope(){
        let d=Draft::default();
        let t=confirmation(Mode::Wireless,Group::Performance,&d,true).unwrap();
        assert!(t.contains("Stage 2")&&t.contains("performance settings")&&t.contains("Off lighting"));
        let t=confirmation(Mode::Wireless,Group::Dpi,&d,false).unwrap();
        assert!(t.contains("DPI values")&&t.contains("enabled stages")&&!t.contains("local draft"));
        let t=confirmation(Mode::Wireless,Group::Lighting,&d,false).unwrap();
        assert!(t.contains("Off lighting")&&t.contains("performance settings")&&t.contains("Stage 2")&&!t.contains("report pairs"));
        let mut invalid=d;invalid.scroll=0;
        assert!(confirmation(Mode::Wireless,Group::Lighting,&invalid,false).is_err());
    }
}
