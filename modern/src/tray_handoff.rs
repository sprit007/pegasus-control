//! Bounded startup acknowledgement: fallback to the old in-process tray if the
//! sidecar cannot create its own icon. Parent owns the mouse until exit.
use crate::model::Resume;
use std::{io::Read,process::{Child,Command,Stdio},sync::mpsc,time::Duration};
pub fn start(session:Resume)->Result<Child,String>{
 let exe=std::env::current_exe().map_err(|e|e.to_string())?.with_file_name("pegasus-control-tray.exe");
 if !exe.is_file(){return Err("Native tray executable not installed.".into());}
 let mut child=Command::new(&exe)
  .args(["--handoff",&std::process::id().to_string(),&session.encode()])
  .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e|e.to_string())?;
 let Some(mut stdout)=child.stdout.take()else{let _=child.kill();let _=child.wait();return Err("Native tray startup pipe unavailable.".into());};
 let (send,recv)=mpsc::channel();
 let reader=std::thread::Builder::new().name("tray-ready".into()).spawn(move||{
  let mut marker=[0u8;6];
  let ready=stdout.read_exact(&mut marker).is_ok()&&marker==*b"READY\n";
  let _=send.send(ready);
 });
 if reader.is_err(){let _=child.kill();let _=child.wait();return Err("Unable to check native tray startup.".into());}
 // Maximum delay is on the rare close-to-tray transition, not on idle ticks.
 if recv.recv_timeout(Duration::from_secs(3))!=Ok(true) || !matches!(child.try_wait(),Ok(None)){
  let _=child.kill();let _=child.wait();return Err("Native tray did not become ready; keeping the existing background window.".into());
 }
 Ok(child)
}
