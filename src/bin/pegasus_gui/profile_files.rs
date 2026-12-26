// Native open/save dialogs for standalone Pegasus drafts. No official .conf
// interpretation and no filesystem browsing outside an explicit user action.
use std::{ffi::{c_void,OsString},os::windows::ffi::OsStringExt,path::PathBuf,ptr::{null,null_mut}};
type H=*mut c_void;
#[repr(C)]
struct OpenFileName{
 size:u32,owner:H,instance:H,filter:*const u16,custom:*mut u16,max_custom:u32,filter_index:u32,
 file:*mut u16,max_file:u32,file_title:*mut u16,max_file_title:u32,initial_dir:*const u16,title:*const u16,
 flags:u32,file_offset:u16,file_extension:u16,default_ext:*const u16,custom_data:isize,hook:H,
 template:*const u16,reserved:H,reserved_word:u32,flags_ex:u32
}
#[link(name="comdlg32")]
extern "system"{
 fn GetOpenFileNameW(data:*mut OpenFileName)->i32;
 fn GetSaveFileNameW(data:*mut OpenFileName)->i32;
 fn CommDlgExtendedError()->u32;
}
pub unsafe fn choose(owner:H,export:bool)->Result<Option<PathBuf>,String>{choose_kind(owner,export,false)}
pub unsafe fn choose_macro(owner:H,export:bool)->Result<Option<PathBuf>,String>{choose_kind(owner,export,true)}
unsafe fn choose_kind(owner:H,export:bool,macro_file:bool)->Result<Option<PathBuf>,String>{
 let filter:Vec<u16>=if macro_file{
  if export{"Pegasus macro (*.pgmacro)\0*.pgmacro\0\0"}else{"Supported macro files (*.pgmacro;*.MSMACRO)\0*.pgmacro;*.MSMACRO\0Pegasus macro (*.pgmacro)\0*.pgmacro\0Kreo macro (*.MSMACRO)\0*.MSMACRO\0\0"}
 }else{"Pegasus draft (*.txt)\0*.txt\0All files (*.*)\0*.*\0\0"}.encode_utf16().collect();
 let title:Vec<u16>=if macro_file{
  if export{"Export selected macro to a NEW file\0"}else{"Import into the selected local macro slot\0"}
 }else if export{"Export active draft to a NEW file\0"}else{"Import a Pegasus draft\0"}.encode_utf16().collect();
 let ext:Vec<u16>=if macro_file{"pgmacro\0"}else{"txt\0"}.encode_utf16().collect();
 let mut file=vec![0u16;32768];
 if export{for (i,v) in (if macro_file{"Pegasus-macro.pgmacro"}else{"Pegasus-profile.txt"}).encode_utf16().enumerate(){file[i]=v;}}
 let mut data=OpenFileName{size:std::mem::size_of::<OpenFileName>() as u32,owner,instance:null_mut(),filter:filter.as_ptr(),custom:null_mut(),max_custom:0,filter_index:1,file:file.as_mut_ptr(),max_file:file.len() as u32,file_title:null_mut(),max_file_title:0,initial_dir:null(),title:title.as_ptr(),flags:0x02000000|0x80000|8|0x800|0x4|if export{0}else{0x1000},file_offset:0,file_extension:0,default_ext:ext.as_ptr(),custom_data:0,hook:null_mut(),template:null(),reserved:null_mut(),reserved_word:0,flags_ex:0};
 let success=if export{GetSaveFileNameW(&mut data)}else{GetOpenFileNameW(&mut data)};
 if success==0{let err=CommDlgExtendedError();return if err==0{Ok(None)}else{Err(format!("File dialog error (0x{err:X})."))};}
 let n=file.iter().position(|v|*v==0).ok_or("Invalid file path.")?;
 Ok(Some(PathBuf::from(OsString::from_wide(&file[..n]))))
}
