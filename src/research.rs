//! Read-only diagnostics and display interpolation; no status parser or ACK changes.
use crate::protocol::{self, Mode, Power, Report, Status};

/// Interpolated *vendor-curve* estimate, not a reading of firmware's BLE
/// percentage, not calibrated charge. Below 3.2 V there is no lower anchor.
pub fn interpolated_percent(s: Status) -> Option<u8> {
    if s.power != Power::WirelessActive { return None; }
    let raw = s.raw.filter(|n| *n != 0 && *n != 50)?;
    let scaled = u32::from(raw) * 990; // mV times 240, exact
    const ANCHORS: [(u32,u32);9] = [(3200,20),(3400,30),(3500,40),
        (3700,50),(3800,60),(3900,70),(4000,80),(4100,90),(4200,100)];
    if scaled < ANCHORS[0].0 * 240 { return None; }
    if scaled >= 4200*240 { return Some(100); }
    for w in ANCHORS.windows(2) {
        let (lo,pct)=w[0]; let (hi,next)=w[1];
        if scaled <= hi*240 {
            let width=(hi-lo)*240;
            let numerator=(scaled-lo*240)*(next-pct);
            return Some((pct+(numerator+width/2)/width).min(99) as u8);
        }
    }
    None
}

#[derive(Debug, PartialEq, Eq)]
pub enum Incoming { Echo, Status(Status), Event(protocol::LiveEvent), Other }

pub fn classify(report: &Report, mode: Mode) -> Incoming {
    if report == &protocol::STATUS_REQUEST { return Incoming::Echo; }
    if let Some(s)=protocol::parse_status(report,mode) { return Incoming::Status(s); }
    if let Some(e)=protocol::live_event(report) { return Incoming::Event(e); }
    Incoming::Other
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(raw:u16,power:Power)->Status { Status {raw:Some(raw),power,flag7:0} }
    #[test]
    fn interpolation_is_monotonic_and_conservative() {
        let powers=Power::WirelessActive;
        assert_eq!(interpolated_percent(s(981,powers)),Some(85));
        assert_eq!(interpolated_percent(s(983,powers)),Some(85));
        assert_eq!(interpolated_percent(s(984,powers)),Some(86));
        assert_eq!(interpolated_percent(s(998,powers)),Some(92));
        assert_eq!(interpolated_percent(s(1019,powers)),Some(100));
        assert_eq!(interpolated_percent(s(1017,powers)),Some(99));
        assert_eq!(interpolated_percent(s(775,powers)),None);
        assert_eq!(interpolated_percent(s(776,powers)),Some(20));
        for raw in [0,50,1000] {
            assert_eq!(interpolated_percent(s(raw,Power::UsbPowered)),None);
            assert_eq!(interpolated_percent(s(raw,Power::ReceiverOnly)),None);
        }
        for raw in 776..1022 {
            let a=interpolated_percent(s(raw,powers)).unwrap();
            let b=interpolated_percent(s(raw+1,powers)).unwrap();
            assert!(a<=b && b<=100);
        }
    }
    #[test]
    fn strict_classification_matches_existing_parser() {
        let mut p=protocol::STATUS_REQUEST;
        assert_eq!(classify(&p,Mode::Wireless),Incoming::Echo);
        p[4]=0xda;p[5]=3;p[7]=1;p[8..11].copy_from_slice(&[1,0xfb,7]);
        p[1]=0x79; // captured wireless checksum ignores flag7
        assert!(matches!(classify(&p,Mode::Wireless),Incoming::Status(_)));
        p[11]=1;
        assert_eq!(classify(&p,Mode::Wireless),Incoming::Other);
        p=[0;33];p[0]=5;p[2]=0xfa;p[3]=0x49;p[5]=3;p[6]=1;p[7]=8;
        p[1]=protocol::checksum(&p);
        assert!(matches!(classify(&p,Mode::Wireless),Incoming::Event(_)));
        p[1]^=1;
        assert_eq!(classify(&p,Mode::Wireless),Incoming::Other);
    }
}

/// Candidate Raw Input mouse interface: exact VID/PID and wireless interface,
/// not merely a substring. No instance identity or write authorization is
/// implied. The diagnostic cross-checks this path against the HID enumeration.
pub fn receiver_mouse_path(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let Some(rest) = path.strip_prefix(r"\\?\hid#") else { return false; };
    let mut parts = rest.split('#');
    let Some(hardware)=parts.next() else {return false;};
    let Some(instance)=parts.next() else {return false;};
    if instance.is_empty() || !matches!(parts.next(),Some("{4d1e55b2-f16f-11cf-88cb-001111000030}" | "{378de44c-56ef-11d1-bc8c-00a0c91405dd}")) || parts.next().is_some(){return false;}
    let fields:Vec<_>=hardware.split('&').collect();
    if fields.len()!=4 || fields[0]!="vid_248a" || fields[1]!="pid_fa02" || fields[2]!="mi_00" {return false;}
    let Some(col)=fields[3].strip_prefix("col") else {return false;};
    col=="01"
}

#[cfg(test)]
mod raw_path_tests {
    use super::*;
    #[test]
    fn rejects_nonmatching_and_configuration_interfaces() {
        let path=r"\\?\HID#VID_248A&PID_FA02&MI_00&Col01#example&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert!(receiver_mouse_path(path));
        assert!(receiver_mouse_path(&path.replace("4d1e55b2-f16f-11cf-88cb-001111000030","378de44c-56ef-11d1-bc8c-00a0c91405dd")));
        for (a,b) in [("FA02","FB01"),("248A","1248A"),("FA02","FA020"),("MI_00","MI_01"),("Col01","Col04"),("Col01","Col02"),("Col01","Col0X"),("HID#","ROOT#"),("example&0000",""),("4d1e55b2","4d1e55b3")] {
            assert!(!receiver_mouse_path(&path.replace(a,b)),"{a} {b}");
        }
        assert!(!receiver_mouse_path(&format!("{path}#extra")));
    }
}
