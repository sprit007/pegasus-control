use crate::fixtures;
pub type Report = [u8; 33];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair { pub tx: Report, pub rx: Report }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Wired, Wireless }
impl Mode {
    pub fn pid(self) -> u16 { match self { Self::Wired => 0xfb01, Self::Wireless => 0xfa02 } }
    pub fn release(self) -> u16 { match self { Self::Wired => 0x0501, Self::Wireless => 0x0123 } }
    pub fn product(self) -> &'static str { match self { Self::Wired => "MS969WB", Self::Wireless => "Wireless Receiver" } }
}
pub const VID: u16 = 0x248a;
pub const STATUS_REQUEST: Report = [5,0x24,0xfa,0x48,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
pub const DESCRIPTOR: &[u8] = &[0x05,0x01,0x09,0x00,0xa1,0x01,0x85,0x05,0x09,0x01,0x15,0x00,0x26,0xff,0x00,0x75,0x08,0x95,0x20,0x81,0x02,0x09,0x02,0x15,0x00,0x26,0xff,0x00,0x75,0x08,0x95,0x20,0x91,0x02,0xc0];
pub fn checksum(p: &Report) -> u8 { p[2..8].iter().fold(0u8, |a,b| a.wrapping_add(*b)) ^ 0x66 }
pub fn valid(p: &Report) -> bool { p[0]==5 && p[2]==0xfa && p[1]==checksum(p) }
pub fn hex(p: &[u8]) -> String { p.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ") }
pub fn report(buf: &[u8]) -> Option<Report> {
    if buf.len()<33 || buf[33..].iter().any(|b| *b!=0) { return None; }
    buf[..33].try_into().ok()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power { WirelessActive, ReceiverOnly, UsbPowered }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Status { pub power: Power, pub raw: Option<u16>, pub flag7: u8 }
impl Status {
    /// Diagnostic, protocol-derived millivolts; not a calibrated voltmeter.
    /// Raw 50 is a known wired placeholder, not a voltage.
    pub fn millivolts(self) -> Option<f64> {
        self.raw.filter(|n| *n!=50).map(|n| f64::from(n)*4.125)
    }
    /// Kreo 0.2.6 wireless display bands, decoded from its battery handler.
    /// Full threshold defaults to 4200 mV (BatteryFull INI setting).
    /// This estimates charge from voltage; it is not calibrated state of charge.
    pub fn kreo_battery_band(self) -> Option<u8> {
        if self.power!=Power::WirelessActive { return None; }
        let raw=self.raw.filter(|n| *n!=0 && *n!=50)?;
        // Exact integer equivalent of raw * 990 / 240 mV.
        let scaled=u32::from(raw)*990;
        Some([(4200,100),(4100,90),(4000,80),(3900,70),(3800,60),
            (3700,50),(3500,40),(3400,30),(3200,20)]
            .into_iter().find(|(mv,_)|scaled>=mv*240).map_or(10,|(_,pct)|pct))
    }
}
pub fn parse_status(p: &Report, mode: Mode) -> Option<Status> {
    if p[0]!=5 || p[2]!=0xfa || p[3]!=0x48 || p[8..11]!=[1,0xfb,7] ||
        p[11..].iter().any(|&x| x!=0) || p[7]>1 ||
        p[6]!=u8::from(mode==Mode::Wired) { return None; }
    // Wireless status flag changes may not update the checksum; only accept
    // variants actually observed, not arbitrary packet corruption.
    let flag_variant=mode==Mode::Wireless && p[1]=={
        let mut base=*p; base[7]=0; checksum(&base)
    };
    if !valid(p) && !flag_variant { return None; }
    let raw=u16::from_le_bytes([p[4],p[5]]);
    let power=match (mode,raw) {
        (Mode::Wireless,0)=>Power::ReceiverOnly,
        (Mode::Wireless,_)=>Power::WirelessActive,
        (Mode::Wired,_)=>Power::UsbPowered,
    };
    Some(Status{power,raw: if raw==0 {None} else {Some(raw)},flag7:p[7]})
}
/// Observed joint notification, not a startup query or a configuration ACK.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub struct LiveEvent {pub dpi:u8,pub effect:u8}
pub fn live_event(p:&Report)->Option<LiveEvent>{
    if valid(p) && p[3]==0x49 && p[4]==0 && p[5]<6 &&
        p[6]==1 && (1..=10).contains(&p[7]) &&
        p[8..].iter().all(|&x|x==0) {Some(LiveEvent{dpi:p[5],effect:p[7]})}else{None}
}
pub fn dpi_event(p:&Report)->Option<u8>{live_event(p).map(|e|e.dpi)}
pub const fn rate_code(hz:u16)->Option<u8>{ match hz {125=>Some(8),250=>Some(4),500=>Some(2),1000=>Some(1),_=>None} }
pub fn baseline(mode:Mode)->&'static [Pair] { match mode { Mode::Wired=>&fixtures::WIRED,Mode::Wireless=>&fixtures::WIRELESS } }
/// Exact/derived nine-report shared-group replay, tested on hardware at 500/1000.
/// Deliberately not a polling-only write: the other group 01 fields also change.
pub fn polling_replay(mode:Mode,hz:u16)->Result<Vec<Pair>,String>{
    if !matches!(hz,500|1000) { return Err("Hardware replay limited to tested 500/1000 Hz".into()); }
    let mut plan:Vec<_>=baseline(mode).iter().copied().filter(|p|matches!(p.tx[3],1|0x40|0x46)).collect();
    let code=rate_code(hz).unwrap();
    for p in &mut plan { if p.tx[3]==1 && p.tx[4]==0 {p.tx[19]=code;p.rx[19]=code;} }
    Ok(plan)
}
pub trait Link {
    fn write(&mut self, p:&Report)->Result<(),String>;
    fn read(&mut self, timeout_ms:i32)->Result<Option<Report>,String>;
}
// Observed in the official DPI capture: a second reply for offset zero
// arrives while waiting for the first DPI stage record. It is NOT that
// stage's acknowledgement. Accept only this exact extra report, only
// after the genuine count ACK and in the matching wireless context.
fn extra_dpi_count_reply(p:&Report,mode:Mode,expected:Option<&Report>,prior:&[Report])->bool{
    let mut extra=[0u8;33];
    extra[..9].copy_from_slice(&[5,0x67,0xfa,2,0,0,5,0,6]);
    let mut count=[0u8;33];
    count[..9].copy_from_slice(&[5,0x9b,0xfa,2,0,0,1,0,6]);
    mode==Mode::Wireless && *p==extra && prior.contains(&count) &&
        expected.is_some_and(|e|e[2..8]==[0xfa,2,1,0,5,0])
}
// Stage 36.4 captured an exact mixed reply immediately after the genuine
// opener: 46/00 header, group-01 length and EE marker, zero payload.
// It is not an acknowledgement of group 01. Observe at most one extra
// report of this exact shape in this exact context; require a subsequent
// byte-for-byte group-01 ACK before sending any more settings.
pub fn mixed_open_report(p:&Report)->bool{
    p[..8]==[5,0x27,0xfa,0x46,0,0,0x13,0xee] && p[8..].iter().all(|b|*b==0)
}
fn mixed_open_context(p:&Report,mode:Mode,expected:Option<&Report>,prior:&[Report])->bool{
    let mut opener=[0;33];opener[..4].copy_from_slice(&[5,0x26,0xfa,0x46]);
    mode==Mode::Wireless && prior==[opener] && mixed_open_report(p) &&
        expected.is_some_and(|e|e[..8]==[5,0x68,0xfa,1,0,0,0x13,0])
}
// Stage 36.15: the wireless receiver sent the normal exact opener, then
// this additional zero-length opener reply with EE after the first group-03
// data write. Its header cannot acknowledge ANY settings group. Only observe
// it after the real opener and while awaiting a known first settings ACK.
pub fn alternate_open_report(p:&Report)->bool{
    p[..8]==[5,0x48,0xfa,0x46,0,0,0,0xee]&&p[8..].iter().all(|b|*b==0)
}
fn alternate_open_context(p:&Report,mode:Mode,expected:Option<&Report>,prior:&[Report])->bool{
    let mut opener=[0;33];opener[..4].copy_from_slice(&[5,0x26,0xfa,0x46]);
    mode==Mode::Wireless&&prior==[opener]&&alternate_open_report(p)&&
        expected.is_some_and(|e|matches!(e[..8],
            [5,0x68,0xfa,1,0,0,0x13,0]|
            [5,0x9b,0xfa,2,0,0,1,0]|
            [5,0x99,0xfa,3,0,0,2,0]))
}
// Stage 36.14 trace: a fully acknowledged group-05 data report was
// repeated while awaiting the immediately following macro chunk, with
// nonzero bytes only outside its 20-byte payload. This is NOT the current
// ACK. Allow one such intermediate report per wait, wireless data only,
// and still require the next exact, full 33-byte reply.
fn padded_macro_duplicate(p:&Report,mode:Mode,expected:Option<&Report>,prior:&[Report])->bool{
    let (Some(next),Some(last))=(expected,prior.last())else{return false;};
    let offset=|r:&Report|u16::from_le_bytes([r[4],r[5]]);
    let data_ack=|r:&Report|valid(r)&&r[3]==5&&r[6]==20&&r[7]==0;
    mode==Mode::Wireless&&data_ack(p)&&data_ack(last)&&data_ack(next)&&
        offset(last)%20==0&&offset(last)<580&&offset(last)+20==offset(next)&&
        last[28..].iter().all(|b|*b==0)&&next[28..].iter().all(|b|*b==0)&&
        p[..28]==last[..28]&&p[28..]!=last[28..]
}
fn read_until_for<L:Link>(link:&mut L, mode:Mode, expected:Option<&Report>, prior:&[Report], timeout_ms:u64)->Result<Option<Report>,String>{
    let deadline=std::time::Instant::now()+std::time::Duration::from_millis(timeout_ms);
    let mut opening_extra_seen=false;
    let mut padded_macro_seen=false;
    loop{
        let remaining=deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero(){
            if opening_extra_seen{return Err("Extra opening reply received; no exact settings acknowledgement followed. Stopped without retry".into());}
            if padded_macro_seen{return Err("Duplicate macro reply received; no exact next macro acknowledgement followed. Stopped without retry".into());}
            return Ok(None);
        }
        let Some(p)=link.read(remaining.as_millis().max(1) as i32)? else {
            if opening_extra_seen{return Err("Extra opening reply received; no exact settings acknowledgement followed. Stopped without retry".into());}
            if padded_macro_seen{return Err("Duplicate macro reply received; no exact next macro acknowledgement followed. Stopped without retry".into());}
            return Ok(None)
        };
        if expected==Some(&p) { return Ok(Some(p)) }
        if expected.is_none() {
            // Receiver sometimes echoes the read-only request while reconnecting.
            // This is not battery data or an acknowledgement of a settings write.
            if p==STATUS_REQUEST {continue;}
            if parse_status(&p,mode).is_some(){return Ok(Some(p))}
        }
        if !opening_extra_seen&&(mixed_open_context(&p,mode,expected,prior)||alternate_open_context(&p,mode,expected,prior)){
            opening_extra_seen=true;continue;
        }
        if !padded_macro_seen&&padded_macro_duplicate(&p,mode,expected,prior){padded_macro_seen=true;continue;}
        if parse_status(&p,mode).is_some() || live_event(&p).is_some() || prior.contains(&p) || extra_dpi_count_reply(&p,mode,expected,prior) {continue;}
        return Err(format!("Unexpected reply: {}",hex(&p)));
    }
}
fn read_until<L:Link>(link:&mut L,mode:Mode,expected:Option<&Report>,prior:&[Report])->Result<Report,String>{
    read_until_for(link,mode,expected,prior,3000)?.ok_or_else(||"Timeout; stopped without retry".into())
}
// Captured vendor wireless opener: no settings payload. In the Stage 36
// reliability capture the official software sent up to six copies while
// waiting for the first exact reply. Never repeat payload/commit/close.
fn wireless_open(pair:&Pair)->bool{
    let mut opener=[0;33];opener[..4].copy_from_slice(&[5,0x26,0xfa,0x46]);
    pair.tx==opener && pair.rx==opener
}
const OPEN_ATTEMPTS:usize=6;
const OPEN_WAIT_MS:u64=250;
fn open_wireless<L:Link>(link:&mut L,p:&Pair,mut log:impl FnMut(&str))->Result<Report,String>{
    for attempt in 1..=OPEN_ATTEMPTS{
        if attempt>1{log(&format!("Opening handshake retry {attempt}/{OPEN_ATTEMPTS} (no settings sent)"));}
        link.write(&p.tx)?;
        // A transport error or unexpected reply ends the transaction; only
        // a silent timeout permits repeating this exact opener.
        if let Some(r)=read_until_for(link,Mode::Wireless,Some(&p.rx),&[],OPEN_WAIT_MS)?{return Ok(r);}
    }
    Err("Opening handshake timed out; no settings payload sent".into())
}
// Vendor nine-packet shared-group transactions: immediate after opener and
// group-01 data ACK, then roughly 10 ms during group-40 and final close.
// Leave other groups and wired timing unchanged.
fn shared_wireless(mode:Mode,plan:&[Pair])->bool{
    mode==Mode::Wireless && plan.len()==9 && wireless_open(&plan[0]) &&
    plan.iter().map(|p|p.tx[3]).eq([0x46,1,1,0x40,0x40,0x40,0x40,0x40,0x46])
}
// The official 14-report lighting path has a separate pacing pattern.
fn lighting_wireless(mode:Mode,plan:&[Pair])->bool{
    mode==Mode::Wireless && plan.len()==14 && wireless_open(&plan[0]) &&
    plan.iter().map(|p|(p.tx[3],p.tx[4])).eq([
        (0x46,0),(1,0),(1,0x7f),(4,0),(4,0x18),(4,0x30),(4,0x48),(4,0x7f),
        (0x40,0xf3),(0x40,0xf3),(0x40,0xf3),(0x40,0xf3),(0x40,0xf3),(0x46,1)])
}
fn replay_delay_ms(shared:bool,lighting:bool,index:usize)->u64{
    if lighting{match index{0|1|3=>0,2=>12,4=>20,5..=12=>10,_=>15}}
    else if shared{match index{0|1=>0,2..=7=>10,_=>15}}else{15}
}
pub fn query<L:Link>(link:&mut L,mode:Mode)->Result<Status,String>{
    link.write(&STATUS_REQUEST)?;
    parse_status(&read_until(link,mode,None,&[])?,mode).ok_or_else(||"Invalid status".into())
}
pub fn replay_polling<L:Link>(link:&mut L,mode:Mode,hz:u16,log:impl FnMut(&str))->Result<(),String>{
    let plan=polling_replay(mode,hz)?;
    replay_plan(link,mode,&plan,log)
}
// Only crate-internal callers may pass a generated plan. Validate every pair
// before opening the write transaction, not after earlier packets were sent.
pub(crate) fn replay_plan<L:Link>(link:&mut L,mode:Mode,plan:&[Pair],mut log:impl FnMut(&str))->Result<(),String>{
    if plan.is_empty() || plan.iter().any(|p|!valid(&p.tx)||!valid(&p.rx)){
        return Err("Invalid generated plan; no settings sent".into());
    }
    let s=query(link,mode)?;
    if s.power==Power::ReceiverOnly {return Err("Receiver connected, mouse unavailable. No settings sent.".into());}
    let shared=shared_wireless(mode,plan);
    let lighting=lighting_wireless(mode,plan);
    let mut prior=Vec::with_capacity(plan.len());
    for (i,p) in plan.iter().enumerate(){
        log(&format!("{:02}/{} TX {}",i+1,plan.len(),hex(&p.tx)));
        let response=if i==0 && mode==Mode::Wireless && wireless_open(p){
            open_wireless(link,p,&mut log)
        }else{
            link.write(&p.tx)?;
            read_until(link,mode,Some(&p.rx),&prior)
        }.map_err(|e|format!("Packet {}/{}: {e}\nExpected: {}",i+1,plan.len(),hex(&p.rx)))?;
        log(&format!("       RX {}",hex(&response)));
        prior.push(response);
        let delay=replay_delay_ms(shared,lighting,i);
        if delay!=0{std::thread::sleep(std::time::Duration::from_millis(delay));}
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn status(raw:u16,mode:Mode,flag:u8)->Report{
        let mut p=STATUS_REQUEST;p[4..6].copy_from_slice(&raw.to_le_bytes());p[6]=u8::from(mode==Mode::Wired);
        p[7]=flag;p[8..11].copy_from_slice(&[1,0xfb,7]);p[1]=checksum(&p);p
    }
    #[test] fn captured_joint_events_and_strict_validation(){
        // Exact captured checksums: six DPI events, ten LED changes, five interleaved.
        let rows=[(0x21,2,1),(0x2e,3,1),(0x2f,4,1),(0x2c,5,1),(0x23,0,1),(0x20,1,1),
            (0x21,1,2),(0x2e,1,3),(0x2f,1,4),(0x2c,1,5),
            (0x2d,1,6),(0x2a,1,7),(0x2b,1,8),(0x28,1,9),(0x29,1,10),(0x20,1,1),
            (0x20,1,1),(0x21,1,2),(0x2e,2,2),(0x2f,2,3),(0x2c,3,3)];
        for (cs,dpi,effect) in rows{
            let mut p=[0;33];p[..8].copy_from_slice(&[5,cs,0xfa,0x49,0,dpi,1,effect]);
            assert_eq!(live_event(&p),Some(LiveEvent{dpi,effect}));
            assert_eq!(dpi_event(&p),Some(dpi));
        }
        let mut p=[0;33];p[..8].copy_from_slice(&[5,0x21,0xfa,0x49,0,1,1,2]);
        for (index,value) in [(0,6),(2,0xfb),(3,0x4a),(4,1),(5,6),(6,2),(7,0),(7,11),(8,1),(32,1)]{
            let mut bad=p;bad[index]=value;bad[1]=checksum(&bad);
            assert_eq!(live_event(&bad),None);
        }
        p[1]^=1;assert_eq!(live_event(&p),None);
    }
    #[test] fn joint_event_can_never_replace_an_ack(){
        let plan=polling_replay(Mode::Wireless,500).unwrap();
        let s=status(1004,Mode::Wireless,0);
        let mut event=[0;33];event[..8].copy_from_slice(&[5,0x21,0xfa,0x49,0,1,1,2]);
        let mut h=Mock{responses:[s,event,[0;33]].into(),sent:vec![]};
        assert!(replay_plan(&mut h,Mode::Wireless,&plan,|_|{}).is_err());
        assert_eq!(h.sent.len(),2);
        let mut responses=vec![s,event];responses.extend(plan.iter().map(|p|p.rx));
        let mut h=Mock{responses:responses.into(),sent:vec![]};
        replay_plan(&mut h,Mode::Wireless,&plan,|_|{}).unwrap();
        assert_eq!(h.sent.len(),plan.len()+1);
    }
    #[test] fn threshold_and_placeholder(){
        for (raw,pct) in [(993,80),(994,90),(1018,90),(1019,100)]{
            assert_eq!(parse_status(&status(raw,Mode::Wireless,0),Mode::Wireless).unwrap().kreo_battery_band(),Some(pct));
        }
        assert!(parse_status(&STATUS_REQUEST,Mode::Wireless).is_none());
        let s=parse_status(&status(50,Mode::Wired,0),Mode::Wired).unwrap();
        assert_eq!(s.power,Power::UsbPowered);assert_eq!(s.millivolts(),None);
        let mut zero=status(0,Mode::Wireless,0);zero[7]=1;
        assert_eq!(parse_status(&zero,Mode::Wireless).unwrap().power,Power::ReceiverOnly);
    }
    #[test] fn all_battery_boundaries(){
        for (raw,pct) in [(1019,100),(994,90),(970,80),(946,70),(922,60),
            (897,50),(849,40),(825,30),(776,20)]{
            for (r,expected) in [(raw,pct),(raw-1,pct-10)]{
                assert_eq!(parse_status(&status(r,Mode::Wireless,0),Mode::Wireless)
                    .unwrap().kreo_battery_band(),Some(expected));
            }
        }
        for (r,m) in [(0,Mode::Wireless),(50,Mode::Wireless),(50,Mode::Wired),(1042,Mode::Wired)]{
            assert_eq!(parse_status(&status(r,m,0),m).unwrap().kreo_battery_band(),None);
        }
    }
    #[test] fn captured_pairs(){
        for mode in [Mode::Wired,Mode::Wireless]{
            for hz in [500,1000]{
                let p=polling_replay(mode,hz).unwrap();
                assert_eq!(p.len(),9);assert!(p.iter().all(|p|valid(&p.tx)&&valid(&p.rx)));
            }
        }
        assert_eq!(polling_replay(Mode::Wired,1000).unwrap().as_slice(),&fixtures::WIRED_1000_PARTIAL);
    }
    struct Mock { responses:std::collections::VecDeque<Report>, sent:Vec<Report> }
    impl Link for Mock{
        fn write(&mut self,p:&Report)->Result<(),String>{self.sent.push(*p);Ok(())}
        fn read(&mut self,_:i32)->Result<Option<Report>,String>{Ok(self.responses.pop_front())}
    }
    #[test] fn query_ignores_only_exact_status_echo(){
        let s=status(994,Mode::Wireless,0);
        let mut h=Mock{responses:[STATUS_REQUEST,STATUS_REQUEST,s].into(),sent:vec![]};
        assert_eq!(query(&mut h,Mode::Wireless).unwrap().raw,Some(994));
        assert_eq!(h.sent,vec![STATUS_REQUEST]);
        let mut bad=STATUS_REQUEST;bad[11]=1;
        let mut h=Mock{responses:[bad,s].into(),sent:vec![]};
        assert!(query(&mut h,Mode::Wireless).is_err());
        assert_eq!(h.sent.len(),1);
    }
    #[test] fn echo_is_not_configuration_ack(){
        let s=status(994,Mode::Wireless,0);
        let mut h=Mock{responses:[STATUS_REQUEST,s,STATUS_REQUEST].into(),sent:vec![]};
        assert!(replay_polling(&mut h,Mode::Wireless,500,|_|{}).is_err());
        assert_eq!(h.sent.len(),2);
    }
    #[test] fn exact_extra_dpi_count_only(){
        let p=crate::settings::preview(Mode::Wireless,&crate::settings::Draft::default(),crate::settings::Group::Dpi,None).unwrap();
        let count=p[1].rx;let expected=p[2].rx;
        let mut extra=[0u8;33];extra[..9].copy_from_slice(&[5,0x67,0xfa,2,0,0,5,0,6]);
        assert!(extra_dpi_count_reply(&extra,Mode::Wireless,Some(&expected),&[count]));
        assert!(!extra_dpi_count_reply(&extra,Mode::Wireless,Some(&expected),&[]));
        assert!(!extra_dpi_count_reply(&extra,Mode::Wired,Some(&expected),&[count]));
        let mut corrupt=extra;corrupt[9]=1;
        assert!(!extra_dpi_count_reply(&corrupt,Mode::Wireless,Some(&expected),&[count]));
        let s=status(1004,Mode::Wireless,0);
        let mut replies=vec![s,p[0].rx,count,extra];
        replies.extend(p[2..].iter().map(|x|x.rx));
        let mut h=Mock{responses:replies.into(),sent:vec![]};
        replay_plan(&mut h,Mode::Wireless,&p,|_|{}).unwrap();
        assert_eq!(h.sent.len(),18);
        let mut h=Mock{responses:[s,p[0].rx,count,corrupt].into(),sent:vec![]};
        assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());
        assert_eq!(h.sent.len(),4);
        let mut rejected=p[p.len()-2].rx;rejected[7]=0xdd;
        let mut replies=vec![s];replies.extend(p[..p.len()-2].iter().map(|x|x.rx));replies.push(rejected);
        let mut h=Mock{responses:replies.into(),sent:vec![]};
        assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());
        assert_eq!(h.sent.len(),p.len()); // no close/write after rejection
    }
    struct Script{responses:std::collections::VecDeque<Result<Option<Report>,String>>,sent:Vec<Report>}
    impl Link for Script{
        fn write(&mut self,p:&Report)->Result<(),String>{self.sent.push(*p);Ok(())}
        fn read(&mut self,_:i32)->Result<Option<Report>,String>{self.responses.pop_front().expect("unexpected read")}
    }
    #[test] fn wireless_opener_retries_only_silence_and_requires_exact_ack(){
        let plan=polling_replay(Mode::Wireless,500).unwrap();
        let s=status(994,Mode::Wireless,0);
        let mut replies=vec![Ok(Some(s))];
        replies.extend((0..5).map(|_|Ok(None)));
        replies.extend(plan.iter().map(|p|Ok(Some(p.rx))));
        let mut h=Script{responses:replies.into(),sent:vec![]};
        replay_plan(&mut h,Mode::Wireless,&plan,|_|{}).unwrap();
        assert_eq!(&h.sent[1..7],&[plan[0].tx;6]);
        assert_eq!(&h.sent[7..],plan[1..].iter().map(|p|p.tx).collect::<Vec<_>>().as_slice());
        assert!(h.responses.is_empty());
        let mut replies=vec![Ok(Some(s))];replies.extend((0..6).map(|_|Ok(None)));
        let mut h=Script{responses:replies.into(),sent:vec![]};
        assert!(replay_plan(&mut h,Mode::Wireless,&plan,|_|{}).unwrap_err().contains("no settings payload sent"));
        assert_eq!(h.sent.len(),7);
        for response in [Ok(Some([0;33])),Err("transport failed".into())]{
            let mut h=Script{responses:[Ok(Some(s)),response].into(),sent:vec![]};
            assert!(replay_plan(&mut h,Mode::Wireless,&plan,|_|{}).is_err());assert_eq!(h.sent.len(),2);
        }
    }
    #[test] fn never_retry_data_or_close_or_accept_dd(){
        let plan=polling_replay(Mode::Wireless,500).unwrap();
        let s=status(994,Mode::Wireless,0);
        let mut h=Script{responses:[Ok(Some(s)),Ok(Some(plan[0].rx)),Ok(None)].into(),sent:vec![]};
        assert!(replay_plan(&mut h,Mode::Wireless,&plan,|_|{}).is_err());assert_eq!(h.sent.len(),3);
        let mut dd=plan[7].rx;dd[7]=0xdd;
        assert!(!valid(&dd));
        for terminal in [Ok(None),Ok(Some(dd))]{
            let mut replies=vec![Ok(Some(s))];replies.extend(plan[..8].iter().map(|p|Ok(Some(p.rx))));replies.push(terminal);
            let mut h=Script{responses:replies.into(),sent:vec![]};
            assert!(replay_plan(&mut h,Mode::Wireless,&plan,|_|{}).is_err());assert_eq!(h.sent.len(),10);
        }
    }
    #[test] fn duplicate_opener_cannot_replace_payload_ack_and_wired_does_not_retry(){
        let p=polling_replay(Mode::Wireless,500).unwrap();
        let s=status(994,Mode::Wireless,0);
        let mut replies=vec![Ok(Some(s)),Ok(None),Ok(Some(p[0].rx)),Ok(Some(p[0].rx))];
        replies.extend(p[1..].iter().map(|p|Ok(Some(p.rx))));
        let mut h=Script{responses:replies.into(),sent:vec![]};
        replay_plan(&mut h,Mode::Wireless,&p,|_|{}).unwrap();assert_eq!(h.sent.len(),11);
        let mut h=Script{responses:[Ok(Some(s)),Ok(None),Ok(Some(p[0].rx)),Ok(Some(p[0].rx)),Ok(None)].into(),sent:vec![]};
        assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());assert_eq!(h.sent.len(),4);
        let p=polling_replay(Mode::Wired,500).unwrap();
        let mut h=Script{responses:[Ok(Some(status(50,Mode::Wired,0))),Ok(None)].into(),sent:vec![]};
        assert!(replay_plan(&mut h,Mode::Wired,&p,|_|{}).is_err());assert_eq!(h.sent.len(),2);
    }
    #[test] fn captured_pacing_is_scoped(){
        let p=polling_replay(Mode::Wireless,500).unwrap();
        assert!(shared_wireless(Mode::Wireless,&p));assert!(!shared_wireless(Mode::Wired,&p));
        assert!(!shared_wireless(Mode::Wireless,&p[..8]));
        assert_eq!((0..9).map(|i|replay_delay_ms(true,false,i)).collect::<Vec<_>>(),vec![0,0,10,10,10,10,10,10,15]);
        assert!((0..9).all(|i|replay_delay_ms(false,false,i)==15));
    }
    #[test] fn lighting_pacing_scoped_and_mixed_ack_rejected(){
        let d=crate::settings::Draft::default();
        let p=crate::settings::preview(Mode::Wireless,&d,crate::settings::Group::Lighting,None).unwrap();
        let dpi=crate::settings::preview(Mode::Wireless,&d,crate::settings::Group::Dpi,None).unwrap();
        assert!(lighting_wireless(Mode::Wireless,&p));assert!(!lighting_wireless(Mode::Wired,&p));
        assert!(!lighting_wireless(Mode::Wireless,&dpi));assert!(!shared_wireless(Mode::Wireless,&p));
        assert_eq!((0..14).map(|i|replay_delay_ms(false,true,i)).collect::<Vec<_>>(),vec![0,0,12,0,20,10,10,10,10,10,10,10,10,15]);
        for i in [3,7]{
            let mut mixed=p[i-1].rx;mixed[6]=p[i].rx[6];mixed[1]=checksum(&mixed);
            assert!(valid(&mixed));assert_ne!(mixed,p[i].rx);assert_ne!(mixed,p[i-1].rx);
            let mut replies=vec![Ok(Some(status(994,Mode::Wireless,0)))];
            replies.extend(p[..i].iter().map(|pair|Ok(Some(pair.rx))));replies.push(Ok(Some(mixed)));
            let mut h=Script{responses:replies.into(),sent:vec![]};
            assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());
            assert_eq!(h.sent.len(),i+2);
        }
    }
    #[test] fn mixed_open_is_only_an_intermediate_report(){
        let mut d=crate::settings::Draft::default();d.effect=crate::settings::Effect::Marbles;
        let s=status(913,Mode::Wireless,0);
        let mut mixed=[0;33];mixed[..8].copy_from_slice(&[5,0x27,0xfa,0x46,0,0,0x13,0xee]);
        assert!(valid(&mixed));assert!(mixed_open_report(&mixed));
        for group in [crate::settings::Group::Performance,crate::settings::Group::Lighting]{
            let p=crate::settings::preview(Mode::Wireless,&d,group,None).unwrap();
            let mut replies=vec![Ok(Some(s)),Ok(Some(p[0].rx)),Ok(Some(mixed))];
            replies.extend(p[1..].iter().map(|pair|Ok(Some(pair.rx))));
            let mut h=Script{responses:replies.into(),sent:vec![]};
            replay_plan(&mut h,Mode::Wireless,&p,|_|{}).unwrap();
            assert_eq!(h.sent.len(),p.len()+1);assert!(h.responses.is_empty());
            for terminal in [Ok(None),Ok(Some(mixed)),Ok(Some(p[2].rx)),Err("Transport failed".into())]{
                let mut h=Script{responses:[Ok(Some(s)),Ok(Some(p[0].rx)),Ok(Some(mixed)),terminal].into(),sent:vec![]};
                assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());assert_eq!(h.sent.len(),3);
            }
            let mut altered=mixed;altered[32]=1;
            let mut h=Script{responses:[Ok(Some(s)),Ok(Some(p[0].rx)),Ok(Some(altered))].into(),sent:vec![]};
            assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());assert_eq!(h.sent.len(),3);
            assert!(!mixed_open_context(&mixed,Mode::Wired,Some(&p[1].rx),&[p[0].rx]));
            assert!(!mixed_open_context(&mixed,Mode::Wireless,Some(&p[1].rx),&[]));
            assert!(!mixed_open_context(&mixed,Mode::Wireless,Some(&p[2].rx),&[p[0].rx,p[1].rx]));
            assert!(!mixed_open_context(&mixed,Mode::Wireless,None,&[p[0].rx]));
        }
    }
    #[test] fn replay_and_stop(){
        let plan=polling_replay(Mode::Wired,500).unwrap();
        let s=status(50,Mode::Wired,0);
        let mut h=Mock{responses:std::iter::once(s).chain(plan.iter().map(|p|p.rx)).collect(),sent:vec![]};
        replay_polling(&mut h,Mode::Wired,500,|_|{}).unwrap(); assert_eq!(h.sent.len(),10);
        let mut h=Mock{responses:[s,plan[0].rx,[0;33]].into(),sent:vec![]};
        assert!(replay_polling(&mut h,Mode::Wired,500,|_|{}).is_err());assert_eq!(h.sent.len(),3);
    }
    // Recreate the exact logged movement macro and two-slot button plan.
    fn two_slot_movement_plan()->Vec<Pair>{
        use crate::{buttons,settings::{self,Draft,Group}};
        let mut d=Draft::default();
        d.macros[0].text="MOVE 100 0\nDELAY 500\nMOVE 0 100\nDELAY 500\nMOVE -100 0\nDELAY 500\nMOVE 0 -100".into();
        d.macros[1].text="PRESS A\nDELAY 100\nRELEASE A".into();
        for (i,parameter) in ["1,1","2,toggle"].into_iter().enumerate(){
            d.buttons[i]=buttons::Assignment{action:buttons::by_name("Macro").unwrap(),parameter:parameter.into()};
        }
        let p=settings::preview(Mode::Wireless,&d,Group::Buttons,None).unwrap();
        assert_eq!(p.len(),35);
        assert_eq!(p[13].rx,[0x05,0x75,0xfa,0x05,0x00,0x00,0x14,0x00,0x02,0x64,0x00,0x06,0x32,0x00,0x02,0x00,0x64,0x06,0x32,0x00,0x02,0x9c,0x00,0x06,0x32,0x00,0x02,0x00,0,0,0,0,0]);
        assert_eq!(p[14].rx[..9],[5,0x41,0xfa,5,0x14,0,0x14,0,0x9c]);
        p
    }
    fn captured_padded_macro_ack()->Report{
        [0x05,0x75,0xfa,0x05,0x00,0x00,0x14,0x00,0x02,0x64,0x00,0x06,0x32,0x00,0x02,0x00,0x64,0x06,0x32,0x00,0x02,0x9c,0x00,0x06,0x32,0x00,0x02,0x00,0x22,0x00,0x00,0x34,0x03]
    }
    #[test]fn captured_macro_padding_duplicate_requires_exact_following_reply(){
        let p=two_slot_movement_plan();let duplicate=captured_padded_macro_ack();
        let mut replies=vec![Ok(Some(status(932,Mode::Wireless,0)))];
        replies.extend(p[..14].iter().map(|pair|Ok(Some(pair.rx))));
        replies.push(Ok(Some(duplicate)));
        replies.extend(p[14..].iter().map(|pair|Ok(Some(pair.rx))));
        let mut h=Script{responses:replies.into(),sent:vec![]};
        replay_plan(&mut h,Mode::Wireless,&p,|_|{}).unwrap();
        assert_eq!(h.sent[0],STATUS_REQUEST);
        assert_eq!(h.sent[1..],p.iter().map(|pair|pair.tx).collect::<Vec<_>>());
        assert!(h.responses.is_empty());
    }
    #[test]fn macro_padding_duplicate_never_completes_or_retries_a_write(){
        let p=two_slot_movement_plan();let duplicate=captured_padded_macro_ack();
        let mut changed_current=p[14].rx;changed_current[32]=1;
        for terminal in [Ok(None),Ok(Some(duplicate)),Ok(Some(changed_current)),Ok(Some(p[15].rx)),Err("transport failed".into())]{
            let mut replies=vec![Ok(Some(status(932,Mode::Wireless,0)))];
            replies.extend(p[..14].iter().map(|pair|Ok(Some(pair.rx))));
            replies.extend([Ok(Some(duplicate)),terminal]);
            let mut h=Script{responses:replies.into(),sent:vec![]};
            assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());
            assert_eq!(h.sent[1..],p[..15].iter().map(|pair|pair.tx).collect::<Vec<_>>());
        }
    }
    #[test]fn macro_padding_exception_is_limited_to_the_previous_data_chunk(){
        let p=two_slot_movement_plan();let duplicate=captured_padded_macro_ack();
        let prior:Vec<_>=p[..14].iter().map(|pair|pair.rx).collect();
        assert!(padded_macro_duplicate(&duplicate,Mode::Wireless,Some(&p[14].rx),&prior));
        assert!(!padded_macro_duplicate(&duplicate,Mode::Wired,Some(&p[14].rx),&prior));
        assert!(!padded_macro_duplicate(&duplicate,Mode::Wireless,Some(&p[14].rx),&prior[..13]));
        assert!(!padded_macro_duplicate(&duplicate,Mode::Wireless,None,&prior));
        assert!(!padded_macro_duplicate(&duplicate,Mode::Wireless,Some(&p[15].rx),&prior));
        assert!(!padded_macro_duplicate(&duplicate,Mode::Wireless,Some(&p[33].rx),&prior));
        for i in 0..28{
            let mut corrupt=duplicate;corrupt[i]^=1;
            assert!(!padded_macro_duplicate(&corrupt,Mode::Wireless,Some(&p[14].rx),&prior));
        }
        let mut current=p[14].rx;current[28]=1;
        assert!(!padded_macro_duplicate(&current,Mode::Wireless,Some(&p[14].rx),&prior));
        // No loosened comparison of the current packet's payload/padding.
        let mut replies=vec![Ok(Some(status(932,Mode::Wireless,0)))];
        replies.extend(p[..14].iter().map(|pair|Ok(Some(pair.rx))));
        let mut invalid=duplicate;invalid[27]^=1;replies.push(Ok(Some(invalid)));
        let mut h=Script{responses:replies.into(),sent:vec![]};
        assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());assert_eq!(h.sent.len(),16);
    }

    fn captured_alternate_open()->Report{
        let mut r=[0;33];r[..8].copy_from_slice(&[5,0x48,0xfa,0x46,0,0,0,0xee]);r
    }
    #[test]fn alternate_open_and_padded_duplicate_in_same_button_transaction(){
        let p=two_slot_movement_plan();let r=captured_alternate_open();
        assert!(valid(&r));assert!(alternate_open_report(&r));
        let mut replies=vec![Ok(Some(status(926,Mode::Wireless,0))),Ok(Some(p[0].rx)),Ok(Some(r))];
        replies.extend(p[1..14].iter().map(|pair|Ok(Some(pair.rx))));
        replies.push(Ok(Some(captured_padded_macro_ack())));
        replies.extend(p[14..].iter().map(|pair|Ok(Some(pair.rx))));
        let mut h=Script{responses:replies.into(),sent:vec![]};
        replay_plan(&mut h,Mode::Wireless,&p,|_|{}).unwrap();
        assert_eq!(h.sent[0],STATUS_REQUEST);
        assert_eq!(h.sent[1..],p.iter().map(|pair|pair.tx).collect::<Vec<_>>());
        assert!(h.responses.is_empty());
    }
    #[test]fn alternate_open_cannot_replace_first_button_ack(){
        let p=two_slot_movement_plan();let r=captured_alternate_open();
        let mut altered=r;altered[32]=1;
        let mut wrong=p[1].rx;wrong[8]^=1;
        for terminal in [Ok(None),Ok(Some(r)),Ok(Some(altered)),Ok(Some(wrong)),Ok(Some(p[2].rx)),Err("transport failed".into())]{
            let replies=[Ok(Some(status(926,Mode::Wireless,0))),Ok(Some(p[0].rx)),Ok(Some(r)),terminal];
            let mut h=Script{responses:replies.into(),sent:vec![]};
            assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());
            assert_eq!(h.sent,[STATUS_REQUEST,p[0].tx,p[1].tx]);
        }
        // It cannot establish the opening handshake itself.
        let mut h=Script{responses:[Ok(Some(status(926,Mode::Wireless,0))),Ok(Some(r))].into(),sent:vec![]};
        assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());
        assert_eq!(h.sent,[STATUS_REQUEST,p[0].tx]);
    }
    #[test]fn alternate_open_is_exact_and_context_bound(){
        let r=captured_alternate_open();let d=crate::settings::Draft::default();
        for group in [crate::settings::Group::Performance,crate::settings::Group::Dpi,crate::settings::Group::Lighting,crate::settings::Group::Buttons]{
            let p=crate::settings::preview(Mode::Wireless,&d,group,None).unwrap();
            assert!(alternate_open_context(&r,Mode::Wireless,Some(&p[1].rx),&[p[0].rx]));
            assert!(!alternate_open_context(&r,Mode::Wired,Some(&p[1].rx),&[p[0].rx]));
            assert!(!alternate_open_context(&r,Mode::Wireless,Some(&p[1].rx),&[]));
            assert!(!alternate_open_context(&r,Mode::Wireless,Some(&p[2].rx),&[p[0].rx,p[1].rx]));
            assert!(!alternate_open_context(&r,Mode::Wireless,None,&[p[0].rx]));
            for i in 0..33{
                let mut altered=r;altered[i]^=1;
                assert!(!alternate_open_context(&altered,Mode::Wireless,Some(&p[1].rx),&[p[0].rx]));
            }
        }
        // Mixed-length and zero-length extra openers share the one-report budget.
        let p=polling_replay(Mode::Wireless,500).unwrap();
        let mut mixed=[0;33];mixed[..8].copy_from_slice(&[5,0x27,0xfa,0x46,0,0,0x13,0xee]);
        for extras in [[r,mixed],[mixed,r]]{
            let mut h=Script{responses:[Ok(Some(status(926,Mode::Wireless,0))),Ok(Some(p[0].rx)),Ok(Some(extras[0])),Ok(Some(extras[1]))].into(),sent:vec![]};
            assert!(replay_plan(&mut h,Mode::Wireless,&p,|_|{}).is_err());assert_eq!(h.sent.len(),3);
        }
    }

}
