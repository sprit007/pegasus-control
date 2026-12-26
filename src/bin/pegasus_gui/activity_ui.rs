//! Observe headers only when the matched receiver reports ReceiverOnly.
//! Never infer status, battery, live DPI, or configuration permission from this.
use pegasus_control::{monitor::ActivityEvidence,raw_input};
use std::{ffi::c_void,time::Instant};
type H=*mut c_void;
pub const INPUT:u32=0xff;
pub const TOPOLOGY:u32=0xfe;
#[derive(Default)]
pub struct Observer {
    attempted:bool,
    registered:bool,
    target:Option<(H,String)>,
    clock:Option<Instant>,
    evidence:ActivityEvidence,
}
impl Observer {
    pub unsafe fn sync(&mut self,window:H,eligible:bool) {
        if !eligible {self.stop();self.attempted=false;return;}
        if self.attempted{return;}
        self.attempted=true;
        // If a previous removal failed, don't re-register until it succeeds.
        if self.registered {self.stop();if self.registered{return;}}
        if let Ok((handle,true,path))=raw_input::select_device() {
            if raw_input::register(window) {
                self.registered=true;self.target=Some((handle,path));self.clock=Some(Instant::now());
            }
        }
    }
    pub unsafe fn stop(&mut self){
        self.target=None;self.clock=None;self.evidence=ActivityEvidence::default();
        if self.registered && raw_input::unregister(){self.registered=false;}
    }
    pub unsafe fn topology(&mut self,kind:usize,device:H){
        if let Some((h,path))=&self.target {
            if !raw_input::topology_same(*h,true,path,kind,device){self.stop();}
        }
    }
    pub unsafe fn header(&mut self,raw:H){
        if let (Some((h,_)),Some(clock))=(&self.target,self.clock){
            if raw_input::matching_header(raw,*h){self.evidence.add(clock.elapsed().as_millis() as u64);}
        }
    }
    pub fn fresh(&self)->bool {
        self.clock.is_some_and(|t|self.evidence.fresh(t.elapsed().as_millis() as u64))
    }
}
impl Drop for Observer {fn drop(&mut self){unsafe{self.stop();}}}
