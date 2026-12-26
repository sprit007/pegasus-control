//! Bounded, passive tracing of the existing explicit configuration transaction.
//! No extra HID commands, reads, retries, skips or changes to validation.
use pegasus_control::protocol::{self,Link,Report};
use std::{fmt::Write as _,path::Path,time::Instant};

const MAX_BYTES:usize=128*1024;
pub struct Trace{started:Instant,body:String,truncated:bool,mixed_open_seen:bool}
impl Trace{
    pub fn new()->Self{Self{started:Instant::now(),body:String::with_capacity(8192),truncated:false,mixed_open_seen:false}}
    pub fn line(&mut self,message:&str){
        if self.truncated{return;}
        if self.body.len().saturating_add(message.len()).saturating_add(32)>MAX_BYTES-128{
            self.body.push_str("Trace limit reached; additional events omitted.\n");
            self.truncated=true;return;
        }
        let _=writeln!(self.body,"{:10.3} ms | {}",self.started.elapsed().as_secs_f64()*1000.,message);
    }
    pub fn saw_mixed_open(&self)->bool{self.mixed_open_seen}
    pub fn save(&self,path:&Path)->Result<(),String>{std::fs::write(path,self.body.as_bytes()).map_err(|e|e.to_string())}
}

pub struct TracingLink<'a,L>{inner:L,trace:&'a mut Trace}
impl<'a,L:Link> TracingLink<'a,L>{
    pub fn new(inner:L,trace:&'a mut Trace)->Self{Self{inner,trace}}
}
impl<L:Link> Link for TracingLink<'_,L>{
    fn write(&mut self,p:&Report)->Result<(),String>{
        self.trace.line(&format!("TX {}",protocol::hex(p)));
        let r=self.inner.write(p);
        match &r{Ok(())=>self.trace.line("TX completed"),Err(e)=>self.trace.line(&format!("TX error: {e}"))}
        r
    }
    fn read(&mut self,timeout_ms:i32)->Result<Option<Report>,String>{
        let r=self.inner.read(timeout_ms);
        match &r{
            Ok(Some(p))=>{
                if protocol::mixed_open_report(p)||protocol::alternate_open_report(p){self.trace.mixed_open_seen=true;}
                self.trace.line(&format!("RX {} | checksum={}",protocol::hex(p),protocol::valid(p)))
            },
            Ok(None)=>self.trace.line("RX timeout/no report"),
            Err(e)=>self.trace.line(&format!("RX error: {e}")),
        }
        r
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    struct Mock{writes:Vec<Report>,reads:std::collections::VecDeque<Result<Option<Report>,String>>}
    impl Link for Mock{
        fn write(&mut self,p:&Report)->Result<(),String>{self.writes.push(*p);Ok(())}
        fn read(&mut self,_:i32)->Result<Option<Report>,String>{self.reads.pop_front().unwrap()}
    }
    #[test]fn forwards_exact_reports_and_errors(){
        let p=protocol::STATUS_REQUEST;
        let mut t=Trace::new();
        let m=Mock{writes:vec![],reads:[Ok(Some(p)),Ok(None),Err("x".into())].into()};
        {
            let mut l=TracingLink::new(m,&mut t);
            assert_eq!(l.write(&p),Ok(()));
            assert_eq!(l.read(10),Ok(Some(p)));
            assert_eq!(l.read(10),Ok(None));
            assert_eq!(l.read(10),Err("x".into()));
            assert_eq!(l.inner.writes,vec![p]);
            assert!(l.inner.reads.is_empty());
        }
        assert!(t.body.contains(&format!("TX {}",protocol::hex(&p))));
        assert!(t.body.contains(&format!("RX {}",protocol::hex(&p))));
        assert!(t.body.contains("RX timeout/no report"));
        assert!(t.body.contains("RX error: x"));
    }
    #[test]fn identifies_exact_mixed_open_for_recovery_log(){
        let mut packet=[0;33];packet[..8].copy_from_slice(&[5,0x27,0xfa,0x46,0,0,0x13,0xee]);
        let mut altered=packet;altered[32]=1;
        let mut t=Trace::new();
        {let mut l=TracingLink::new(Mock{writes:vec![],reads:[Ok(Some(altered))].into()},&mut t);l.read(10).unwrap();}
        assert!(!t.saw_mixed_open());
        {let mut l=TracingLink::new(Mock{writes:vec![],reads:[Ok(Some(packet))].into()},&mut t);l.read(10).unwrap();}
        assert!(t.saw_mixed_open());
    }
    #[test]fn identifies_additional_zero_length_open_reply(){
        let mut packet=[0;33];packet[..8].copy_from_slice(&[5,0x48,0xfa,0x46,0,0,0,0xee]);
        let mut altered=packet;altered[32]=1;
        let mut t=Trace::new();
        {let mut l=TracingLink::new(Mock{writes:vec![],reads:[Ok(Some(altered))].into()},&mut t);l.read(10).unwrap();}
        assert!(!t.saw_mixed_open());
        {let mut l=TracingLink::new(Mock{writes:vec![],reads:[Ok(Some(packet))].into()},&mut t);l.read(10).unwrap();}
        assert!(t.saw_mixed_open());
    }
    #[test]fn log_is_bounded(){
        let mut t=Trace::new();
        for _ in 0..1000{t.line(&"a".repeat(512));}
        assert!(t.truncated);
        assert!(t.body.len()<=MAX_BYTES);
    }
}
