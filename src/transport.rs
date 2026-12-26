//! Windows HID transport. Identity and descriptor checked before any write.
use crate::protocol::{self,Link,Mode,Report};
use hidapi::{DeviceInfo,HidApi,HidDevice};
fn candidate(d:&DeviceInfo,mode:Mode)->bool{
    let path=d.path().to_string_lossy().to_ascii_lowercase();
    d.vendor_id()==protocol::VID && d.product_id()==mode.pid() && d.release_number()==mode.release() &&
    d.usage_page()==1 && d.usage()==0 && path.contains("&col04#") &&
    (mode!=Mode::Wireless||path.contains("&mi_00")) &&
    d.manufacturer_string().is_some_and(|s|s.trim().eq_ignore_ascii_case("Telink")) &&
    d.product_string().is_some_and(|s|s.trim().eq_ignore_ascii_case(mode.product()))
}
pub fn list()->Result<(),String>{
    let api=HidApi::new().map_err(|e|e.to_string())?;
    for mode in [Mode::Wired,Mode::Wireless]{
        for d in api.device_list().filter(|d|d.vendor_id()==protocol::VID&&d.product_id()==mode.pid()){
            println!("{mode:?} {:04x}:{:04x} release={:04x} page={:04x} usage={:04x} product={:?} candidate={}",
                d.vendor_id(),d.product_id(),d.release_number(),d.usage_page(),d.usage(),d.product_string(),candidate(d,mode));
        }
    }
    Ok(())
}
pub struct WindowsLink { device:HidDevice }
impl WindowsLink{
    pub fn open(mode:Mode,exclusive_test:bool)->Result<Self,String>{
        let api=HidApi::new().map_err(|e|e.to_string())?;
        if exclusive_test && api.device_list().any(|d|d.vendor_id()==protocol::VID && [0xfa02,0xfb01].contains(&d.product_id()) && d.product_id()!=mode.pid()){
            return Err("Disconnect the other Pegasus connection before applying".into());
        }
        let mut ds=api.device_list().filter(|d|candidate(d,mode));
        let d=ds.next().ok_or("No matching Pegasus configuration interface")?;
        if ds.next().is_some(){return Err("Multiple matching devices; refusing ambiguous selection".into());}
        let dev=d.open_device(&api).map_err(|e|e.to_string())?;
        let mut desc=[0u8;4096];let n=dev.get_report_descriptor(&mut desc).map_err(|e|e.to_string())?;
        if &desc[..n]!=protocol::DESCRIPTOR {return Err("HID report descriptor mismatch; no reports sent".into());}
        Ok(Self{device:dev})
    }
}
impl Link for WindowsLink{
    fn write(&mut self,p:&Report)->Result<(),String>{
        let n=self.device.write(p).map_err(|e|e.to_string())?;
        if n!=p.len(){return Err(format!("Short report write ({n})"));}Ok(())
    }
    fn read(&mut self,timeout_ms:i32)->Result<Option<Report>,String>{
        let mut b=[0u8;64];let n=self.device.read_timeout(&mut b,timeout_ms).map_err(|e|e.to_string())?;
        if n==0{return Ok(None);}
        protocol::report(&b[..n]).map(Some).ok_or_else(||format!("Unexpected report length/format ({n})"))
    }
}

/// Enumerate strictly matching configuration interfaces without sending reports.
pub fn presence(selection:crate::monitor::Selection)->Result<crate::monitor::Presence,String>{
    let api=HidApi::new().map_err(|e|e.to_string())?;
    let counts=[Mode::Wireless,Mode::Wired].map(|m|api.device_list().filter(|d|candidate(d,m)).count());
    Ok(crate::monitor::select(counts[0],counts[1],selection))
}
