// Offline mock harness for the Windows worker's real scheduling code.
// Compile using rustc --test with the core built as an rlib; no HID access.
extern crate self as pegasus_control;
extern crate pegasus_core;
pub use pegasus_core::{monitor,protocol,bluetooth};
mod transport {
    use super::{monitor::{Presence,Selection},protocol::{self,Link,Mode,Report}};
    use std::sync::atomic::{AtomicUsize,Ordering};
    pub static QUERIES:AtomicUsize=AtomicUsize::new(0);
    pub static SCANS:AtomicUsize=AtomicUsize::new(0);
    pub static OPEN_HANDLES:AtomicUsize=AtomicUsize::new(0);
    pub struct WindowsLink{pending:bool}
    impl WindowsLink{
        pub fn open(_:Mode,_:bool)->Result<Self,String>{OPEN_HANDLES.fetch_add(1,Ordering::SeqCst);Ok(Self{pending:false})}
    }
    impl Drop for WindowsLink{fn drop(&mut self){OPEN_HANDLES.fetch_sub(1,Ordering::SeqCst);}}
    pub fn presence(_:Selection)->Result<Presence,String>{SCANS.fetch_add(1,Ordering::SeqCst);Ok(Presence::One(Mode::Wireless))}
    impl Link for WindowsLink{
        fn write(&mut self,p:&Report)->Result<(),String>{
            assert_eq!(p,&protocol::STATUS_REQUEST);
            QUERIES.fetch_add(1,Ordering::SeqCst);self.pending=true;Ok(())
        }
        fn read(&mut self,_:i32)->Result<Option<Report>,String>{
            if self.pending{
                self.pending=false;
                let mut p=protocol::STATUS_REQUEST;
                p[4..6].copy_from_slice(&946u16.to_le_bytes());
                p[8..11].copy_from_slice(&[1,0xfb,7]);p[1]=protocol::checksum(&p);
                Ok(Some(p))
            }else{std::thread::sleep(std::time::Duration::from_millis(5));Ok(None)}
        }
    }
}
mod ble{
    use super::bluetooth::State;
    pub struct Probe;
    impl Probe{
        pub fn start()->Result<Self,()>{Ok(Self)}
        pub fn poll(&mut self)->Option<State>{Some(State::Connected)}
    }
}
#[path="../src/bin/pegasus_gui/live.rs"] mod live;
#[test]
fn tracked_refresh_queries_again_even_with_unchanged_status(){
    use std::{sync::{mpsc,atomic::Ordering},time::Duration};
    let worker=live::Worker::start();
    let (tx,rx)=mpsc::channel();
    worker.send.send(live::Command::RefreshTracked(tx)).unwrap();
    let before=rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let q=transport::QUERIES.load(Ordering::SeqCst);
    let scans=transport::SCANS.load(Ordering::SeqCst);
    let (tx,rx)=mpsc::channel();
    worker.send.send(live::Command::RefreshTracked(tx)).unwrap();
    let after=rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(before,after);
    assert_eq!(after.mode(),Some(protocol::Mode::Wireless));
    assert!(transport::QUERIES.load(Ordering::SeqCst)>q);
    assert!(transport::SCANS.load(Ordering::SeqCst)>scans);
    let (tx,rx)=mpsc::channel();
    worker.send.send(live::Command::Job(Box::new(move||{
        tx.send(transport::OPEN_HANDLES.load(Ordering::SeqCst)).unwrap();
    }))).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(),0);
    worker.send.send(live::Command::Select(monitor::Selection::Bluetooth)).unwrap();
    let (tx,rx)=mpsc::channel();
    worker.send.send(live::Command::RefreshTracked(tx)).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(),monitor::Reading::Bluetooth(bluetooth::State::Connected));
    assert_eq!(worker.current().reading.mode(),None);
}
