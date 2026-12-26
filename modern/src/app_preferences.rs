//! App-wide portable preferences, independent of mouse profiles and HID writes.
use std::{fs,io::{Read,Write,ErrorKind},path::{Path,PathBuf}};
const ON:&[u8]=b"PEGASUS-APP-1\nbackground=1\n";
const OFF:&[u8]=b"PEGASUS-APP-1\nbackground=0\n";
pub fn path(directory:&Path)->PathBuf{directory.join("PegasusControl.modern.preferences.txt")}
pub fn load_background(path:&Path)->Result<bool,String>{
 let file=match fs::File::open(path){Ok(f)=>f,Err(e) if e.kind()==ErrorKind::NotFound=>return Ok(false),Err(e)=>return Err(e.to_string())};
 let mut bytes=Vec::new();file.take(64).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
 match bytes.as_slice(){ON=>Ok(true),OFF=>Ok(false),_=>Err("Invalid application preferences.".into())}
}
pub fn save_background(path:&Path,enabled:bool)->Result<(),String>{
 let nonce=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
 let mut temp=path.to_path_buf();temp.set_extension(format!("tmp-{}-{nonce}",std::process::id()));
 let mut file=fs::OpenOptions::new().create_new(true).write(true).open(&temp).map_err(|e|e.to_string())?;
 let result=file.write_all(if enabled{ON}else{OFF}).and_then(|_|file.sync_all());drop(file);
 let result=result.and_then(|_|fs::rename(&temp,path));
 if result.is_err(){let _=fs::remove_file(&temp);}
 result.map_err(|e|e.to_string())
}
#[cfg(test)] mod tests{
 use super::*;
 fn scratch()->PathBuf{
  let path=std::env::temp_dir().join(format!("pegasus-app-pref-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  fs::create_dir(&path).unwrap();path
 }
 #[test]fn first_launch_defaults_off_and_toggle_survives_reopen(){
  let dir=scratch();let p=path(&dir);
  assert!(!load_background(&p).unwrap());
  assert!(!p.exists());
  save_background(&p,true).unwrap();assert!(load_background(&p).unwrap());
  save_background(&p,false).unwrap();assert!(!load_background(&p).unwrap());
  save_background(&p,true).unwrap();assert!(load_background(&p).unwrap());
  assert_eq!(fs::read_dir(&dir).unwrap().count(),1);fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn preferences_do_not_modify_profile_data(){
  let dir=scratch();let profile=dir.join("PegasusControl.modern.profiles.txt");
  fs::write(&profile,b"existing profile").unwrap();
  save_background(&path(&dir),true).unwrap();save_background(&path(&dir),false).unwrap();
  assert_eq!(fs::read(&profile).unwrap(),b"existing profile");fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn malformed_preferences_are_not_silently_accepted(){
  let dir=scratch();let p=path(&dir);
  fs::write(&p,b"invalid").unwrap();assert!(load_background(&p).is_err());assert_eq!(fs::read(&p).unwrap(),b"invalid");
  let mut bytes=ON.to_vec();bytes.extend_from_slice(&[b'x';64]);fs::write(&p,&bytes).unwrap();assert!(load_background(&p).is_err());
  fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn failed_save_cleans_temporary_file(){
  let dir=scratch();let p=path(&dir);fs::create_dir(&p).unwrap();
  assert!(save_background(&p,true).is_err());assert!(p.is_dir());assert_eq!(fs::read_dir(&dir).unwrap().count(),1);
  fs::remove_dir_all(dir).unwrap();
 }
}
