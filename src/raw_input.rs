//! Shared read-only Raw Input identity and header helpers.
use crate::{protocol::Mode,research::receiver_mouse_path};
use std::{ffi::c_void,mem::size_of,ptr::null_mut};
type H=*mut c_void;
#[repr(C)] #[derive(Clone,Copy)] struct DeviceList {handle:H,kind:u32}
#[repr(C)] struct DeviceRegistration {page:u16,usage:u16,flags:u32,target:H}
#[repr(C)] struct Header {kind:u32,size:u32,device:H,param:usize}
#[link(name="user32")]
extern "system" {
    fn GetRawInputDeviceList(list:*mut DeviceList,count:*mut u32,size:u32)->u32;
    fn GetRawInputDeviceInfoW(device:H,command:u32,data:*mut c_void,size:*mut u32)->u32;
    fn RegisterRawInputDevices(list:*const DeviceRegistration,count:u32,size:u32)->i32;
    fn GetRawInputData(raw:H,command:u32,data:*mut c_void,size:*mut u32,header_size:u32)->u32;
}
const RID_HEADER:u32=0x10000005;
const RIDI_DEVICENAME:u32=0x20000007;
const RIM_TYPEMOUSE:u32=0;
unsafe fn device_path(handle:H)->Result<String,String>{
    let mut n=0;
    if GetRawInputDeviceInfoW(handle,RIDI_DEVICENAME,null_mut(),&mut n)==u32::MAX || n==0 || n>4096 {return Err("Raw Input interface name unavailable or oversized".into());}
    let mut b=vec![0u16;n as usize];
    let got=GetRawInputDeviceInfoW(handle,RIDI_DEVICENAME,b.as_mut_ptr().cast(),&mut n);
    if got==u32::MAX || got as usize>b.len(){return Err("Raw Input interface name changed".into());}
    let end=b.iter().position(|c|*c==0).unwrap_or(got as usize);
    String::from_utf16(&b[..end]).map_err(|_|"Invalid UTF-16 device path".into())
}
pub unsafe fn select_device()->Result<(H,bool,String),String>{
    let size=size_of::<DeviceList>() as u32;
    let mut count=0;
    if GetRawInputDeviceList(null_mut(),&mut count,size)==u32::MAX || count==0 || count>4096{return Err("Raw Input device list unavailable or oversized".into());}
    let mut list=vec![DeviceList{handle:null_mut(),kind:0};count as usize];
    let n=GetRawInputDeviceList(list.as_mut_ptr(),&mut count,size);
    if n==u32::MAX || n as usize>list.len(){return Err("Raw Input device inventory changed; restart diagnostic".into());}
    let mut matches=Vec::new();
    for item in &list[..n as usize] {
        if item.kind!=RIM_TYPEMOUSE || item.handle.is_null(){continue;}
        let path=device_path(item.handle)?; // fail closed if a mouse cannot be identified
        if receiver_mouse_path(&path){matches.push((item.handle,path));}
    }
    if matches.len()!=1{return Err(format!("Expected one Pegasus receiver mouse collection; found {}. No activity monitor started.",matches.len()));}
    let (handle,path)=matches.pop().unwrap();
    // Cross-check exact collection path. Some protected Windows mouse collections
    // do not expose all HID strings; then only diagnostic path-candidate evidence
    // is reported and production use is NOT permitted.
    let api=hidapi::HidApi::new().map_err(|e|e.to_string())?;
    let mode=Mode::Wireless;
    let hid_path=path.to_ascii_lowercase().replace("{378de44c-56ef-11d1-bc8c-00a0c91405dd}","{4d1e55b2-f16f-11cf-88cb-001111000030}");
    let mut related=api.device_list().filter(|d|d.path().to_string_lossy().eq_ignore_ascii_case(&hid_path));
    let verified=related.next().is_some_and(|d|d.vendor_id()==0x248a && d.product_id()==mode.pid()
        && d.release_number()==mode.release() && d.usage_page()==1 && d.usage()==2
        && d.manufacturer_string().is_some_and(|s|s.trim().eq_ignore_ascii_case("Telink"))
        && d.product_string().is_some_and(|s|s.trim().eq_ignore_ascii_case(mode.product())));
    if related.next().is_some(){return Err("Ambiguous HID enumeration of mouse path".into());}
    Ok((handle,verified,path))
}

pub unsafe fn register(window:H)->bool {
    let r=DeviceRegistration{page:1,usage:2,flags:0x100|0x2000,target:window};
    RegisterRawInputDevices(&r,1,size_of::<DeviceRegistration>() as u32)!=0
}
pub unsafe fn unregister()->bool {
    let r=DeviceRegistration{page:1,usage:2,flags:1,target:null_mut()};
    RegisterRawInputDevices(&r,1,size_of::<DeviceRegistration>() as u32)!=0
}
pub unsafe fn matching_header(raw:H,target:H)->bool {
    let mut header=Header{kind:0,size:0,device:null_mut(),param:0};
    let mut size=size_of::<Header>() as u32;
    let got=GetRawInputData(raw,RID_HEADER,(&mut header as *mut Header).cast(),&mut size,size_of::<Header>() as u32);
    got==size_of::<Header>() as u32 && header.kind==RIM_TYPEMOUSE && header.device==target
}
pub unsafe fn topology_same(target:H,verified:bool,path:&str,kind:usize,device:H)->bool {
    matches!(kind,1|2) && !(kind==2 && device==target) &&
        matches!(select_device(),Ok((h,v,p)) if h==target && v==verified && p.eq_ignore_ascii_case(path))
}
