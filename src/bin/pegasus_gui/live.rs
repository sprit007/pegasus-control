//! One hardware worker. Monitoring and configuration jobs never overlap.
use pegasus_control::{monitor::{BatteryHistory,Presence,Reading,Selection},protocol::{self,Link,Mode,Power},transport::{self,WindowsLink}};
use pegasus_control::bluetooth::State as BleState;
use super::ble::Probe;
use std::{sync::{Arc,Mutex,mpsc::{self,Sender,Receiver,TryRecvError}},time::{Duration,Instant}};
pub enum Command{Select(Selection),Refresh(Option<Sender<Reading>>),Job(Box<dyn FnOnce()+Send>),Stop}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Snapshot{pub selection:Selection,pub reading:Reading,pub event:Option<protocol::LiveEvent>,pub battery_history:BatteryHistory}
impl Snapshot{
    fn new(selection:Selection)->Self{Self{selection,reading:if selection==Selection::Bluetooth{Reading::Bluetooth(BleState::Checking)}else{Reading::Absent},event:None,battery_history:BatteryHistory::default()}}
}
pub struct Worker{pub send:Sender<Command>,pub snapshot:Arc<Mutex<Snapshot>>,thread:Option<std::thread::JoinHandle<()>>}
impl Worker{
    pub fn start()->Self{Self::start_with(Selection::Auto)}
    pub fn start_with(selection:Selection)->Self{
        let (send,recv)=mpsc::channel();
        let snapshot=Arc::new(Mutex::new(Snapshot::new(selection)));
        let shared=snapshot.clone();
        let thread=std::thread::spawn(move||run(recv,shared,selection));
        Self{send,snapshot,thread:Some(thread)}
    }
    pub fn current(&self)->Snapshot{self.snapshot.lock().unwrap_or_else(|e|e.into_inner()).clone()}
}
impl Drop for Worker{
    fn drop(&mut self){
        let _=self.send.send(Command::Stop);
        if let Some(t)=self.thread.take(){let _=t.join();}
    }
}
fn publish(shared:&Mutex<Snapshot>,s:&Snapshot){let mut guard=shared.lock().unwrap_or_else(|e|e.into_inner());if *guard!=*s{*guard=s.clone();}}
fn observe(s:&mut Snapshot,p:&protocol::Report,m:Mode)->bool{
    if let Some(status)=protocol::parse_status(p,m){
        if status.power==Power::ReceiverOnly{s.event=None;}
        s.battery_history.observe(m,status);s.reading=Reading::Status(m,status);return true;
    }
    if let Some(event)=protocol::live_event(p){
        // Event is evidence of active stage and effect, not a startup readback.
        s.event=Some(event);
    }
    false
}
fn poll(l:&mut WindowsLink,m:Mode,s:&mut Snapshot)->Result<(),String>{
    l.write(&protocol::STATUS_REQUEST)?;
    let end=Instant::now()+Duration::from_millis(1200);
    loop{
        let remaining=end.saturating_duration_since(Instant::now());
        if remaining.is_zero(){return Err("Status timeout".into());}
        if let Some(p)=l.read(remaining.as_millis().max(1).min(150) as i32)?{
            if observe(s,&p,m){return Ok(());}
        }
    }
}
fn run(commands:Receiver<Command>,shared:Arc<Mutex<Snapshot>>,selection:Selection){
    let mut s=Snapshot::new(selection);
    let mut link:Option<(Mode,WindowsLink)>=None;
    let mut ble:Option<Probe>=None;
    let mut pending_refresh:Option<Sender<Reading>>=None;
    let mut next_scan=Instant::now();
    let mut next_poll=Instant::now();
    loop{
        let cmd=if link.is_none()&&Instant::now()<next_scan{
            match commands.recv_timeout(if ble.is_some(){Duration::from_millis(150)}else{next_scan.saturating_duration_since(Instant::now())}){
                Ok(c)=>Some(c),Err(mpsc::RecvTimeoutError::Timeout)=>None,Err(mpsc::RecvTimeoutError::Disconnected)=>return
            }
        }else{match commands.try_recv(){Ok(c)=>Some(c),Err(TryRecvError::Empty)=>None,Err(TryRecvError::Disconnected)=>return}};
        match cmd{
            Some(Command::Stop)=>return,
            Some(Command::Select(selection))=>{pending_refresh=None;ble=None;link=None;s=Snapshot::new(selection);next_scan=Instant::now();next_poll=Instant::now();publish(&shared,&s);continue;}
            Some(Command::Refresh(done))=>{
                if done.is_some(){pending_refresh=done;}
                next_scan=Instant::now();next_poll=Instant::now();
            }
            Some(Command::Job(job))=>{
                // Drop the monitoring handle BEFORE any job can open its own.
                pending_refresh=None;ble=None;link=None;s=Snapshot::new(s.selection);publish(&shared,&s);
                job();
                next_scan=Instant::now();next_poll=Instant::now();continue;
            }
            None=>{}
        }
        // Exclusive, display-only BLE branch, never reaches USB open or writes.
        if s.selection==Selection::Bluetooth{
            if let Some(probe)=ble.as_mut(){
                if let Some(result)=probe.poll(){
                    ble=None;s.reading=Reading::Bluetooth(result);
                    next_scan=Instant::now()+Duration::from_secs(60);
                    publish(&shared,&s);
                }else{
                    // Remain responsive even if Refresh arrives during a read.
                    next_scan=Instant::now()+Duration::from_millis(150);
                }
            }else if Instant::now()>=next_scan{
                s.reading=Reading::Bluetooth(BleState::Checking);publish(&shared,&s);
                match Probe::start(){
                    Ok(p)=>{ble=Some(p);next_scan=Instant::now()+Duration::from_millis(150);}
                    Err(_)=>{s.reading=Reading::Bluetooth(BleState::Unavailable);next_scan=Instant::now()+Duration::from_secs(60);publish(&shared,&s);}
                }
            }
            if ble.is_none(){
                if let Some(done)=pending_refresh.take(){let _=done.send(s.reading.clone());}
            }
            continue;
        }
        if Instant::now()>=next_scan{
            next_scan=Instant::now()+Duration::from_secs(3);
            match transport::presence(s.selection){
                Ok(Presence::One(mode))=>{
                    if link.as_ref().map(|x|x.0)!=Some(mode){
                        link=None;s.event=None;s.battery_history.clear();s.reading=Reading::Unverified(mode);
                        if let Ok(open)=WindowsLink::open(mode,false){link=Some((mode,open));next_poll=Instant::now();}
                    }
                }
                Ok(Presence::None)=>{link=None;s.reading=Reading::Absent;s.event=None;s.battery_history.clear();}
                Ok(Presence::Ambiguous)=>{link=None;s.reading=Reading::Ambiguous;s.event=None;s.battery_history.clear();}
                Err(_)=>{link=None;s.reading=Reading::ScanError;s.event=None;s.battery_history.clear();}
            }
            publish(&shared,&s);
        }
        if let Some((mode,l))=link.as_mut(){
            let mode=*mode;
            let result=if Instant::now()>=next_poll{
                next_poll=Instant::now()+Duration::from_secs(3);
                poll(l,mode,&mut s)
            }else{
                l.read(150).map(|p|{if let Some(p)=p{observe(&mut s,&p,mode);}})
            };
            if result.is_err(){link=None;s.reading=Reading::Unverified(mode);s.event=None;s.battery_history.clear();next_scan=Instant::now()+Duration::from_secs(1);}
            publish(&shared,&s);
        }
        if let Some(done)=pending_refresh.take(){let _=done.send(s.reading.clone());}
    }
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn bluetooth_snapshot_cannot_inherit_usb_authority(){
    let s=Snapshot::new(Selection::Bluetooth);
    assert_eq!(s.reading,Reading::Bluetooth(BleState::Checking));
    assert_eq!(s.reading.mode(),None);
    assert_eq!(s.event,None);
    assert!(!s.reading.activity_eligible());
 }
 #[test] fn live_dpi_not_inferred_from_battery(){
    let mut s=Snapshot::new(Selection::Auto);
    let mut status=protocol::STATUS_REQUEST;
    status[4..6].copy_from_slice(&1004u16.to_le_bytes());status[8..11].copy_from_slice(&[1,0xfb,7]);status[1]=protocol::checksum(&status);
    assert!(observe(&mut s,&status,Mode::Wireless));assert_eq!(s.event,None);
    let mut dpi=[0u8;33];dpi[..8].copy_from_slice(&[5,0,0xfa,0x49,0,3,1,1]);dpi[1]=protocol::checksum(&dpi);
    assert!(!observe(&mut s,&dpi,Mode::Wireless));assert_eq!(s.event,Some(protocol::LiveEvent{dpi:3,effect:1}));
    assert!(observe(&mut s,&status,Mode::Wireless));assert_eq!(s.event,Some(protocol::LiveEvent{dpi:3,effect:1}));
    dpi[7]=10;dpi[1]=protocol::checksum(&dpi);
    assert!(!observe(&mut s,&dpi,Mode::Wireless));assert_eq!(s.event,Some(protocol::LiveEvent{dpi:3,effect:10}));
    status[4]=0;status[5]=0;status[1]=protocol::checksum(&status);
    assert!(observe(&mut s,&status,Mode::Wireless));assert_eq!(s.event,None);assert_eq!(s.reading.mode(),None);
    assert!(s.battery_history.detail(&s.reading,true).unwrap().contains("Last report (stale)"));
    let fresh=Snapshot::new(Selection::Auto);
    assert!(fresh.battery_history.detail(&s.reading,true).unwrap().contains("Pause"));
 }
}
