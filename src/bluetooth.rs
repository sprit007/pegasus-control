//! Bluetooth connection display only. No configuration mode or commands.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State { Checking, NotPaired, Ambiguous, NotConnected, Unavailable, Connected }
impl State {
    pub fn label(self)->String {
        match self {
            Self::Checking=>"Bluetooth • checking connection • read-only".into(),
            Self::NotPaired=>"Bluetooth • no paired Pegasus • pair in Windows".into(),
            Self::Ambiguous=>"Bluetooth • multiple paired Pegasus devices • read refused".into(),
            Self::NotConnected=>"Bluetooth • Pegasus not connected at check • read-only".into(),
            Self::Unavailable=>"Bluetooth • connection unavailable • read-only".into(),
            Self::Connected=>"Bluetooth • connected at last check • battery unavailable".into(),
        }
    }
}
/// Accept one exact ASCII line, no fallback to cached data or arbitrary stdout.
pub fn parse_result(bytes:&[u8])->State {
    let Ok(s)=std::str::from_utf8(bytes) else{return State::Unavailable;};
    let s=s.strip_suffix("\r\n").or_else(||s.strip_suffix('\n')).unwrap_or(s);
    match s {
        "PG24 NOT_PAIRED"=>State::NotPaired,
        "PG24 AMBIGUOUS"=>State::Ambiguous,
        "PG24 NOT_CONNECTED"=>State::NotConnected,
        "PG24 CONNECTED"=>State::Connected,
        _=>State::Unavailable,
    }
}
/// Windows PowerShell encoded command is base64 of UTF-16LE. No user input
/// becomes executable code; this encodes a fixed embedded diagnostic.
pub fn encoded_command(source:&str)->String {
    let bytes:Vec<u8>=source.encode_utf16().flat_map(u16::to_le_bytes).collect();
    const TABLE:&[u8;64]=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut result=String::with_capacity((bytes.len()+2)/3*4);
    for chunk in bytes.chunks(3){
        let n=(u32::from(chunk[0])<<16)|(u32::from(*chunk.get(1).unwrap_or(&0))<<8)|u32::from(*chunk.get(2).unwrap_or(&0));
        for (i,shift) in [18,12,6,0].into_iter().enumerate(){
            result.push(if i>chunk.len(){'='}else{TABLE[((n>>shift)&63) as usize] as char});
        }
    }
    result
}
#[cfg(test)]
mod tests{
    use super::*;
    use crate::monitor::Reading;
    #[test]fn strict_result_only(){
        assert_eq!(parse_result(b"PG24 CONNECTED\r\n"),State::Connected);
        for b in ["PG23 BATTERY 87","PG24 BATTERY 87","PG24 CONNECTED\nPG24 CONNECTED"," PG24 CONNECTED","PG24 CONNECTED ","100%","PG24 CONNECTED\n\n"]{
            assert_eq!(parse_result(b.as_bytes()),State::Unavailable,"{b:?}");
        }
        assert_eq!(parse_result(&[0xff]),State::Unavailable);
        assert_eq!(parse_result(b"PG24 NOT_PAIRED"),State::NotPaired);
        assert_eq!(parse_result(b"PG24 AMBIGUOUS"),State::Ambiguous);
        assert_eq!(parse_result(b"PG24 NOT_CONNECTED"),State::NotConnected);
    }
    #[test]fn never_authorizes_configuration_or_infers_voltage(){
        for state in [State::Checking,State::NotPaired,State::Ambiguous,State::NotConnected,State::Unavailable,State::Connected]{
            let r=Reading::Bluetooth(state);
            assert_eq!(r.mode(),None);assert!(!r.activity_eligible());
            assert!(!r.label().contains(" V"));assert!(!r.label().contains("Kreo band"));assert!(!r.label().contains('%'));
        }
        assert!(State::Connected.label().contains("battery unavailable"));
    }
    #[test]fn powershell_encoding(){
        assert_eq!(encoded_command(""),"");
        assert_eq!(encoded_command("A"),"QQA=");
        assert_eq!(encoded_command("AB"),"QQBCAA==");
        assert_eq!(encoded_command("ABC"),"QQBCAEMA");
        assert_eq!(encoded_command("é"),"6QA=");
    }
}
