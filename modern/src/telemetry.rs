use pegasus_control::protocol::Mode;

/// Compact connection labels are purely for display; not device authorization.
pub fn connection_display(reading:&pegasus_control::monitor::Reading, selected:i32)->(i32,&'static str,&'static str,bool){
 use pegasus_control::{bluetooth::State as B,monitor::Reading as R,protocol::Power};
 match reading{
  R::Status(Mode::Wireless,s) if s.power==Power::WirelessActive => (1,"2.4 GHz wireless","Connected",true),
  R::Status(Mode::Wired,s) if s.power==Power::UsbPowered => (2,"USB wired","Connected",true),
  R::Status(Mode::Wireless,s) if s.power==Power::ReceiverOnly => (1,"Receiver connected","Mouse unconfirmed",false),
  R::Bluetooth(b) => match b{
   B::Connected=>(3,"Bluetooth","Connected",true),
   B::Checking=>(3,"Bluetooth","Checking",false),
   B::NotPaired=>(3,"Bluetooth","Not paired",false),
   B::Ambiguous=>(3,"Bluetooth","Multiple devices",false),
   B::NotConnected=>(3,"Bluetooth","Not connected",false),
   B::Unavailable=>(3,"Bluetooth","Unavailable",false),
  },
  R::Absent=>(selected,"No device found","",false),
  R::Ambiguous=>(selected,"Multiple connections","Select one",false),
  R::ScanError=>(selected,"Connection check failed","Retrying",false),
  R::Unverified(m)=>(if *m==Mode::Wired{2}else{1},"Interface detected","Unverified",false),
  _=>(selected,"Status unverified","",false),
 }
}
/// Single source for the gauge, visible number and diagnostics. Never
/// infer charge from wired or Bluetooth reports, or from a receiver alone.
#[derive(Debug,PartialEq,Eq)]
pub struct BatteryDisplay{
 pub percent:Option<u8>,pub value:String,pub band:String,pub voltage:String,pub detail:String
}
pub fn battery_display(reading:&pegasus_control::monitor::Reading)->BatteryDisplay{
 use pegasus_control::{monitor::Reading as R,protocol::Power};
 let mut d=BatteryDisplay{percent:None,value:"Unavailable".into(),band:String::new(),voltage:String::new(),detail:"No fresh battery report".into()};
 match reading{
  R::Status(Mode::Wireless,s) if s.power==Power::WirelessActive=>{
   d.percent=pegasus_control::research::interpolated_percent(*s);
   if let Some(n)=d.percent{d.value=format!("{n}%");}
   d.band=s.kreo_battery_band().map(|n|format!("Kreo band {n}%")).unwrap_or_else(||"Kreo band unknown".into());
   d.voltage=s.millivolts().map(|v|format!("{:.3} V",v/1000.0)).unwrap_or_else(||"Voltage unavailable".into());
  },
  R::Status(Mode::Wired,s) if s.power==Power::UsbPowered=>d.detail="USB powered; charge unknown".into(),
  R::Bluetooth(_)=>d.detail="Bluetooth estimate unavailable".into(),
  _=>{}
 }
 d
}

/// Tooltip uses the same verified reading as the visible battery card, even
/// when the renderer is hidden. None means the selected connection is changing.
pub fn tray_tooltip(reading:Option<&pegasus_control::monitor::Reading>,selected:i32)->String{
 let Some(reading)=reading else{return "Pegasus Control\nChecking connection\nBattery unavailable".into();};
 let (_,status,detail,_)=connection_display(reading,selected);
 let battery=battery_display(reading);
 let connection=if detail.is_empty()||detail=="Connected"{status.to_string()}else{format!("{status} · {detail}")};
 let charge=if let Some(n)=battery.percent{format!("Estimated battery: {n}%")}else if battery.detail=="USB powered; charge unknown"{"Battery unknown (USB powered)".into()}else{"Battery unavailable".into()};
 format!("Pegasus Control\n{connection}\n{charge}")
}
