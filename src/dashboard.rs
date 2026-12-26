//! Presentation model; never used for configuration authorization.
use crate::{monitor::{Reading,BatteryHistory},protocol::{Mode,Power},research};
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Dashboard { pub percent:Option<u8>,pub caption:&'static str,pub status:String }
impl Dashboard {
    pub fn from_reading(reading:&Reading,history:&BatteryHistory,recent:bool)->Self{
        match reading {
            Reading::Status(Mode::Wireless,s) if s.power==Power::WirelessActive=>{
                let percent=research::interpolated_percent(*s);
                let band=s.kreo_battery_band().map(|n|format!("Kreo band {n}%")).unwrap_or_else(||"Kreo band unknown".into());
                let volts=s.millivolts().map(|v|format!("~{:.3} V",v/1000.0)).unwrap_or_else(||"Voltage unavailable".into());
                Self{percent,caption:"Battery estimate",status:format!("2.4 GHz • Active status verified\r\n{band} • {volts}")}
            },
            Reading::Status(Mode::Wired,s) if s.power==Power::UsbPowered=>{
                let volts=s.millivolts().map(|v|format!("~{:.3} V",v/1000.0)).unwrap_or_else(||"Voltage unavailable".into());
                Self{percent:None,caption:"Battery unknown",status:format!("USB wired • Powered\r\n{volts} • Charge state unknown")}
            },
            Reading::Bluetooth(state)=>{
                // No percentage even when a Bluetooth connection is verified.
                Self{percent:None,caption:"Battery unavailable",status:state.label()}
            },
            _=>{
                let mut status=reading.label_with_activity(recent);
                if let Some(detail)=history.detail(reading,recent){status.push_str("\r\n");status.push_str(&detail);}
                Self{percent:None,caption:"Battery unavailable",status}
            }
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::protocol::Status;
    #[test]fn wireless_estimate_separate_from_diagnostics(){
        let h=BatteryHistory::default();
        let r=Reading::Status(Mode::Wireless,Status{power:Power::WirelessActive,raw:Some(946),flag7:0});
        let d=Dashboard::from_reading(&r,&h,false);
        assert_eq!(d.percent,Some(70));
        assert!(d.status.contains("Kreo band 70%"));assert!(d.status.contains("~3.902 V"));
    }
    #[test]fn unavailable_and_stale_never_fill_gauge(){
        let mut h=BatteryHistory::default();
        h.observe(Mode::Wireless,Status{power:Power::WirelessActive,raw:Some(946),flag7:0});
        let r=Reading::Status(Mode::Wireless,Status{power:Power::ReceiverOnly,raw:None,flag7:0});
        let d=Dashboard::from_reading(&r,&h,true);
        assert_eq!(d.percent,None);assert!(d.status.contains("Last report (stale)"));
        let r=Reading::Status(Mode::Wired,Status{power:Power::UsbPowered,raw:Some(50),flag7:0});
        let d=Dashboard::from_reading(&r,&h,false);
        assert_eq!(d.percent,None);assert!(!d.status.contains("0.206"));
        let r=Reading::Bluetooth(crate::bluetooth::State::Connected);
        let d=Dashboard::from_reading(&r,&h,true);
        assert_eq!(d.percent,None);assert!(!d.status.contains('%'));assert!(!d.status.contains("stale"));
    }
}
