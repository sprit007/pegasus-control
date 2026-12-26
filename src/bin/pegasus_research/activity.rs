//! Opt-in diagnostic. Read only RAWINPUTHEADER, never mouse data, keys, or
//! coordinates. No input suppression, injection, hook, or GUI integration.
use pegasus_control::raw_input;
use std::{ffi::c_void,ptr::{null,null_mut},sync::{Arc,atomic::{AtomicBool,Ordering},mpsc},thread,time::{Duration,Instant}};
type H=*mut c_void;
#[repr(C)] struct Point {x:i32,y:i32}
#[repr(C)] struct Msg {window:H,message:u32,wparam:usize,lparam:isize,time:u32,point:Point,private:u32}
#[repr(C)] struct WndClass {style:u32,proc:Option<unsafe extern "system" fn(H,u32,usize,isize)->isize>,cls_extra:i32,wnd_extra:i32,instance:H,icon:H,cursor:H,background:H,menu:*const u16,class:*const u16}
#[link(name="user32")]
extern "system" {
    fn RegisterClassW(class:*const WndClass)->u16;
    fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,cx:i32,cy:i32,parent:H,menu:H,instance:H,param:H)->H;
    fn DestroyWindow(window:H)->i32;
    fn DefWindowProcW(window:H,message:u32,wparam:usize,lparam:isize)->isize;
    fn GetMessageW(msg:*mut Msg,window:H,min:u32,max:u32)->i32;
    fn DispatchMessageW(msg:*const Msg)->isize;
    fn SetTimer(window:H,id:usize,ms:u32,callback:H)->usize;
    fn KillTimer(window:H,id:usize)->i32;
}
#[link(name="kernel32")]
extern "system" {fn GetModuleHandleW(name:*const u16)->H;}
const WM_INPUT:u32=0xff;
const WM_INPUT_DEVICE_CHANGE:u32=0xfe;
fn last_error(what:&str)->String {format!("{what}: {}",std::io::Error::last_os_error())}
fn log(start:Instant,message:&str){println!("{:>8.3}s {message}",start.elapsed().as_secs_f64());}
unsafe extern "system" fn wndproc(w:H,m:u32,a:usize,b:isize)->isize{DefWindowProcW(w,m,a,b)}

struct Registration(H);
impl Drop for Registration{fn drop(&mut self){unsafe{
    raw_input::unregister();
    KillTimer(self.0,1);
    DestroyWindow(self.0);
}}}
struct Bucket {count:u64,first:Option<Instant>,last:Option<Instant>}
impl Bucket {
    fn new()->Self{Self{count:0,first:None,last:None}}
    fn add(&mut self,t:Instant){self.count+=1;if self.first.is_none(){self.first=Some(t);}self.last=Some(t);}
    fn emit(&mut self,start:Instant){
        if let (Some(first),Some(last))=(self.first,self.last){
            log(start,&format!("RAW MOUSE candidate_header_count={} first={:.3}s last={:.3}s",self.count,first.duration_since(start).as_secs_f64(),last.duration_since(start).as_secs_f64()));
        }
        *self=Self::new();
    }
}
unsafe fn observe(start:Instant,end:Instant,stop:&AtomicBool,ready:&mpsc::SyncSender<Result<(),String>>)->Result<(),String>{
    let (target,verified,path)=raw_input::select_device()?;
    let class:Vec<u16>="PegasusResearchMouseHeaders".encode_utf16().chain(Some(0)).collect();
    let inst=GetModuleHandleW(null());
    let wc=WndClass{style:0,proc:Some(wndproc),cls_extra:0,wnd_extra:0,instance:inst,icon:null_mut(),cursor:null_mut(),background:null_mut(),menu:null(),class:class.as_ptr()};
    if RegisterClassW(&wc)==0{return Err(last_error("RegisterClassW"));}
    let window=CreateWindowExW(0,class.as_ptr(),class.as_ptr(),0,0,0,0,0,(-3isize) as H,null_mut(),inst,null_mut());
    if window.is_null(){return Err(last_error("CreateWindowExW"));}
    let registration=Registration(window);
    if !raw_input::register(window){return Err(last_error("RegisterRawInputDevices"));}
    if SetTimer(window,1,100,null_mut())==0{return Err(last_error("SetTimer"));}
    log(start,if verified{"RAW IDENTITY: exactly one receiver mouse path; HID metadata cross-check matched."}
        else{"RAW IDENTITY: exactly one receiver mouse path candidate; full HID metadata unavailable/mismatched. Diagnostic evidence only."});
    log(start,"RAW: only header device identity/count; no coordinates, buttons, keys or other-device events recorded.");
    ready.send(Ok(())).map_err(|_|"Diagnostic cancelled")?;
    let mut msg:Msg=std::mem::zeroed();
    let mut bucket=Bucket::new();
    let mut total=0u64;
    let mut next=Instant::now()+Duration::from_secs(1);
    let mut result=Ok(());
    while !stop.load(Ordering::Relaxed) && Instant::now()<end {
        let ok=GetMessageW(&mut msg,null_mut(),0,0);
        if ok<=0 {result=Err(if ok<0 {last_error("GetMessageW")}else{"Raw Input message loop quit".into()});break;}
        if msg.message==WM_INPUT {
            if raw_input::matching_header(msg.lparam as H,target) {
                total+=1;bucket.add(Instant::now());
            }
        }
        // DefWindowProc handles normal WM_INPUT cleanup. No input is suppressed.
        DispatchMessageW(&msg);
        if msg.message==WM_INPUT_DEVICE_CHANGE {
            if raw_input::topology_same(target,verified,&path,msg.wparam,msg.lparam as H){log(start,"RAW TOPOLOGY: original device identity revalidated.");continue;}
            result=Err("Raw Input device topology changed; activity observation stopped (no reassignment).".into());break;
        }
        if Instant::now()>=next {bucket.emit(start);next=Instant::now()+Duration::from_secs(1);}
    }
    bucket.emit(start);
    log(start,&format!("RAW DONE matching_headers={total}; silence does not mean disconnected."));
    drop(registration);
    result
}

pub struct Activity {stop:Arc<AtomicBool>,handle:Option<thread::JoinHandle<()>>}
impl Activity {
    pub fn start(start:Instant,end:Instant)->Result<Self,String>{
        let stop=Arc::new(AtomicBool::new(false));
        let thread_stop=stop.clone();
        let (tx,rx)=mpsc::sync_channel(1);
        let handle=thread::spawn(move|| {
            if let Err(e)=unsafe{observe(start,end,&thread_stop,&tx)} {
                log(start,&format!("RAW STOP: {e}"));
                let _=tx.try_send(Err(e));
            }
        });
        let observer=Self{stop,handle:Some(handle)};
        match rx.recv_timeout(Duration::from_secs(5)) {Ok(Ok(()))=>Ok(observer),Ok(Err(e))=>Err(e),Err(_)=>Err("Raw Input setup did not complete".into())}
    }
}
impl Drop for Activity{fn drop(&mut self){
    self.stop.store(true,Ordering::Relaxed);
    if let Some(h)=self.handle.take(){let _=h.join();}
}}
