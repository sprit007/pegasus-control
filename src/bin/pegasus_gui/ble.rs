//! Short-lived Windows PowerShell WinRT connection helper, only in explicit BLE mode.
use pegasus_control::bluetooth::{self,State};
use std::{os::windows::process::CommandExt,process::{Child,Command,Stdio},time::{Duration,Instant}};
pub struct Probe { child:Option<Child>, deadline:Instant }
impl Probe {
    pub fn start()->Result<Self,()> {
        let root=std::env::var_os("SystemRoot").ok_or(())?;
        let path=std::path::PathBuf::from(root).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe");
        if !path.is_absolute(){return Err(());}
        let code=bluetooth::encoded_command(include_str!("../../../tools/bluetooth-monitor.ps1"));
        let child=Command::new(path).args(["-NoLogo","-NoProfile","-NonInteractive","-EncodedCommand",&code])
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|_|())?;
        Ok(Self{child:Some(child),deadline:Instant::now()+Duration::from_secs(18)})
    }
    pub fn poll(&mut self)->Option<State>{
        let child=self.child.as_mut()?;
        match child.try_wait(){
            Ok(Some(_))=>{
                let output=self.child.take()?.wait_with_output();
                Some(match output{Ok(o) if o.status.success()&&o.stdout.len()<=128=>bluetooth::parse_result(&o.stdout),_=>State::Unavailable})
            }
            Ok(None) if Instant::now()<self.deadline=>None,
            _=>{self.cancel();Some(State::Unavailable)}
        }
    }
    fn cancel(&mut self){if let Some(mut child)=self.child.take(){let _=child.kill();let _=child.wait();}}
}
impl Drop for Probe{fn drop(&mut self){self.cancel();}}
