//! Read-only status interpretation and selection, separate from draft settings.
use crate::protocol::{Mode,Power,Status};
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Selection { Auto, Wireless, Wired, Bluetooth }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Presence { None, One(Mode), Ambiguous }
pub fn select(wireless:usize,wired:usize,selection:Selection)->Presence{
    match selection{
        Selection::Auto=>match (wireless,wired){(0,0)=>Presence::None,(1,0)=>Presence::One(Mode::Wireless),(0,1)=>Presence::One(Mode::Wired),_=>Presence::Ambiguous},
        Selection::Wireless=>match wireless{0=>Presence::None,1=>Presence::One(Mode::Wireless),_=>Presence::Ambiguous},
        Selection::Wired=>match wired{0=>Presence::None,1=>Presence::One(Mode::Wired),_=>Presence::Ambiguous},
        Selection::Bluetooth=>Presence::None,
    }
}
#[derive(Debug,Clone,PartialEq,Eq)]
pub enum Reading{Absent,Ambiguous,ScanError,Unverified(Mode),Status(Mode,Status),Bluetooth(crate::bluetooth::State)}
impl Reading{
    pub fn mode(&self)->Option<Mode>{match self{Self::Status(m,s) if s.power!=Power::ReceiverOnly=>Some(*m),_=>None}}
    pub fn label(&self)->String{
        match self{
            Self::Absent=>"No matching USB mouse/receiver • select Bluetooth for BLE status".into(),
            Self::Ambiguous=>"Multiple USB connections • select one or disconnect the other".into(),
            Self::ScanError=>"USB enumeration failed • retrying".into(),
            Self::Unverified(m)=>format!("{m:?} interface found • status not verified"),
            Self::Bluetooth(state)=>state.label(),
            Self::Status(_,s)=>{
                let v=s.millivolts().map(|v|format!("~{:.3} V",v/1000.0)).unwrap_or_else(||"voltage unavailable".into());
                match s.power{
                    Power::ReceiverOnly=>"Receiver connected • mouse status unconfirmed".into(),
                    Power::WirelessActive=>format!("2.4 GHz • {}",wireless_battery_summary(*s)),
                    Power::UsbPowered=>format!("USB wired • powered • {v} • charge state unknown"),
                }
            }
        }
    }
}
/// A finer interpolation of the vendor voltage curve, not calibrated charge.
fn wireless_battery_summary(s:Status)->String {
    let v=s.millivolts().map(|v|format!("~{:.3} V",v/1000.0)).unwrap_or_else(||"voltage unavailable".into());
    let band=s.kreo_battery_band().map(|p|format!("Kreo band {p}%")).unwrap_or_else(||"Kreo band unknown".into());
    match crate::research::interpolated_percent(s) {
        Some(p)=>format!("~{p}% est. • {band} • {v}"),
        None=>format!("{band} • {v}"),
    }
}

/// Retain only a prior wireless battery report from the same open monitoring
/// session. Never use this display cache for authorization or live state.
#[derive(Debug,Clone,Copy,Default,PartialEq,Eq)]
pub struct BatteryHistory { last:Option<Status> }
impl BatteryHistory {
    pub fn observe(&mut self,mode:Mode,s:Status) {
        match (mode,s.power) {
            (Mode::Wireless,Power::WirelessActive) => {
                self.last=s.kreo_battery_band().map(|_|s);
            }
            (Mode::Wireless,Power::ReceiverOnly)=>{},
            _=>self.clear(),
        }
    }
    pub fn clear(&mut self){self.last=None;}
    pub fn detail(&self,reading:&Reading,recent:bool)->Option<String> {
        if !(recent && reading.activity_eligible()){return None;}
        Some(match self.last {
            Some(s)=>format!("Last report (stale): {}",wireless_battery_summary(s)),
            None=>"Pause mouse movement briefly to allow status recovery.".into(),
        })
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn selection_safe(){
        assert_eq!(select(1,0,Selection::Auto),Presence::One(Mode::Wireless));
        assert_eq!(select(0,1,Selection::Auto),Presence::One(Mode::Wired));
        assert_eq!(select(1,1,Selection::Auto),Presence::Ambiguous);
        assert_eq!(select(2,0,Selection::Auto),Presence::Ambiguous);
        assert_eq!(select(0,0,Selection::Auto),Presence::None);
        assert_eq!(select(1,1,Selection::Wired),Presence::One(Mode::Wired));
        assert_eq!(select(1,1,Selection::Bluetooth),Presence::None);
    }
    #[test]fn unavailable_not_writable(){
        for r in [Reading::Absent,Reading::Ambiguous,Reading::ScanError,Reading::Unverified(Mode::Wireless),
            Reading::Status(Mode::Wireless,Status{power:Power::ReceiverOnly,raw:None,flag7:0})]{
            assert_eq!(r.mode(),None);
        }
    }
    #[test]fn battery_labels_conservative(){
        let r=Reading::Status(Mode::Wired,Status{power:Power::UsbPowered,raw:Some(50),flag7:1});
        assert!(r.label().contains("voltage unavailable"));assert!(r.label().contains("charge state unknown"));
        let r=Reading::Status(Mode::Wireless,Status{power:Power::WirelessActive,raw:Some(994),flag7:0});
        assert!(r.label().contains("~90% est."));assert!(r.label().contains("Kreo band 90%"));assert!(r.label().contains("~4.100 V"));
        let r=Reading::Status(Mode::Wireless,Status{power:Power::WirelessActive,raw:Some(900),flag7:0});
        assert!(r.label().contains("Kreo band 50%"));
    }
}

/// Display evidence only: never used to authorize configuration or infer battery/DPI.
/// Three headers within 500 ms exclude the isolated startup reports in Stage 13.
/// Evidence expires after two seconds of silence; silence is not disconnection.
#[derive(Default)]
pub struct ActivityEvidence {
    burst_start: Option<u64>,
    count: u8,
    confirmed: Option<u64>,
}
impl ActivityEvidence {
    pub fn add(&mut self, ms:u64) {
        if self.burst_start.is_none_or(|t| ms.saturating_sub(t)>500) {
            self.burst_start=Some(ms);self.count=0;
        }
        self.count=self.count.saturating_add(1);
        if self.count>=3 || self.fresh(ms) {self.confirmed=Some(ms);}
    }
    pub fn fresh(&self,ms:u64)->bool {
        self.confirmed.is_some_and(|t|ms.saturating_sub(t)<=2000)
    }
}
impl Reading {
    pub fn activity_eligible(&self)->bool {
        matches!(self,Self::Status(Mode::Wireless,s) if s.power==Power::ReceiverOnly)
    }
    pub fn label_with_activity(&self,recent:bool)->String {
        if recent && self.activity_eligible() {
            "2.4 GHz • mouse activity detected • awaiting battery/status".into()
        }else{self.label()}
    }
}
#[cfg(test)]
mod activity_tests{
    use super::*;
    #[test]fn evidence_requires_burst_expires_and_renews(){
        let mut e=ActivityEvidence::default();
        e.add(0);e.add(100);assert!(!e.fresh(100));
        e.add(1000);e.add(1100);assert!(!e.fresh(1100));
        e.add(1200);assert!(e.fresh(1200));
        e.add(2500);assert!(e.fresh(4500));assert!(!e.fresh(4501));
        e.add(5000);assert!(!e.fresh(5000));
    }
    #[test]fn activity_is_only_a_display_hint(){
        let r=Reading::Status(Mode::Wireless,Status{power:Power::ReceiverOnly,raw:None,flag7:0});
        assert!(r.activity_eligible());assert!(r.label_with_activity(true).contains("awaiting battery/status"));
        assert!(r.label_with_activity(false).contains("unconfirmed"));assert_eq!(r.mode(),None);
        for r in [Reading::Absent,Reading::Ambiguous,Reading::ScanError,Reading::Unverified(Mode::Wireless),
            Reading::Status(Mode::Wireless,Status{power:Power::WirelessActive,raw:Some(970),flag7:0}),
            Reading::Status(Mode::Wired,Status{power:Power::UsbPowered,raw:None,flag7:0})] {
            assert!(!r.activity_eligible());assert_eq!(r.label_with_activity(true),r.label());
        }
    }
}


#[cfg(test)]
mod battery_history_tests {
    use super::*;
    fn status(power:Power,raw:Option<u16>)->Status{Status{power,raw,flag7:0}}
    #[test]fn finer_estimate_is_not_vendor_band_or_wired_charge(){
        let s=status(Power::WirelessActive,Some(977));
        let l=Reading::Status(Mode::Wireless,s).label();
        assert!(l.contains("~83% est."));
        assert!(l.contains("Kreo band 80%"));
        assert!(l.contains("~4.030 V"));
        let low=Reading::Status(Mode::Wireless,status(Power::WirelessActive,Some(775))).label();
        assert!(low.contains("Kreo band 10%"));assert!(!low.contains("est."));
        let wired=Reading::Status(Mode::Wired,status(Power::UsbPowered,Some(977))).label();
        assert!(!wired.contains('%'));assert!(wired.contains("charge state unknown"));
    }
    #[test]fn history_is_stale_only_during_receiver_activity(){
        let mut h=BatteryHistory::default();
        let s=status(Power::WirelessActive,Some(977));
        let live=Reading::Status(Mode::Wireless,s);
        let receiver=status(Power::ReceiverOnly,None);
        let r=Reading::Status(Mode::Wireless,receiver);
        assert!(h.detail(&r,true).unwrap().contains("Pause"));
        h.observe(Mode::Wireless,s);
        h.observe(Mode::Wireless,receiver);
        assert!(h.detail(&r,true).unwrap().contains("Last report (stale): ~83% est."));
        assert_eq!(r.mode(),None);
        assert_eq!(h.detail(&r,false),None);
        assert_eq!(h.detail(&live,true),None);
        assert_eq!(h.detail(&Reading::Absent,true),None);
        assert_eq!(h.detail(&Reading::Unverified(Mode::Wireless),true),None);
        h.clear();
        assert!(h.detail(&r,true).unwrap().contains("Pause"));
        h.observe(Mode::Wireless,s);
        h.observe(Mode::Wired,status(Power::UsbPowered,Some(50)));
        assert!(h.detail(&r,true).unwrap().contains("Pause"));
        h.observe(Mode::Wireless,s);
        h.observe(Mode::Wireless,status(Power::WirelessActive,Some(50)));
        assert!(h.detail(&r,true).unwrap().contains("Pause"));
    }
}
