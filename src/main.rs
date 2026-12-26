use pegasus_control::{protocol::{self,Mode},settings::{self,Draft,Group}};
fn mode(s:&str)->Result<Mode,String>{match s{"wired"=>Ok(Mode::Wired),"wireless"=>Ok(Mode::Wireless),_=>Err("Use wired or wireless".into())}}
fn run()->Result<(),String>{
    let args:Vec<String>=std::env::args().skip(1).collect();
    match args.as_slice(){
        [a] if a=="list" => {
            #[cfg(windows)] {return pegasus_control::transport::list();}
            #[cfg(not(windows))] {return Err("Live HID only enabled on Windows".into());}
        }
        [a,m] if a=="status" => {
            let m=mode(m)?;
            #[cfg(windows)] {
                let mut link=pegasus_control::transport::WindowsLink::open(m,false)?;
                let s=protocol::query(&mut link,m)?;
                println!("state={:?} raw={:?} voltage_mv={:?} kreo_battery_band={:?} flag7={}",s.power,s.raw,s.millivolts(),s.kreo_battery_band(),s.flag7);
                return Ok(());
            }
            #[cfg(not(windows))] {let _=m;return Err("Live HID only enabled on Windows".into());}
        }
        [a,m,hz] if a=="preview-rate" =>{
            for p in protocol::polling_replay(mode(m)?,hz.parse().map_err(|_|"Invalid rate")?)?{
                println!("TX {} | RX {}",protocol::hex(&p.tx),protocol::hex(&p.rx));
            }
            println!("Offline preview. No device opened.");Ok(())
        }
        [a,m] if a=="preview-draft" =>{
            for g in [Group::Performance,Group::Dpi,Group::Lighting]{
                println!("{g:?}: offline template; not a device readback");
                for p in settings::preview(mode(m)?,&Draft::default(),g,None)?{
                    println!("TX {} | RX {}",protocol::hex(&p.tx),protocol::hex(&p.rx));
                }
            }Ok(())
        }
        [a,m,hz,flag] if a=="apply-rate"&&flag=="--apply"=>{
            let m=mode(m)?;let hz=hz.parse().map_err(|_|"Invalid rate")?;
            let _=protocol::polling_replay(m,hz)?;
            #[cfg(windows)] {
                println!("EXPERIMENTAL: replays captured group 01, not just polling rate. Save current settings. Close Kreo and all previous probes. Connect only the selected mode. Use touchpad. Type APPLY:");
                let mut answer=String::new();std::io::stdin().read_line(&mut answer).map_err(|e|e.to_string())?;
                if answer.trim()!="APPLY"{println!("Cancelled. No reports sent.");return Ok(());}
                let mut link=pegasus_control::transport::WindowsLink::open(m,true)?;
                protocol::replay_polling(&mut link,m,hz,|s|println!("{s}")).map_err(|e|format!("{e}; settings may be partially applied. Restore manually; do not blindly retry."))?;
                println!("All expected acknowledgements matched; verify movement polling separately.");Ok(())
            }
            #[cfg(not(windows))] {Err("Live HID only enabled on Windows".into())}
        }
        _=>{println!("Pegasus Control Rust — protocol checkpoint\n  list\n  status wired|wireless\n  preview-rate wired|wireless 500|1000\n  preview-draft wired|wireless\n  apply-rate wired|wireless 500|1000 --apply\nUse cargo test for offline tests. Apply-rate is experimental; use only after offline checks.");Ok(())}
    }
}
fn main(){if let Err(e)=run(){eprintln!("Stopped: {e}");std::process::exit(1);}}
