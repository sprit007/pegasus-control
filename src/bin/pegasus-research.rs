//! Bounded, diagnostic-only process. No settings/profile or firmware operations.
#[cfg(windows)]
#[path="pegasus_research/activity.rs"]
mod activity;
#[cfg(windows)]
fn run() -> Result<(),String> {
    use pegasus_control::{protocol::{self,Link,Mode},research::{classify,interpolated_percent,Incoming},transport::WindowsLink};
    use std::time::{Duration,Instant};
    let mut args:Vec<_>=std::env::args().skip(1).collect();
    let raw=args.last().is_some_and(|s|s=="--activity");
    if raw {args.pop();}
    let (mode,seconds)=match args.as_slice() {
        [s,n] => (match s.as_str() {"wireless"=>Mode::Wireless,"wired"=>Mode::Wired,_=>return Err("Use wireless or wired".into())},
            n.parse::<u64>().map_err(|_|"Duration must be 5–180 seconds")?),
        _=>return Err("Usage: pegasus-research wireless|wired SECONDS (5–180) [--activity (wireless only)]".into())
    };
    if !(5..=180).contains(&seconds) {return Err("Duration must be 5–180 seconds".into());}
    if raw && mode!=Mode::Wireless{return Err("--activity is only for the validated receiver path".into());}
    println!("Pegasus Stage 26 read-only status trace. No configuration or firmware commands.");
    println!("Close all other Pegasus software before this trace. Mode={mode:?} seconds={seconds}");
    let start=Instant::now();
    let log=|message:&str| println!("{:>8.3}s {}",start.elapsed().as_secs_f64(),message);
    // Enforce the exact same identity/descriptor and other-mode exclusion as Apply;
    // no guessed interface and no generic report write facility.
    let mut link=WindowsLink::open(mode,true)?;
    log("OPEN: identity and descriptor matched");
    let end=start+Duration::from_secs(seconds);
    let _activity=if raw {Some(activity::Activity::start(start,end)?)}else{None};
    let mut next=Instant::now();
    let mut pending:Option<Instant>=None;
    let mut events=0u32;
    let mut statuses=0u32;
    while Instant::now()<end {
        let now=Instant::now();
        if pending.is_some_and(|t|now.duration_since(t)>=Duration::from_millis(1200)) {
            log("TIMEOUT: no valid status in 1200 ms; listening until next scheduled sample");
            pending=None;
        }
        if now>=next && pending.is_none() {
            next=now+Duration::from_secs(3);
            // This is the ONLY outgoing report in this diagnostic.
            link.write(&protocol::STATUS_REQUEST)?;
            pending=Some(Instant::now());
            log("TX: known 0x48 status query");
        }
        let ms=end.saturating_duration_since(Instant::now()).as_millis().clamp(1,100) as i32;
        let Some(p)=link.read(ms)? else {continue};
        match classify(&p,mode) {
            Incoming::Echo=>log("RX: exact request echo (not status)"),
            Incoming::Status(s)=>{
                statuses+=1;
                let timing=match pending.take() {
                    Some(t)=>format!("{} ms since query (not correlated by transaction ID)",t.elapsed().as_millis()),
                    None=>"outside pending query window".to_string(),
                };
                log(&format!("RX STATUS {:?} raw={:?} voltage_mv={:?} vendor_band={:?} interpolated_estimate={:?} flag7={} | {} | {}",
                    s.power,s.raw,s.millivolts(),s.kreo_battery_band(),interpolated_percent(s),s.flag7,timing,protocol::hex(&p)));
            }
            Incoming::Event(e)=>{
                events+=1;
                log(&format!("RX EVENT dpi_index={} lighting_effect={} | {}",e.dpi,e.effect,protocol::hex(&p)));
            }
            Incoming::Other=>log(&format!("RX OTHER (not accepted as status/event) | {}",protocol::hex(&p))),
        }
    }
    log(&format!("DONE statuses={statuses} verified_events={events}; no configuration writes. Closing interface."));
    Ok(())
}
#[cfg(not(windows))]
fn run()->Result<(),String>{Err("Live HID is Windows-only".into())}
fn main(){if let Err(e)=run(){eprintln!("Stopped: {e}");std::process::exit(1);}}
