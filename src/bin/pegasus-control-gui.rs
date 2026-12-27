// Native Win32 checkpoint. No web runtime or GUI framework.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#[cfg(not(windows))]
fn main() { eprintln!("Pegasus Control GUI requires Windows."); }
#[cfg(windows)]
fn main() { gui::run(); }

#[cfg(windows)]
#[path="pegasus_gui/activity_ui.rs"]
mod activity_ui;
#[cfg(windows)]
#[path="pegasus_gui/theme.rs"]
mod theme;
#[cfg(windows)]
#[path="pegasus_gui/ble.rs"]
mod ble;
#[cfg(windows)]
#[path="pegasus_gui/live.rs"]
mod live;
#[cfg(windows)]
#[path="pegasus_gui/tray.rs"]
mod tray;
#[cfg(windows)]
#[path="pegasus_gui/paste.rs"]
mod paste;
#[cfg(windows)]
#[path="pegasus_gui/record_ui.rs"]
mod record_ui;
#[cfg(windows)]
#[path="pegasus_gui/profile_files.rs"]
mod profile_files;
#[cfg(windows)]
#[path="pegasus_gui/chord_ui.rs"]
mod chord_ui;
#[cfg(windows)]
mod gui {
use pegasus_control::{protocol::{self,Mode},settings::{self,Draft,Group,COLOURS,EFFECT_ORDER}};
use pegasus_control::transport::WindowsLink;
use pegasus_control::monitor::Selection;
use super::live::{Worker,Command,Snapshot};
use super::{tray,activity_ui,theme};
use pegasus_control::{buttons as bindings,macros,macro_files,editor::{self,Parameter,Edit},profiles::{self,Bank,Store}};
#[cfg(test)] use pegasus_control::profiles::{encode_draft,decode_draft,save_at,load_at};
use std::{ffi::c_void, ptr::{null,null_mut}, sync::mpsc::{self,Receiver,Sender}};
type H = *mut c_void;
type W = usize;
type L = isize;
#[repr(C)] struct Point { x:i32,y:i32 }
#[repr(C)] struct Msg { hwnd:H,message:u32,wparam:W,lparam:L,time:u32,pt:Point,private:u32 }
#[repr(C)] struct WndClass { style:u32,proc:Option<unsafe extern "system" fn(H,u32,W,L)->L>,cls_extra:i32,wnd_extra:i32,instance:H,icon:H,cursor:H,background:H,menu:*const u16,class:*const u16 }
#[link(name="user32")]
extern "system" {
fn RegisterClassW(c:*const WndClass)->u16;
fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,cx:i32,cy:i32,parent:H,menu:H,instance:H,param:H)->H;
fn DefWindowProcW(w:H,m:u32,a:W,b:L)->L;
fn ShowWindow(w:H,cmd:i32)->i32;
fn PostMessageW(w:H,msg:u32,a:W,b:L)->i32;
fn RegisterWindowMessageW(name:*const u16)->u32;
fn SetForegroundWindow(w:H)->i32;
fn IsIconic(w:H)->i32;
fn FindWindowW(class:*const u16,title:*const u16)->H;
fn MoveWindow(w:H,x:i32,y:i32,cx:i32,cy:i32,repaint:i32)->i32;
fn UpdateWindow(w:H)->i32;
fn GetMessageW(m:*mut Msg,w:H,min:u32,max:u32)->i32;
fn TranslateMessage(m:*const Msg)->i32;
fn DispatchMessageW(m:*const Msg)->L;
fn IsDialogMessageW(w:H,m:*mut Msg)->i32;
fn PostQuitMessage(code:i32);
fn LoadCursorW(inst:H,name:*const u16)->H;
fn LoadIconW(inst:H,name:*const u16)->H;
fn SendMessageW(w:H,m:u32,a:W,b:L)->L;
fn SetWindowTextW(w:H,s:*const u16)->i32;
fn GetWindowTextW(w:H,s:*mut u16,n:i32)->i32;
fn EnableWindow(w:H,e:i32)->i32;
fn SetFocus(w:H)->H;
fn MessageBoxW(w:H,t:*const u16,c:*const u16,flags:u32)->i32;
fn SetTimer(w:H,id:W,ms:u32,cb:H)->W;
fn KillTimer(w:H,id:W)->i32;
fn GetSysColorBrush(index:i32)->H;
fn GetWindowLongPtrW(w:H,index:i32)->L;
fn SetWindowLongPtrW(w:H,index:i32,value:L)->L;
fn GetDpiForSystem()->u32;
fn SetProcessDpiAwarenessContext(context:H)->i32;
}
#[link(name="kernel32")] extern "system" {
 fn GetModuleHandleW(name:*const u16)->H;
 fn CreateMutexW(attributes:H,initial_owner:i32,name:*const u16)->H;
 fn GetLastError()->u32;
 fn CloseHandle(handle:H)->i32;
}
struct InstanceGuard(H);
impl Drop for InstanceGuard{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
#[link(name="gdi32")] extern "system" {
fn CreateFontW(height:i32,width:i32,esc:i32,orient:i32,weight:i32,italic:u32,underline:u32,strike:u32,charset:u32,out:u32,clip:u32,quality:u32,pitch:u32,face:*const u16)->H;
fn DeleteObject(o:H)->i32;
}
const CHILD:u32=0x40000000; const VISIBLE:u32=0x10000000; const TAB:u32=0x10000;
const WM_COMMAND:u32=0x111; const WM_TIMER:u32=0x113; const WM_CLOSE:u32=0x10; const WM_DESTROY:u32=2;
const WM_SIZE:u32=5; const WM_TRAY_HIDE:u32=0x8002; const WM_TRAY_EXIT:u32=0x8003; const WM_TRAY_RESTORE:u32=0x8004; const WM_MACRO_NAME_REFRESH:u32=0x8005;
static TASKBAR_CREATED:std::sync::atomic::AtomicU32=std::sync::atomic::AtomicU32::new(0);
const WINDOW_TITLE:&str=concat!("Pegasus Control — ",env!("CARGO_PKG_VERSION"));
const UNKNOWN_LIVE:&str="DPI —  ·  Lighting —";
const ID_TRAY:usize=183;
const ID_MACRO_NAME:usize=194;
const ID_MACRO_IMPORT:usize=195;const ID_MACRO_EXPORT:usize=196;const ID_MACRO_HELP:usize=197;
const ID_PROFILE_CHOICE:usize=220; const ID_PROFILE_SWITCH:usize=221; const ID_PROFILE_NEW:usize=222; const ID_PROFILE_COPY:usize=223; const ID_PROFILE_RENAME:usize=224; const ID_PROFILE_DELETE:usize=225; const ID_PROFILE_IMPORT:usize=226; const ID_PROFILE_EXPORT:usize=227;
const ID_CAPTURE:usize=230;
const ID_RECORD:usize=189; const ID_EDIT_START:usize=184; const ID_PARAM_PLAY:usize=190;
const WM_SETFONT:u32=0x30; const CB_ADDSTRING:u32=0x143; const CB_SETCURSEL:u32=0x14e; const CB_GETCURSEL:u32=0x147;
const BM_GETCHECK:u32=0xf0; const BM_SETCHECK:u32=0xf1; const EM_SETLIMITTEXT:u32=0xc5;
const ID_STATUS:usize=100; const ID_PREVIEW:usize=101; const ID_APPLY:usize=102; const ID_SAVE:usize=103; const ID_LOAD:usize=104;
const ID_ACTIVE:usize=105; const ID_EFFECT:usize=140; const ID_MODE:usize=141; const NAV:usize=200;
const ID_BIND:usize=160; const ID_CATEGORY:usize=170; const ID_MACRO:usize=180; const ID_VALIDATE_MACRO:usize=181; const ID_ADD_EVENT:usize=182;
const BUTTON_LABELS:[&str;3]=["Front side button","Rear side button","DPI button"];
const RATES:[u16;4]=[125,250,500,1000];
const PALETTE:[&str;7]=["Green","Blue","Yellow","Pink","Cyan","White","Red"];
const EFFECTS:[&str;10]=["Off","Static","Breathing","7 Color Breathing","Neon","Wave","Responsive","Go Without Trace","Yo-Yo","Marbles"];
const PAGES:[&str;6]=["Performance","DPI stages","Lighting","Buttons","Macros","Profiles"];
fn w(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
unsafe fn set(h:H,s:&str){SetWindowTextW(h,w(s).as_ptr());}
unsafe fn get(h:H)->String{let mut b=[0u16;256];let n=GetWindowTextW(h,b.as_mut_ptr(),256).max(0) as usize;String::from_utf16_lossy(&b[..n])}
unsafe fn sel(h:H)->usize{SendMessageW(h,CB_GETCURSEL,0,0).max(0) as usize}
unsafe fn choose(h:H,n:usize){SendMessageW(h,CB_SETCURSEL,n,0);}
unsafe fn list_sel(h:H)->Option<usize>{let n=SendMessageW(h,0x188,0,0);usize::try_from(n).ok()}
unsafe fn list_choose(h:H,n:usize){SendMessageW(h,0x186,n,0);}
unsafe fn list_reset(h:H){SendMessageW(h,0x184,0,0);}
unsafe fn list_add(h:H,s:&str){SendMessageW(h,0x180,0,w(s).as_ptr() as L);}
unsafe fn list_replace(h:H,i:usize,s:&str){
 // No dropdown popup exists. Update just the one entry after committing its name.
 let selected=list_sel(h);
 SendMessageW(h,0x182,i,0); // LB_DELETESTRING
 SendMessageW(h,0x181,i,w(s).as_ptr() as L); // LB_INSERTSTRING
 if let Some(n)=selected{list_choose(h,n);}
}
unsafe fn checked(h:H)->bool{SendMessageW(h,BM_GETCHECK,0,0)==1}
unsafe fn check(h:H,v:bool){SendMessageW(h,BM_SETCHECK,v as usize,0);}
unsafe fn dialog(h:H,s:&str){MessageBoxW(h,w(s).as_ptr(),w("Pegasus Control").as_ptr(),0x40);}
fn sidecar(name:&str)->Result<std::path::PathBuf,String>{let mut p=std::env::current_exe().map_err(|e|e.to_string())?;p.set_file_name(name);Ok(p)}
fn portable_path()->Result<std::path::PathBuf,String>{sidecar("PegasusControl.draft.txt")}
enum Event{Progress(String),Done(Result<String,String>)}
#[derive(Clone,Copy)]
struct ParamControls{primary:H,play:H,first:H,second:H,first_label:H,second_label:H,mods:[H;4],capture:H}
impl ParamControls{
 fn new(z:H)->Self{Self{primary:z,play:z,first:z,second:z,first_label:z,second_label:z,mods:[z;4],capture:z}}
 fn handles(self)->[H;11]{[self.primary,self.play,self.first,self.second,self.first_label,self.second_label,self.mods[0],self.mods[1],self.mods[2],self.mods[3],self.capture]}
}
struct App {
 hwnd:H,inst:H,scale:i32,page_layout:bool,font:H,heading:H,small:H,battery_font:H,page_font:H,pages:[Vec<H>;6],nav:Vec<H>, page:usize,
 status:H,battery_caption:H,battery_value:H,battery_gauge:H,log:H,mode:H,apply:H,preview:H,refresh:H,save:H,load:H,
 rate_tiles:[H;4],rate_caption:H,rate_index:std::cell::Cell<usize>,lod:H,sleep:H,scroll:H,motion:H,moveoff:H,active:H,active_apply:H,enabled:[H;6],dpi:[H;6],
 effect:H,colour_label:H,colour:H,brightness:H,speed:H,brightness_label:H,speed_label:H,
 category:[H;3],action:[H;3],parameter:[ParamControls;3],
 macro_choice:H, macro_name:H, macro_text:H, macro_validate:H, event_type:H,event_value:H,event_add:H,event_ops:[H;5],record_button:H,macro_file_ops:[H;2],macro_index:usize,
 draft:Draft,bank:Bank,store:Option<Store>,profile_choice:H,profile_name:H,profile_active:H,profile_indicator:H,profile_ops:[H;7],profile_last:H,last_apply:String,pending_apply:Option<String>,busy:Option<Receiver<Event>>,live:Worker,last:Option<Snapshot>,live_dpi:H,
 tray_checkbox:H,tray_enabled:bool,activity:activity_ui::Observer,activity_shown:bool,
}
impl App {
 unsafe fn control(&self,class:&str,title:&str,style:u32,ex:u32,id:usize,x:i32,y:i32,cx:i32,cy:i32)->H {
 let s=|v:i32|v*self.scale/96;
 let (x,y)=if self.page_layout{(x-180,y+42)}else{(x,y)};
 let ex=if class=="EDIT"{ex&!0x200}else{ex};
 let h=CreateWindowExW(ex,w(class).as_ptr(),w(title).as_ptr(),CHILD|VISIBLE|style,s(x),s(y),s(cx),s(cy),self.hwnd,id as H,self.inst,null_mut());
 if !h.is_null(){SendMessageW(h,WM_SETFONT,self.font as W,1);
    if class=="COMBOBOX"||class=="LISTBOX"||class=="EDIT"{theme::native_theme(h);}
    if class=="BUTTON"&&style&0xf==3{theme::install(h,2);}
    if class=="EDIT"{SendMessageW(h,0xd3,3,(s(7)|(s(7)<<16)) as L);theme::edit_frame(h);}
 }h
 }
 unsafe fn label(&self,title:&str,x:i32,y:i32,cx:i32,cy:i32)->H {self.control("STATIC",title,0,0,0,x,y,cx,cy)}
 unsafe fn button(&self,title:&str,id:usize,x:i32,y:i32,cx:i32)->H {self.control("BUTTON",title,TAB|0xB,0,id,x,y,cx,32)}
 unsafe fn page_label(&mut self,p:usize,title:&str,x:i32,y:i32,cx:i32,cy:i32)->H{let h=self.label(title,x,y,cx,cy);if y==79||y==83{SendMessageW(h,WM_SETFONT,self.page_font as W,1);}self.pages[p].push(h);h}
 unsafe fn combo(&mut self,p:usize,id:usize,values:&[&str],x:i32,y:i32,cx:i32)->H{
 let h=self.control("COMBOBOX","",TAB|0x3|0x200000,0,id,x,y,cx,250);
 for s in values{SendMessageW(h,CB_ADDSTRING,0,w(s).as_ptr() as L);}
 choose(h,0);self.pages[p].push(h);h
 }
 unsafe fn list(&mut self,p:usize,id:usize,x:i32,y:i32,cx:i32,cy:i32)->H{
 let h=self.control("LISTBOX","",TAB|0x1|0x100|0x200000,0,id,x,y,cx,cy);
 // Use standard Win32 selection and drawing, not owner-draw or subclassed popup controls.
 self.pages[p].push(h);h
 }
 unsafe fn edit(&mut self,p:usize,x:i32,y:i32,cx:i32)->H{
 let h=self.control("EDIT","",TAB|0x2000|0x80,0x200,0,x,y,cx,27);
 SendMessageW(h,EM_SETLIMITTEXT,5,0);self.pages[p].push(h);h
 }
 unsafe fn tick(&mut self,p:usize,label:&str,x:i32,y:i32,cx:i32)->H{
 let h=self.control("BUTTON",label,TAB|3,0,0,x,y,cx,28);self.pages[p].push(h);h
 }
 unsafe fn init(&mut self){
 let brand=self.label("Pegasus Control",24,10,222,29);SendMessageW(brand,WM_SETFONT,self.heading as W,1);
 self.mode=self.control("COMBOBOX","",TAB|3,0,ID_MODE,24,46,150,180);
 for v in ["Automatic","2.4 GHz wireless","USB wired","Bluetooth"]{SendMessageW(self.mode,CB_ADDSTRING,0,w(v).as_ptr() as L);} choose(self.mode,0);
 self.refresh=self.button("Refresh",ID_STATUS,182,43,92);
 self.status=self.label("Detecting connection…",287,12,263,42);SendMessageW(self.status,WM_SETFONT,self.small as W,1);
 self.live_dpi=self.label(UNKNOWN_LIVE,287,54,263,23);SendMessageW(self.live_dpi,WM_SETFONT,self.small as W,1);
 self.battery_caption=self.label("Battery unavailable",574,9,132,18);SendMessageW(self.battery_caption,WM_SETFONT,self.small as W,1);
 self.battery_value=self.label("—",574,26,132,29);SendMessageW(self.battery_value,WM_SETFONT,self.battery_font as W,1);
 self.battery_gauge=self.control("STATIC","",0xD,0,290,574,61,125,6);
 for (i,title) in PAGES.iter().enumerate(){let h=self.button(title,NAV+i,16+i as i32*116,83,112);SendMessageW(h,WM_SETFONT,self.small as W,1);self.nav.push(h);}
 self.profile_indicator=self.control("STATIC","",0x4000,0,0,28,535,178,24);SendMessageW(self.profile_indicator,WM_SETFONT,self.small as W,1);
 self.save=self.button("Save profile",ID_SAVE,212,529,113);
 self.load=self.button("Reload",ID_LOAD,333,529,92);
 self.tray_checkbox=self.control("BUTTON","Background mode",TAB|3,0,ID_TRAY,526,531,178,28);SendMessageW(self.tray_checkbox,WM_SETFONT,self.small as W,1);
 self.page_layout=true;
 self.page_label(0,"Performance",213,83,640,32);
 self.rate_caption=self.page_label(0,"Polling rate",213,128,230,25);
 for (i,rate) in RATES.iter().enumerate(){let h=self.button(&format!("{rate} Hz"),310+i,455+i as i32*96,121,90);self.rate_tiles[i]=h;self.pages[0].push(h);}
 self.page_label(0,"Lift-off distance (mm)",213,173,230,25);self.lod=self.combo(0,0,&["1","2"],455,169,170);
 self.page_label(0,"Sleep timer (min)",213,218,230,25);self.sleep=self.combo(0,0,&["1","2","3","4","5","6","7","8","9"],455,214,170);
 self.page_label(0,"Scroll speed (1–20)",213,263,230,25);self.scroll=self.edit(0,455,259,170);
 self.motion=self.tick(0,"Motion sync",213,307,632);
 self.moveoff=self.tick(0,"Lights off while moving",213,353,632);
 self.page_label(1,"DPI stages",213,79,620,32);
 self.page_label(1,"Enabled",213,122,110,24);self.page_label(1,"DPI",333,122,150,24);self.page_label(1,"Top LED indicator",510,122,200,24);
 for (i,col) in ["Yellow","Green","Cyan","Pink","Blue","Red"].iter().enumerate(){let y=154+37*i as i32;self.enabled[i]=self.tick(1,&format!("Stage {}",i+1),213,y,110);self.dpi[i]=self.edit(1,333,y,150);let swatch=self.control("STATIC","",0xD,0,300+i,510,y+6,15,15);self.pages[1].push(swatch);self.page_label(1,col,535,y+3,155,24);}
 self.page_label(1,"Active stage",213,390,230,25);self.active=self.combo(1,0,&["1","2","3","4","5","6"],455,386,170);
 self.active_apply=self.button("Select stage…",ID_ACTIVE,645,383,175);self.pages[1].push(self.active_apply);
 self.page_label(2,"Bottom-strip lighting",213,79,640,32);
 self.page_label(2,"Effect",213,128,230,25);self.effect=self.combo(2,ID_EFFECT,&EFFECTS,455,124,250);
 self.colour_label=self.page_label(2,"Colour preset",213,173,230,25);self.colour=self.combo(2,0,&PALETTE,455,169,250);
 self.brightness_label=self.page_label(2,"Brightness",213,218,230,25);self.brightness=self.combo(2,0,&["1","2","3"],455,214,170);
 self.speed_label=self.page_label(2,"Speed",213,263,230,25);self.speed=self.combo(2,0,&["1","2","3","4","5"],455,259,170);
 self.page_label(3,"Button assignments",213,79,640,32);
 self.page_label(3,"Button",213,128,140,24);
 self.page_label(3,"Category",355,128,140,24);
 self.page_label(3,"Action",500,128,170,24);
 let categories:Vec<&str>=bindings::CATEGORIES.iter().map(|c|c.0).collect();
 for (i,label) in BUTTON_LABELS.iter().enumerate(){
  let y=159+77*i as i32;
  self.page_label(3,label,213,y+4,140,27);
  self.category[i]=self.combo(3,ID_CATEGORY+i,&categories,355,y,140);
  self.action[i]=self.combo(3,ID_BIND+i,bindings::CATEGORIES[0].1,500,y,345);
  let primary=self.combo(3,0,&[],355,y+31,200);
  let play=self.combo(3,ID_PARAM_PLAY+i,&["Fixed loops","Hold","Toggle"],560,y+31,125);
  let first_label=self.page_label(3,"Loops",690,y+35,58,27);
  let first=self.edit(3,750,y+31,95);
  let second_label=self.page_label(3,"Delay ms",690,y+35,70,27);
  let second=self.edit(3,767,y+31,78);
  let mut mods=[null_mut();4];for (j,m) in editor::MODIFIERS.iter().enumerate(){mods[j]=self.tick(3,m,560+70*j as i32,y+31,70);}
  let capture=self.button("Capture…",ID_CAPTURE+i,735,y-2,110);self.pages[3].push(capture);
  self.parameter[i]=ParamControls{primary,play,first,second,first_label,second_label,mods,capture};
 }
 self.page_label(4,"Macro library",213,79,640,32);
 self.page_label(4,"Library",213,117,202,22);
 self.macro_choice=self.list(4,ID_MACRO,213,142,203,220);
 self.page_label(4,"Name",431,117,230,22);
 self.macro_name=self.control("EDIT","",TAB|0x80,0x200,ID_MACRO_NAME,431,142,253,27);
 SendMessageW(self.macro_name,EM_SETLIMITTEXT,40,0);self.pages[4].push(self.macro_name);
 self.macro_validate=self.button("Validate",ID_VALIDATE_MACRO,695,139,150);self.pages[4].push(self.macro_validate);
 self.macro_text=self.control("EDIT","",TAB|0x4|0x40|0x80|0x1000|0x200000|0x100000,0x200,0,431,181,414,181);
 SendMessageW(self.macro_text,EM_SETLIMITTEXT,2048,0);self.pages[4].push(self.macro_text);
 if !super::paste::install(self.macro_text){dialog(self.hwnd,"Multiline paste normalization unavailable. Use Windows CRLF text or enter events manually.");}
 self.event_type=self.combo(4,0,&["PRESS","RELEASE","DELAY","MOUSEPRESS","MOUSERELEASE","MOVE"],213,375,165);
 self.event_value=self.control("EDIT","",TAB|0x80,0x200,0,390,375,240,27);
 SendMessageW(self.event_value,EM_SETLIMITTEXT,40,0);self.pages[4].push(self.event_value);
 self.event_add=self.button("Append event",ID_ADD_EVENT,645,372,200);self.pages[4].push(self.event_add);
 for (i,label) in ["Insert above","Replace line","Delete line","Move up","Move down"].iter().enumerate(){
  self.event_ops[i]=self.button(label,ID_EDIT_START+i,213+127*i as i32,410,120);self.pages[4].push(self.event_ops[i]);
 }
 self.record_button=self.button("Record events…",ID_RECORD,213,447,155);self.pages[4].push(self.record_button);
 self.macro_file_ops=[self.button("Import…",ID_MACRO_IMPORT,380,447,145),self.button("Export…",ID_MACRO_EXPORT,537,447,145)];
 let help=self.button("Syntax help",ID_MACRO_HELP,694,447,151);self.pages[4].push(help);
 for h in self.macro_file_ops{self.pages[4].push(h);}
 self.page_label(5,"Profiles",213,79,640,32);
 self.profile_active=self.page_label(5,"",213,116,632,26);
 self.page_label(5,"Saved profiles",213,154,240,24);
 self.profile_choice=self.list(5,ID_PROFILE_CHOICE,213,181,250,242);
 self.page_label(5,"Profile name",480,154,365,24);
 self.profile_name=self.control("EDIT","",TAB|0x80,0x200,0,480,181,365,27);
 SendMessageW(self.profile_name,EM_SETLIMITTEXT,40,0);self.pages[5].push(self.profile_name);
 self.profile_ops[0]=self.button("Use selected",ID_PROFILE_SWITCH,480,222,365);
 for (i,(label,id,x,y,width)) in [("New profile",ID_PROFILE_NEW,480,266,176),("Duplicate",ID_PROFILE_COPY,668,266,177),("Rename",ID_PROFILE_RENAME,480,309,176),("Delete",ID_PROFILE_DELETE,668,309,177),("Import…",ID_PROFILE_IMPORT,480,352,176),("Export…",ID_PROFILE_EXPORT,668,352,177)].into_iter().enumerate(){
  self.profile_ops[i+1]=self.button(label,id,x,y,width);
 }
 for h in self.profile_ops{self.pages[5].push(h);}
 self.profile_last=self.page_label(5,"",480,400,365,62);
 self.page_layout=false;
 self.log=self.label("",28,577,350,38);SendMessageW(self.log,WM_SETFONT,self.small as W,1);
 self.preview=self.button("Preview packets",ID_PREVIEW,385,570,135);
 self.apply=self.button("Apply settings",ID_APPLY,528,570,176);
 self.populate();self.refresh_profiles();self.show_page(0);
 }
 unsafe fn selection(&self)->Selection{match sel(self.mode){1=>Selection::Wireless,2=>Selection::Wired,3=>Selection::Bluetooth,_=>Selection::Auto}}
 unsafe fn verified_mode(&self)->Option<Mode>{if self.selection()==Selection::Bluetooth{return None;}self.last.as_ref().filter(|s|s.selection==self.selection()).and_then(|s|s.reading.mode())}
 unsafe fn mode(&self)->Mode{match self.selection(){Selection::Wired=>Mode::Wired,Selection::Wireless=>Mode::Wireless,Selection::Auto|Selection::Bluetooth=>self.verified_mode().unwrap_or(Mode::Wireless)}}
 unsafe fn clear_header(&self,message:&str){
  set(self.status,message);set(self.battery_caption,"Battery unavailable");set(self.battery_value,"—");
  theme::battery(self.battery_gauge,None);set(self.live_dpi,UNKNOWN_LIVE);
 }
 unsafe fn update_live(&mut self){
  if self.busy.is_some(){self.activity.sync(self.hwnd,false);return;}
  let now=self.live.current();
  if now.selection!=self.selection(){self.activity.sync(self.hwnd,false);return;}
  self.activity.sync(self.hwnd,now.reading.activity_eligible());
  let recent=self.activity.fresh();
  if self.last.as_ref()==Some(&now) && self.activity_shown==recent{return;}
  self.activity_shown=recent;
  let dashboard=pegasus_control::dashboard::Dashboard::from_reading(&now.reading,&now.battery_history,recent);
  set(self.status,&dashboard.status.replace("Active status verified","Connected"));
  set(self.battery_caption,dashboard.caption);
  set(self.battery_value,&dashboard.percent.map(|n|format!("~{n}%")).unwrap_or_else(||"—".into()));
  theme::battery(self.battery_gauge,dashboard.percent);
  let text=if now.selection==Selection::Bluetooth{"DPI —  ·  Lighting —".into()}else if let Some(e)=now.event.filter(|_|now.reading.mode().is_some()){
      format!("DPI {} • {}  ·  {}",e.dpi+1,["Yellow","Green","Cyan","Pink","Blue","Red"][e.dpi as usize],EFFECTS[e.effect as usize-1])
  }else{UNKNOWN_LIVE.into()};
  set(self.live_dpi,&text);self.last=Some(now);
  self.refresh_tray();self.buttons();
 }
 fn tray_tip(&self)->String{
  if self.busy.is_some(){return "Pegasus Control • configuration in progress".into();}
  let info=self.last.as_ref().filter(|s|s.selection==unsafe{self.selection()}).map(|s|s.reading.label_with_activity(self.activity_shown)).unwrap_or_else(||"Detecting connection".into());
  format!("Pegasus Control • {info}")
 }
 unsafe fn refresh_tray(&mut self){
  if self.tray_enabled && !tray::update(self.hwnd,&self.tray_tip()){
      // Never leave a hidden window inaccessible if the shell loses its icon.
      if !tray::add(self.hwnd,&self.tray_tip()){self.disable_tray();}
  }
 }
 unsafe fn disable_tray(&mut self){
  tray::remove(self.hwnd);self.tray_enabled=false;check(self.tray_checkbox,false);
  ShowWindow(self.hwnd,9);
 }
 unsafe fn toggle_tray(&mut self){
  if checked(self.tray_checkbox){
      if !tray::add(self.hwnd,&self.tray_tip()){
          check(self.tray_checkbox,false);dialog(self.hwnd,"Unable to create the tray icon. Background mode remains off.");return;
      }
      self.tray_enabled=true;
      set(self.log,"Background enabled. Exit from tray.");
  }else{self.disable_tray();set(self.log,"Background disabled.");}
 }
 unsafe fn hide_to_tray(&mut self){
  if self.tray_enabled && self.busy.is_none(){
      // Confirm the icon still exists before hiding the window.
      self.refresh_tray();
      if self.tray_enabled{ShowWindow(self.hwnd,0);}
  }
 }
 unsafe fn restore_from_tray(&self){ShowWindow(self.hwnd,9);SetForegroundWindow(self.hwnd);}
 unsafe fn show_page(&mut self,p:usize){
 if self.page==4{self.take_macro();}
 if p==3{for i in 0..3{if bindings::name(self.selected_action(i))==Some("Macro"){let old=sel(self.parameter[i].primary);self.fill_primary(i,"Macro");choose(self.parameter[i].primary,old);}}}
 self.page=p;theme::select_page(p);theme::redraw(self.hwnd);
 for (i,items) in self.pages.iter().enumerate(){for &h in items{ShowWindow(h,if p==i{5}else{0});}}
 for &h in &self.nav{theme::redraw(h);}
 ShowWindow(self.preview,if p==5{0}else{5});ShowWindow(self.apply,if p==5{0}else{5});
 if p==5{self.refresh_profiles();}self.update_effect();for i in 0..3{self.update_parameter(i);}self.buttons();
 }
 unsafe fn buttons(&self){let idle=self.busy.is_none();for h in [self.refresh,self.mode,self.save,self.load,self.tray_checkbox]{EnableWindow(h,idle as i32);}
 EnableWindow(self.preview,(idle&&self.page<5&&self.selection()!=Selection::Bluetooth&&(self.page<3||self.mode()==Mode::Wireless)) as i32);EnableWindow(self.apply,(idle&&self.page<5&&self.verified_mode().is_some()&&(self.page<3||self.mode()==Mode::Wireless)) as i32);
 for h in [self.profile_choice,self.profile_name].into_iter().chain(self.profile_ops){EnableWindow(h,(idle&&(self.store.is_some()||h==self.profile_ops[6])) as i32);}
 for i in 0..3{EnableWindow(self.category[i],idle as i32);EnableWindow(self.action[i],idle as i32);for h in self.parameter[i].handles(){EnableWindow(h,idle as i32);}}
 for h in [self.macro_choice,self.macro_name,self.macro_text,self.macro_validate,self.event_type,self.event_value,self.event_add,self.record_button].into_iter().chain(self.event_ops).chain(self.macro_file_ops){EnableWindow(h,idle as i32);}
 for h in [self.lod,self.sleep,self.scroll,self.motion,self.moveoff,self.active,self.active_apply,self.effect,self.colour,self.brightness,self.speed].into_iter().chain(self.enabled).chain(self.dpi).chain(self.rate_tiles){EnableWindow(h,idle as i32);}
 EnableWindow(self.active_apply,(idle&&self.verified_mode().is_some()) as i32);
 set(self.apply,if !idle{"Working…"}else if self.selection()==Selection::Bluetooth{"Bluetooth read-only"}else if self.page>=3&&self.mode()==Mode::Wired{"2.4 GHz required"}else if self.page==1{"Apply DPI"}else if self.page>=3{"Apply buttons"}else{"Apply settings"});}
 unsafe fn update_effect(&self){
 let effect=EFFECT_ORDER[sel(self.effect).min(9)];let visible=self.page==2;
 let mut y=169;
 for (supported,label,control,width) in [(effect.has_colour(),self.colour_label,self.colour,250),(effect.has_brightness(),self.brightness_label,self.brightness,170),(effect.has_speed(),self.speed_label,self.speed,170)]{
  let show=visible&&supported;
  if show{let scale=|n:i32|n*self.scale/96;MoveWindow(label,scale(33),scale(y+46),scale(230),scale(25),1);MoveWindow(control,scale(275),scale(y+42),scale(width),scale(250),1);y+=45;}
  ShowWindow(label,if show{5}else{0});ShowWindow(control,if show{5}else{0});
 }
 }
 unsafe fn selected_action(&self,i:usize)->usize{bindings::category_action(sel(self.category[i]),sel(self.action[i])).unwrap_or(usize::MAX)}
 unsafe fn fill_actions(&self,i:usize,c:usize,a:usize){
 SendMessageW(self.action[i],0x14b,0,0);
 for n in bindings::CATEGORIES[c].1{SendMessageW(self.action[i],CB_ADDSTRING,0,w(n).as_ptr() as L);}
 choose(self.action[i],a);
 }
 unsafe fn fill_primary(&self,i:usize,name:&str){
 let h=self.parameter[i].primary;
 SendMessageW(h,0x14b,0,0);
 let placeholder=match name{"Macro"=>"Choose macro…","Fire Key"=>"Choose mouse button…",_=>"Choose key…"};
 SendMessageW(h,CB_ADDSTRING,0,w(placeholder).as_ptr() as L);
 if name=="Macro"{for (j,m) in self.draft.macros.iter().enumerate(){SendMessageW(h,CB_ADDSTRING,0,w(&format!("{} — {}",j+1,m.name)).as_ptr() as L);}}
 else{let list=if name=="Fire Key"{&editor::MOUSE[..]}else{editor::KEYS};for item in list{SendMessageW(h,CB_ADDSTRING,0,w(item).as_ptr() as L);}}
 choose(h,0);
 }
 unsafe fn configure_parameter(&self,i:usize,param:Option<Parameter>){
 let c=self.parameter[i];let name=bindings::name(self.selected_action(i)).unwrap_or("");
 self.fill_primary(i,name);choose(c.play,0);set(c.first,match name{"Macro"=>"1","Keyboard Repeat"=>"3",_=>""});set(c.second,if name=="Keyboard Repeat"{"100"}else{""});for h in c.mods{check(h,false);}
 match param.unwrap_or(Parameter::None){
  Parameter::Single{key}=>choose(c.primary,key+1),
  Parameter::Combo{key,mask}=>{choose(c.primary,key+1);for (j,h) in c.mods.into_iter().enumerate(){check(h,mask&(1<<j)!=0);}},
  Parameter::Fire{button,count,delay}=>{choose(c.primary,button+1);set(c.first,&count.to_string());set(c.second,&delay.to_string());},
  Parameter::Repeat{key,count,interval}=>{choose(c.primary,key+1);set(c.first,&count.to_string());set(c.second,&interval.to_string());},
  Parameter::Macro{index,play}=>{choose(c.primary,index+1);match play{macros::Playback::Loops(n)=>set(c.first,&n.to_string()),macros::Playback::Hold=>choose(c.play,1),macros::Playback::Toggle=>choose(c.play,2)}},
  Parameter::None=>{}
 }
 self.update_parameter(i);
 }
 unsafe fn update_parameter(&self,i:usize){
 let c=self.parameter[i];let name=bindings::name(self.selected_action(i)).unwrap_or("");let visible=self.page==3;
 for h in c.handles(){ShowWindow(h,0);}
 if !visible{return;}
 let can_capture=pegasus_control::chords::Kind::from_action(name).is_some();
 let sc=|v:i32|v*self.scale/96;
 MoveWindow(self.action[i],sc(320),sc(201+77*i as i32),sc(if can_capture{225}else{345}),sc(250),1);
 if can_capture{ShowWindow(c.capture,5);}
 let show=|h|{ShowWindow(h,5);};
 if bindings::ADVANCED.contains(&name){show(c.primary);}
 if name=="Combo Key"{for h in c.mods{show(h);}}
 if matches!(name,"Macro"|"Fire Key"|"Keyboard Repeat"){
  let sc=|v:i32|v*self.scale/96;let y=159+77*i as i32+31;
  let (lx,ex,ew,label)=match name{"Fire Key"=>(560,618,57,"Clicks"),"Keyboard Repeat"=>(560,618,57,"Times"),_=>(690,750,95,"Loops")};
  set(c.first_label,label);
  MoveWindow(c.first_label,sc(lx-180),sc(y+46),sc(58),sc(27),1);MoveWindow(c.first,sc(ex-180),sc(y+42),sc(ew),sc(27),1);
  if name=="Macro"{show(c.play);}
  if matches!(name,"Fire Key"|"Keyboard Repeat")||sel(c.play)==0{show(c.first_label);show(c.first);}
  if matches!(name,"Fire Key"|"Keyboard Repeat"){set(c.second_label,if name=="Keyboard Repeat"{"Period ms"}else{"Delay ms"});show(c.second_label);show(c.second);}
 }
 }
 unsafe fn read_parameter(&self,i:usize)->Result<bindings::Assignment,String>{
 let a=self.selected_action(i);let c=self.parameter[i];
 let key=sel(c.primary).checked_sub(1).unwrap_or(usize::MAX);
 let p=match bindings::name(a){
  Some("Single Key")=>Parameter::Single{key},
  Some("Combo Key")=>Parameter::Combo{key,mask:c.mods.into_iter().enumerate().fold(0,|m,(j,h)|m|if checked(h){1<<j}else{0})},
  Some("Fire Key")=>Parameter::Fire{button:key,count:get(c.first).parse().map_err(|_|"Enter 1–20 clicks")?,delay:get(c.second).parse().map_err(|_|"Enter delay in milliseconds")?},
  Some("Keyboard Repeat")=>Parameter::Repeat{key,count:get(c.first).parse().map_err(|_|"Enter 1–20 presses")?,interval:get(c.second).parse().map_err(|_|"Enter repeat period in milliseconds")?},
  Some("Macro")=>Parameter::Macro{index:key,play:match sel(c.play){1=>macros::Playback::Hold,2=>macros::Playback::Toggle,_=>macros::Playback::Loops(get(c.first).parse().map_err(|_|"Enter 1–100 loops")?)}},
  _=>Parameter::None
 };
 editor::encode(a,p)
 }
 unsafe fn take_macro(&mut self){
 let name=get(self.macro_name);
 let mut b=vec![0u16;2049];let n=GetWindowTextW(self.macro_text,b.as_mut_ptr(),b.len() as i32).max(0) as usize;
 let text=editor::normalize_lines(&String::from_utf16_lossy(&b[..n]));
 self.draft.macros[self.macro_index]=macros::Definition{name,text};
 }
 unsafe fn refresh_macro_names(&self){
 list_reset(self.macro_choice);
 for (i,item) in self.draft.macros.iter().enumerate(){list_add(self.macro_choice,&format!("{}   {}",i+1,item.name));}
 list_choose(self.macro_choice,self.macro_index);
 }
 unsafe fn populate_macro(&self){
 let m=&self.draft.macros[self.macro_index];list_choose(self.macro_choice,self.macro_index);set(self.macro_name,&m.name);set(self.macro_text,&editor::editor_text(&m.text));
 }
 unsafe fn select_rate(&self,i:usize){let i=i.min(3);self.rate_index.set(i);set(self.rate_caption,"Polling rate");theme::select_rate(i);for h in self.rate_tiles{theme::redraw(h);}}
 unsafe fn populate(&self){
 let d=&self.draft;
 self.select_rate(RATES.iter().position(|x|*x==d.rate).unwrap_or(3));choose(self.lod,(d.lod-1) as usize);choose(self.sleep,(d.sleep-1) as usize);
 set(self.scroll,&d.scroll.to_string());check(self.motion,d.motion_sync);check(self.moveoff,d.move_off);choose(self.active,d.active_dpi as usize);
 for i in 0..6{check(self.enabled[i],d.dpi[i].enabled);set(self.dpi[i],&d.dpi[i].dpi.to_string());}
 for i in 0..3{let (c,a)=bindings::category_position(d.buttons[i].action).unwrap_or((0,0));choose(self.category[i],c);self.fill_actions(i,c,a);self.configure_parameter(i,editor::decode(&d.buttons[i]).ok());}
 self.refresh_macro_names();self.populate_macro();
 choose(self.effect,d.effect.index());self.populate_effect();self.buttons();}
 unsafe fn populate_effect(&self){
 let d=&self.draft;let e=d.effect;let i=e.index();
 let c=if e==settings::Effect::Breathing{d.breathing_colour}else{d.static_colour};
 choose(self.colour,COLOURS.iter().position(|x|*x==c).unwrap_or(6));
 choose(self.brightness,(d.brightness[i]-1) as usize);choose(self.speed,(d.speed[i]-1) as usize);self.update_effect();
 }
 unsafe fn take_effect(&mut self){
 let e=self.draft.effect;let i=e.index();let c=COLOURS[sel(self.colour).min(6)];
 match e{settings::Effect::Static=>self.draft.static_colour=c,settings::Effect::Breathing=>self.draft.breathing_colour=c,_=>{}}
 if e.has_brightness(){self.draft.brightness[i]=sel(self.brightness) as u8+1;}
 if e.has_speed(){self.draft.speed[i]=sel(self.speed) as u8+1;}
 }
 unsafe fn effect_changed(&mut self){self.take_effect();self.draft.effect=EFFECT_ORDER[sel(self.effect).min(9)];self.populate_effect();}
 unsafe fn collect(&mut self)->Result<Draft,String>{
 self.take_macro();self.take_effect();let mut d=self.draft.clone();d.rate=RATES[self.rate_index.get()];d.lod=sel(self.lod) as u8+1;d.sleep=sel(self.sleep) as u8+1;
 d.scroll=get(self.scroll).parse().map_err(|_|"Scroll speed must be 1–20")?;d.motion_sync=checked(self.motion);d.move_off=checked(self.moveoff);d.active_dpi=sel(self.active) as u8;
 for i in 0..6{d.dpi[i].enabled=checked(self.enabled[i]);d.dpi[i].dpi=get(self.dpi[i]).parse().map_err(|_|format!("Invalid DPI stage {}",i+1))?;}
 for i in 0..3{d.buttons[i]=self.read_parameter(i).map_err(|e|format!("{}: {e}",BUTTON_LABELS[i]))?;}
 d.validate()?;self.draft=d.clone();Ok(d)
 }
 unsafe fn work(&mut self,label:&str,job:impl FnOnce(Sender<Event>)->Result<String,String>+Send+'static){
 let (tx,rx)=mpsc::channel();
 if SetTimer(self.hwnd,1,60,null_mut())==0{self.pending_apply=None;dialog(self.hwnd,"Unable to start worker timer.");return;}
 self.activity.sync(self.hwnd,false);self.activity_shown=false;self.busy=Some(rx);self.clear_header("Configuration in progress…");self.refresh_tray();self.buttons();set(self.log,label);UpdateWindow(self.log);
 let work=Command::Job(Box::new(move||{let result=job(tx.clone());let _=tx.send(Event::Done(result));}));
 if self.live.send.send(work).is_err(){KillTimer(self.hwnd,1);self.busy=None;self.pending_apply=None;self.buttons();dialog(self.hwnd,"Hardware worker unavailable.");}}
 unsafe fn finish(&mut self){
 let result=loop{match self.busy.as_ref().map(|x|x.try_recv()){
 Some(Ok(Event::Progress(s)))=>{set(self.log,&s);},
 Some(Ok(Event::Done(r)))=>break r,
 Some(Err(mpsc::TryRecvError::Disconnected))=>break Err("Worker stopped unexpectedly".into()),_=>return}};
 KillTimer(self.hwnd,1);self.busy=None;self.last=None;self.refresh_tray();self.clear_header("Refreshing live status…");set(self.live_dpi,UNKNOWN_LIVE);self.buttons();
 match result{Ok(s)=>{if let Some(p)=self.pending_apply.take(){self.last_apply=format!("Last acknowledged scope this session: {p} (not live readback).");set(self.profile_last,&self.last_apply);}set(self.log,&s);},
 Err(e)=>{self.pending_apply=None;self.last_apply="Last write failed; mouse settings may be partially applied.".into();set(self.profile_last,&self.last_apply);self.clear_header("Connection or operation not verified");set(self.log,&e);dialog(self.hwnd,&e);}}
 }
 unsafe fn edit_macro(&mut self,op:Edit){
 let line=SendMessageW(self.macro_text,0xc9,usize::MAX,0).max(0) as usize;
 self.take_macro();
 let event=format!("{} {}",["PRESS","RELEASE","DELAY","MOUSEPRESS","MOUSERELEASE","MOVE"][sel(self.event_type).min(5)],get(self.event_value));
 match editor::edit_line(&self.draft.macros[self.macro_index].text,line,op,&event){
  Ok((text,line))=>{
   self.draft.macros[self.macro_index].text=text;
   set(self.macro_text,&editor::editor_text(&self.draft.macros[self.macro_index].text));
   let pos=SendMessageW(self.macro_text,0xbb,line,0).max(0);
   SendMessageW(self.macro_text,0xb1,pos as usize,pos);SetFocus(self.macro_text);SendMessageW(self.macro_text,0xb7,0,0);
  },
  Err(e)=>dialog(self.hwnd,&e)
 }
 }
 unsafe fn refresh_profiles(&self){
 list_reset(self.profile_choice);
 for p in &self.bank.profiles{list_add(self.profile_choice,&p.name);}
 list_choose(self.profile_choice,self.bank.active);
 set(self.profile_name,&self.bank.active().name);
 set(self.profile_active,&if self.store.is_some(){format!("Active: {}",self.bank.active().name)}else{"Profile storage blocked. Export a recovery draft; restart after fixing the file.".into()});
 set(self.profile_indicator,&format!("Profile: {}",self.bank.active().name));
 set(self.profile_last,&self.last_apply);
 }
 unsafe fn persist(&mut self,next:Bank)->Result<(),String>{
 self.store.as_mut().ok_or("Profile storage unavailable. Protect the existing file and restart.")?.save(&next)?;
 self.bank=next;Ok(())
 }
 unsafe fn save_current(&mut self)->Result<(),String>{
 let d=self.collect()?;let mut next=self.bank.clone();next.update(d)?;self.persist(next)?;self.refresh_profiles();Ok(())
 }
 unsafe fn load_active(&mut self){
 self.draft=self.bank.active().draft.clone();self.macro_index=0;self.populate();self.refresh_profiles();
 }
 unsafe fn macro_file_command(&mut self,id:usize)->Result<(),String>{
  self.take_macro();
  if id==ID_MACRO_EXPORT{
   let m=&self.draft.macros[self.macro_index];
   // Reject invalid or empty entries before opening the save dialog.
   macro_files::encode(m)?;
   if let Some(path)=super::profile_files::choose_macro(self.hwnd,true)?{
    macro_files::export_new(&path,m)?;
    set(self.log,"Macro exported.");
   }
   return Ok(());
  }
  let Some(path)=super::profile_files::choose_macro(self.hwnd,false)? else{return Ok(());};
  let imported=macro_files::import(&path)?;
  let old=&self.draft.macros[self.macro_index];
  let msg=format!("Replace local slot {} ('{}') with '{}' ({} events)?\n\nButtons assigned to this slot will use its new contents on a future Apply. No mouse reports or profile file writes now.\n\nImport preserves explicit events, including delays. Kreo timing defaults and loop settings are not imported.",
   self.macro_index+1,old.name,imported.name,macros::parse(&imported.text)?.len());
  if MessageBoxW(self.hwnd,w(&msg).as_ptr(),w("Import into selected macro slot?").as_ptr(),0x34|0x100)!=6{return Ok(());}
  self.draft.macros[self.macro_index]=imported;self.refresh_macro_names();self.populate_macro();
  set(self.log,"Macro imported.");
  Ok(())
 }
 unsafe fn profile_command(&mut self,id:usize)->Result<(),String>{
 if id==ID_PROFILE_EXPORT{
  let d=self.collect()?;
  if let Some(path)=super::profile_files::choose(self.hwnd,true)?{
   profiles::export_new(&path,&d)?;
   set(self.log,"Profile exported.");
   dialog(self.hwnd,&format!("Exported validated local draft to {}.",path.display()));
  }return Ok(());
 }
 self.store.as_ref().ok_or("Profile storage unavailable. Protect the existing file and restart.")?.verify_unchanged()?;
 let selected=list_sel(self.profile_choice).ok_or("Select a profile.")?;let name=get(self.profile_name);
 if id==ID_PROFILE_SWITCH&&selected==self.bank.active{set(self.log,"Profile already active.");return Ok(());}
 if id==ID_PROFILE_DELETE{
  if selected==self.bank.active{return Err("Switch to another profile before deleting this one.".into());}
  let p=self.bank.profiles.get(selected).ok_or("Select an existing profile.")?;
  if MessageBoxW(self.hwnd,w(&format!("Delete the saved local profile '{}' and its macro library?\nThis does not change the mouse.",p.name)).as_ptr(),w("Delete local profile?").as_ptr(),0x34|0x100)!=6{return Ok(());}
 }
 // Work on a clone. A failed action never commits a partial bank or switches the UI.
 let current=self.collect()?;let mut next=self.bank.clone();next.update(current.clone())?;
 let load=match id{
  ID_PROFILE_SWITCH=>{next.select(selected)?;true},
  ID_PROFILE_NEW=>{next.add(&name,Draft::default())?;true},
  ID_PROFILE_COPY=>{next.add(&name,current)?;true},
  ID_PROFILE_RENAME=>{next.rename(selected,&name)?;false},
  ID_PROFILE_DELETE=>{next.delete(selected)?;false},
  ID_PROFILE_IMPORT=>{
   let Some(path)=super::profile_files::choose(self.hwnd,false)? else{return Ok(());};
   let d=profiles::import(&path)?;next.add(&name,d)?;true
  },
  _=>return Ok(())
 };
 self.persist(next)?;
 if load{self.load_active();}else{self.refresh_profiles();}
 set(self.log,if load{"Profile switched."}else{"Profiles updated."});Ok(())
 }
 unsafe fn command(&mut self,id:usize,notification:usize){
 if (NAV..NAV+6).contains(&id){self.show_page(id-NAV);return;}
 if id==ID_EFFECT&&notification==1{self.effect_changed();return;}
 if id==ID_MODE&&notification==1{self.activity.sync(self.hwnd,false);self.activity_shown=false;self.last=None;self.clear_header("Detecting selected connection…");set(self.live_dpi,UNKNOWN_LIVE);let _=self.live.send.send(Command::Select(self.selection()));self.refresh_tray();self.buttons();return;}
 if (ID_CATEGORY..ID_CATEGORY+3).contains(&id)&&notification==1{let i=id-ID_CATEGORY;self.fill_actions(i,sel(self.category[i]),0);self.configure_parameter(i,None);self.buttons();return;}
 if (ID_BIND..ID_BIND+3).contains(&id)&&notification==1{self.configure_parameter(id-ID_BIND,None);self.buttons();return;}
 if (ID_PARAM_PLAY..ID_PARAM_PLAY+3).contains(&id)&&notification==1{self.update_parameter(id-ID_PARAM_PLAY);return;}
 if id==ID_MACRO_NAME&&notification==0x200{
  // Do not reset a native selector while focus is changing.
  self.take_macro();let _=PostMessageW(self.hwnd,WM_MACRO_NAME_REFRESH,self.macro_index,0);return;
 }
 if id==ID_MACRO&&notification==1{if let Some(i)=list_sel(self.macro_choice).filter(|i|*i<macros::LIBRARY_SIZE){self.take_macro();self.macro_index=i;self.populate_macro();}return;}
 if self.busy.is_some(){return;}
 match id{
 n if (310..314).contains(&n)&&notification==0&&self.page==0=>self.select_rate(n-310),
 n if (ID_CAPTURE..ID_CAPTURE+3).contains(&n)&&notification==0&&self.page==3=>{
  use pegasus_control::chords::{Kind,Captured};
  let i=n-ID_CAPTURE;let a=self.selected_action(i);
  if let Some(kind)=bindings::name(a).and_then(Kind::from_action){
   // The existing observer remains independent of this focused capture.
   if let Some(value)=super::chord_ui::run(self.hwnd,self.inst,self.scale,self.font,kind){
    let c=self.parameter[i];
    match value{
     Captured::Key(Parameter::Single{key}) if bindings::name(a)==Some("Keyboard Repeat")=>{choose(c.primary,key+1);set(self.log,"Repeat key captured.");},
     Captured::Key(p)=>match editor::encode(a,p){
      Ok(_)=>{self.configure_parameter(i,Some(p));set(self.log,"Shortcut captured.");},
      Err(e)=>dialog(self.hwnd,&e)
     },
     Captured::Mouse(button) if kind==Kind::Fire&&button<editor::MOUSE.len()=>{
      choose(c.primary,button+1);set(self.log,"Captured mouse button selected. Count and delay unchanged. No configuration reports sent.");
     },
     _=>dialog(self.hwnd,"Capture does not match the selected action.")
    }
   }
   // Reconcile the owner's status and authorization immediately after the modal loop.
   if RAW_INVALIDATED.with(|f|f.replace(false)){self.activity.stop();}
   self.last=None;self.update_live();self.buttons();
  }
 },
 ID_TRAY=>self.toggle_tray(),
 ID_PROFILE_CHOICE if notification==1=>{if let Some(p)=list_sel(self.profile_choice).and_then(|i|self.bank.profiles.get(i)){set(self.profile_name,&p.name);}},
 ID_PROFILE_SWITCH|ID_PROFILE_NEW|ID_PROFILE_COPY|ID_PROFILE_RENAME|ID_PROFILE_DELETE|ID_PROFILE_IMPORT|ID_PROFILE_EXPORT=>{
  if self.page==5{if let Err(e)=self.profile_command(id){dialog(self.hwnd,&e);}}
 },
 ID_MACRO_IMPORT|ID_MACRO_EXPORT=>{if self.page==4{if let Err(e)=self.macro_file_command(id){dialog(self.hwnd,&e);}self.buttons();}},
 ID_MACRO_HELP if self.page==4=>dialog(self.hwnd,"Macro event syntax (one per line):\nPRESS A / RELEASE A\nDELAY 100 (milliseconds)\nMOUSEPRESS LEFT / MOUSERELEASE LEFT\nMOVE 10 -5\n\nUp to 66 events. Modifiers: LCTRL/RCTRL, LSHIFT/RSHIFT, LALT/RALT, LWIN/RWIN. Mixed modifier/mouse macros require fixed loops."),
 ID_VALIDATE_MACRO=>{self.take_macro();let m=&self.draft.macros[self.macro_index];match m.validate().and_then(|_|m.compiled()){Ok(_)=>dialog(self.hwnd,"Macro valid. No reports sent."),Err(e)=>dialog(self.hwnd,&e)}},
 ID_RECORD=>{
  self.take_macro();let old=self.draft.macros[self.macro_index].text.clone();
  if let Some(text)=super::record_ui::run(self.hwnd,self.inst,self.scale,self.font,&old){
   self.draft.macros[self.macro_index].text=text;
   set(self.macro_text,&editor::editor_text(&self.draft.macros[self.macro_index].text));
   set(self.log,"Recording added.");
  }
 },
 ID_ADD_EVENT=>self.edit_macro(Edit::Append),
 n if (ID_EDIT_START..ID_EDIT_START+5).contains(&n)=>self.edit_macro([Edit::Insert,Edit::Replace,Edit::Delete,Edit::Up,Edit::Down][n-ID_EDIT_START]),
 ID_STATUS=>{self.activity.sync(self.hwnd,false);self.activity_shown=false;self.last=None;self.clear_header("Refreshing live status…");let _=self.live.send.send(Command::Refresh(None));self.refresh_tray();self.buttons();}
 ID_PREVIEW if self.page<5&&self.selection()!=Selection::Bluetooth&&(self.page<3||self.mode()==Mode::Wireless)=>{match self.collect().and_then(|d|settings::preview(self.mode(),&d,[Group::Performance,Group::Dpi,Group::Lighting,Group::Buttons,Group::Buttons][self.page],None)){
 Ok(plan)=>{let mut s=String::from("Offline draft preview — no mouse reports sent.\r\n\r\n");for p in plan{s.push_str(&format!("TX {}\r\nRX {}\r\n",protocol::hex(&p.tx),protocol::hex(&p.rx)));}match sidecar("PegasusControl.preview.txt").and_then(|path|{std::fs::write(&path,&s).map_err(|e|e.to_string())?;Ok(path)}){Ok(path)=>{let note=format!("Offline preview saved to {}. No reports sent.",path.display());set(self.log,"Packet preview saved.");dialog(self.hwnd,&note);},Err(e)=>dialog(self.hwnd,&e)}},Err(e)=>dialog(self.hwnd,&e)}}
 ID_APPLY|ID_ACTIVE if self.page<5&&self.selection()!=Selection::Bluetooth=>{
 
 let d=match self.collect(){Ok(d)=>d,Err(e)=>{dialog(self.hwnd,&e);return;}};
 let Some(m)=self.verified_mode() else {dialog(self.hwnd,"Wait for a verified active connection.");return;};let g=if id==ID_ACTIVE{Group::Performance}else{[Group::Performance,Group::Dpi,Group::Lighting,Group::Buttons,Group::Buttons][self.page]};
 if g==Group::Buttons&&m!=Mode::Wireless{dialog(self.hwnd,"Button writes currently require 2.4 GHz mode.");return;}
 let plan=match settings::preview(m,&d,g,None){Ok(p)=>p,Err(e)=>{dialog(self.hwnd,&e);return;}};
 let mut msg=if g==Group::Dpi{
 let mut text=String::from("Apply all six DPI values and enabled flags?\n\n");
 for (i,stage) in d.dpi.iter().enumerate(){text.push_str(&format!("Stage {}: {} DPI | {}\n",i+1,stage.dpi,if stage.enabled{"Enabled"}else{"Disabled"}));}
 text.push_str("\nActive stage and shared settings will NOT be transmitted. Use Select stage separately.\n");text
 }else if g==Group::Buttons{
 let mut t=String::from("Apply entire button map over 2.4 GHz?\n\nPrimary buttons: default Left, Right, Middle.\n");
 for (label,b) in BUTTON_LABELS.iter().zip(&d.buttons){let n=bindings::name(b.action).unwrap();t.push_str(&format!("{label}: {n} {}\n",if bindings::ADVANCED.contains(&n){b.parameter.as_str()}else{""}));if n=="Macro"{let (i,_)=macros::assignment(&b.parameter).unwrap();t.push_str(&format!("  Library: {}\n",d.macros[i].name));}}
 if d.buttons.iter().any(|b|bindings::name(b.action)==Some("Macro")&&macros::assignment(&b.parameter).is_ok_and(|(i,p)|!matches!(p,macros::Playback::Loops(_))&&d.macros[i].compiled().is_ok_and(|data|macros::has_modifiers(&data)))){
  t.push_str("\nModifier Hold/Toggle: Shift interruption verified; other chords still need physical testing. Test in a blank document and keep the mouse power switch accessible.\n");
 }
 t.push_str("\nAssigned macros and finite Keyboard Repeat payloads are uploaded. Existing bindings and other captured button-map fields will be overwritten. Hold/toggle may repeat until released or stopped; test finite loops first. DPI values, performance and lighting groups will not be sent.\n");t
 }else{
 format!("Apply {} settings over {m:?}?\n\nShared configuration (all these values will be written):\nPolling: {} Hz | LOD: {} mm | Sleep: {} min\nScroll: {} | Motion sync: {} | Move-to-light-off: {}\nActive DPI stage: {} | Bottom effect: {}\n",
 if id==ID_ACTIVE{"active DPI stage and shared"}else{PAGES[self.page]},d.rate,d.lod,d.sleep,d.scroll,d.motion_sync,d.move_off,d.active_dpi+1,EFFECTS[d.effect as usize-1])
 };
 if g==Group::Lighting{
 msg.push_str("All lighting parameter records will also be written from the local draft.\n");
 for e in EFFECT_ORDER{let i=e.index();if e==settings::Effect::Off{continue;}msg.push_str(&format!("{:?}:",e));
 if e.has_colour(){msg.push_str(&format!(" {:?}",if e==settings::Effect::Static{d.static_colour}else{d.breathing_colour}));}
 if e.has_brightness(){msg.push_str(&format!(" brightness {}",d.brightness[i]));}
 if e.has_speed(){msg.push_str(&format!(" speed {}",d.speed[i]));}msg.push('\n');}
 }
 msg.push_str(&format!("\n{} report pairs. Local draft, not device readback. Unknown fields in these groups use captured values. Close Kreo, connect only the selected mode and use the touchpad.\n\nContinue?",plan.len()));
 if MessageBoxW(self.hwnd,w(&msg).as_ptr(),w("Confirm configuration write").as_ptr(),0x34|0x100)!=6{return;}
 self.pending_apply=Some(format!("{} • {:?} • {:?}",self.bank.active().name,g,m));
 self.work("Applying settings… checking device identity",move|events|{
 let mut l=WindowsLink::open(m,true)?;
 let n=settings::apply_draft(&mut l,m,&d,g,|line|{
 if let Some((number,_))=line.split_once(" TX "){let _=events.send(Event::Progress(format!("Applying configuration • packet {number}")));}
 }).map_err(|e|format!("{e}. Settings may be partially applied; do not retry blindly."))?;
 Ok(format!("All {n} replies matched. Verify physical behavior. Local draft is not a live readback."))
 });}
 ID_SAVE=>{match self.save_current(){Ok(())=>set(self.log,"Profile saved."),Err(e)=>dialog(self.hwnd,&e)}},
 ID_LOAD=>{
  if MessageBoxW(self.hwnd,w("Discard current unsaved edits and reload the active saved local draft? No mouse settings will be written.").as_ptr(),w("Reload saved draft?").as_ptr(),0x34|0x100)==6{
   match self.store.as_ref().ok_or("Profile storage unavailable.").and_then(|s|s.verify_unchanged().map_err(|_|"Profile store changed or cannot be read. Restart before reloading.")){
    Ok(())=>{self.load_active();set(self.log,"Profile reloaded.");},
    Err(e)=>dialog(self.hwnd,e)
   }
  }
 },

 _=>{}
 }
 }
 /// Save the validated local draft on ordinary exit. Never send HID here.
 unsafe fn close(&mut self)->bool{
    if self.busy.is_some(){dialog(self.hwnd,"Wait for the current operation to finish.");return false;}
    if self.store.is_none(){return MessageBoxW(self.hwnd,w("Profile storage could not be read. Existing files are protected. Exit without saving this session?").as_ptr(),w("Exit Pegasus Control?").as_ptr(),0x34|0x100)==6;}
    let result=self.save_current();
    match result{
        Ok(())=>true,
        Err(e)=>MessageBoxW(self.hwnd,w(&format!("Could not save the current local draft: {e}\n\nExit without saving these edits? The existing profile will be kept.")).as_ptr(),w("Exit without saving?").as_ptr(),0x34|0x100)==6
    }
 }

}
#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn draft_round_trip(){
  let mut d=Draft::default();d.sleep=9;d.brightness[1]=1;d.speed[2]=2;d.brightness[5]=2;d.speed[5]=3;d.static_colour=COLOURS[1];d.breathing_colour=COLOURS[3];d.dpi[1].enabled=false;d.scroll=19;d.buttons[0]=bindings::Assignment{action:bindings::by_name("Combo Key").unwrap(),parameter:"CTRL + SHIFT + A".into()};
  assert_eq!(decode_draft(&encode_draft(&d)).unwrap(),d);
 }
 #[test] fn legacy_draft_migrates_wave(){
  let mut d=Draft::default();d.brightness[5]=2;d.speed[5]=4;
  let encoded=encode_draft(&d);let old=encoded.split_whitespace().skip(1).take(24).collect::<Vec<_>>().join(" ");
  assert_eq!(decode_draft(&format!("PEGASUS-DRAFT-1\n{old}")).unwrap(),d);
 }
 #[test] fn old_v2_migrates(){
 let d=Draft::default();let encoded=encode_draft(&d);let old=encoded.split_whitespace().skip(1).take(44).collect::<Vec<_>>().join(" ");
 assert_eq!(decode_draft(&format!("PEGASUS-DRAFT-2\n{old}")).unwrap(),d);
 }
 #[test] fn old_v3_migrates(){
 let mut d=Draft::default();d.buttons[0]=bindings::Assignment{action:bindings::by_name("Fire Key").unwrap(),parameter:"Left,3,100".into()};
 let encoded=encode_draft(&d);let old=encoded.split_whitespace().skip(1).take(50).collect::<Vec<_>>().join(" ");
 assert_eq!(decode_draft(&format!("PEGASUS-DRAFT-3\n{old}")).unwrap(),d);
 }
 #[test] fn macro_library_round_trip(){
 let mut d=Draft::default();d.macros[6]=macros::Definition{name:"Test with spaces".into(),text:"PRESS A\nDELAY 100\nRELEASE A".into()};
 d.buttons[0]=bindings::Assignment{action:bindings::by_name("Macro").unwrap(),parameter:"7,3".into()};
 assert_eq!(decode_draft(&encode_draft(&d)).unwrap(),d);
 d.macros[6].text="PRESS C".into();assert!(decode_draft(&encode_draft(&d)).is_err());
 }
 #[test] fn profile_disk_lifecycle(){
  let root=std::env::temp_dir().join(format!("pegasus-profile-test-{}-{:?}",std::process::id(),std::thread::current().id()));
  std::fs::create_dir(&root).unwrap();
  let path=root.join("PegasusControl.draft.txt");
  assert_eq!(load_at(&path).unwrap(),None);
  let mut d=Draft::default();d.sleep=8;
  save_at(&path,&d).unwrap();assert_eq!(load_at(&path).unwrap(),Some(d.clone()));
  d.scroll=9;save_at(&path,&d).unwrap();assert_eq!(load_at(&path).unwrap(),Some(d.clone()));
  let old=std::fs::read(&path).unwrap();
  d.sleep=0;assert!(save_at(&path,&d).is_err());assert_eq!(std::fs::read(&path).unwrap(),old);
  std::fs::write(&path,"corrupt").unwrap();assert!(load_at(&path).is_err());assert_eq!(std::fs::read_to_string(&path).unwrap(),"corrupt");
  assert_eq!(std::fs::read_dir(&root).unwrap().count(),1);
  std::fs::remove_dir_all(root).unwrap();
 }
 #[test] fn bad_draft_rejected(){
  assert!(decode_draft("not a draft").is_err());
  let mut d=Draft::default();d.dpi[0].dpi=51;
  assert!(decode_draft(&encode_draft(&d)).is_err());
 }
}
// Modal confirmation dialogs can pump messages. Do not re-enter App while
// a command/timer handler has a mutable borrow.
thread_local!{
 static HANDLING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
 static RAW_INVALIDATED:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
}
unsafe extern "system" fn wndproc(hwnd:H,msg:u32,a:W,b:L)->L{
 // Pure painting callbacks avoid borrowing the mutable App during modal dialogs.
 if msg==0x14 && theme::erase(hwnd,a as H){return 1;}
 if msg==0x2B && theme::draw_item(b){return 1;}
 if matches!(msg,0x138|0x135|0x133|0x134){if let Some(brush)=theme::control_color(hwnd,a as H,b as H,msg){return brush;}}
 let state=GetWindowLongPtrW(hwnd,-21) as *mut App;
 if !state.is_null() && matches!(msg,activity_ui::INPUT|activity_ui::TOPOLOGY){
  if HANDLING.with(|h|h.replace(true)){
   if msg==activity_ui::TOPOLOGY{RAW_INVALIDATED.with(|f|f.set(true));}
  }else{
   let app=&mut *state;
   if RAW_INVALIDATED.with(|f|f.replace(false)){app.activity.stop();}
   if msg==activity_ui::INPUT{app.activity.header(b as H);}
   else{app.activity.topology(a,b as H);}
   HANDLING.with(|h|h.set(false));
  }
  return DefWindowProcW(hwnd,msg,a,b);
 }
 if !state.is_null() && msg==WM_SIZE && a==1{
    // Defer hiding until the current window message/borrow has finished.
    PostMessageW(hwnd,WM_TRAY_HIDE,0,0);
 }
 if !state.is_null() && (matches!(msg,WM_COMMAND|WM_TIMER|WM_CLOSE|WM_TRAY_HIDE|WM_TRAY_EXIT|WM_TRAY_RESTORE|WM_MACRO_NAME_REFRESH|tray::CALLBACK)
    || (msg!=0 && msg==TASKBAR_CREATED.load(std::sync::atomic::Ordering::Relaxed))){
  if HANDLING.with(|h|h.replace(true)){return 0;}
  let mut exit=false;
  let handled={let app=&mut *state;if RAW_INVALIDATED.with(|f|f.replace(false)){app.activity.stop();}match msg{
   WM_COMMAND=>{app.command(a&0xffff,a>>16);true},
   WM_TIMER=>{if a==1{app.finish();}else if a==2{app.update_live();}true},
   WM_CLOSE=>{
      if app.tray_enabled && app.busy.is_none(){app.hide_to_tray();true}
      else{exit=app.close();true}
   },
   WM_TRAY_EXIT=>{app.restore_from_tray();exit=app.close();true},
   WM_TRAY_RESTORE=>{app.restore_from_tray();true},
   WM_MACRO_NAME_REFRESH=>{if let Some(m)=app.draft.macros.get(a){list_replace(app.macro_choice,a,&format!("{}   {}",a+1,m.name));}true},
   WM_TRAY_HIDE=>{if IsIconic(hwnd)!=0{app.hide_to_tray();}true},
   tray::CALLBACK=>{
      if app.tray_enabled && a==tray::ID as usize{
          match b as u32{
              0x202|0x203=>app.restore_from_tray(), // left click / double click
              0x205=>match tray::context_menu(hwnd){
                  tray::OPEN=>app.restore_from_tray(),
                  tray::EXIT=>{PostMessageW(hwnd,WM_TRAY_EXIT,0,0);},
                  _=>{}
              },
              _=>{}
          }
      }true
   },
   _=>{ // Explorer recreated its notification area.
       if app.tray_enabled && !tray::add(hwnd,&app.tray_tip()){app.disable_tray();}true
   }
  }};
  HANDLING.with(|h|h.set(false));
  if exit{return DefWindowProcW(hwnd,WM_CLOSE,0,0);}
  if handled{return 0;}
 }
 if msg==WM_DESTROY{KillTimer(hwnd,1);KillTimer(hwnd,2);if !state.is_null(){(*state).activity.stop();tray::remove(hwnd);let _=(*state).live.send.send(Command::Stop);}PostQuitMessage(0);return 0;}
 DefWindowProcW(hwnd,msg,a,b)
}
pub fn run(){unsafe{
 // Preserve the Stage 8 lock across versions to prevent overlapping HID workers.
 let mutex=CreateMutexW(null_mut(),0,w("Local\\PegasusControl.Stage8").as_ptr());
 let mutex_error=GetLastError();
 if mutex.is_null(){dialog(null_mut(),"Could not establish a single instance. No device monitoring started.");return;}
 let _instance=InstanceGuard(mutex);
 if mutex_error==183{
     let existing=FindWindowW(w("PegasusControlNative").as_ptr(),w(WINDOW_TITLE).as_ptr());
     if existing.is_null()||PostMessageW(existing,WM_TRAY_RESTORE,0,0)==0{
         dialog(null_mut(),"A Stage 8 or later instance is already running. Exit it before launching this version.");
     }return;
 }
 SetProcessDpiAwarenessContext(-4isize as H);
 // Preserve a useful diagnostic if Rust itself panics on the user's Windows machine.
 std::panic::set_hook(Box::new(|info|{if let Ok(p)=sidecar("PegasusControl.crash.txt"){let _=std::fs::write(p,format!("{info}"));}}));
 let inst=GetModuleHandleW(null());let scale=GetDpiForSystem().max(96) as i32;
 TASKBAR_CREATED.store(RegisterWindowMessageW(w("TaskbarCreated").as_ptr()),std::sync::atomic::Ordering::Relaxed);
 theme::init(scale);
 let class=w("PegasusControlNative");
 let wc=WndClass{style:0,proc:Some(wndproc),cls_extra:0,wnd_extra:0,instance:inst,icon:LoadIconW(null_mut(),32512 as *const u16),cursor:LoadCursorW(null_mut(),32512 as *const u16),background:GetSysColorBrush(15),menu:null(),class:class.as_ptr()};
 if RegisterClassW(&wc)==0{theme::cleanup();return;}
 let window=CreateWindowExW(0,class.as_ptr(),w(WINDOW_TITLE).as_ptr(),0x02ca0000, i32::MIN,i32::MIN,740*scale/96,644*scale/96,null_mut(),null_mut(),inst,null_mut());
 if window.is_null(){theme::cleanup();return;}
 theme::title_bar(window);
 let font=CreateFontW(-15*scale/96,0,0,0,400,0,0,0,1,0,0,5,0,w("Segoe UI").as_ptr());
 let heading=CreateFontW(-20*scale/96,0,0,0,600,0,0,0,1,0,0,5,0,w("Segoe UI").as_ptr());
 let small=CreateFontW(-14*scale/96,0,0,0,400,0,0,0,1,0,0,5,0,w("Segoe UI").as_ptr());
 let page_font=CreateFontW(-20*scale/96,0,0,0,600,0,0,0,1,0,0,5,0,w("Segoe UI").as_ptr());
 let battery_font=CreateFontW(-26*scale/96,0,0,0,600,0,0,0,1,0,0,5,0,w("Segoe UI").as_ptr());
 let z=null_mut();
 let startup=sidecar("PegasusControl.profiles.txt").and_then(|path|portable_path().and_then(|legacy|Store::open(path,&legacy)));
 let (store,bank,startup_note)=match startup{
  Ok((s,b,origin))=>{
   let note=match origin{profiles::Origin::Bank=>"",profiles::Origin::Legacy=>"Legacy profile restored.",profiles::Origin::Defaults=>""};
   (Some(s),b,note.into())
  },
  Err(e)=>(None,Bank::single(Draft::default()),format!("Profile storage not loaded: {e}. Saving blocked to protect existing files."))
 };
 let draft=bank.active().draft.clone();
 let mut app=Box::new(App{hwnd:window,inst,scale,page_layout:false,font,heading,small,page_font,battery_font,pages:std::array::from_fn(|_|Vec::new()),nav:Vec::new(),page:0,status:z,battery_caption:z,battery_value:z,battery_gauge:z,log:z,mode:z,apply:z,preview:z,refresh:z,save:z,load:z,rate_tiles:[z;4],rate_caption:z,rate_index:std::cell::Cell::new(3),lod:z,sleep:z,scroll:z,motion:z,moveoff:z,active:z,active_apply:z,enabled:[z;6],dpi:[z;6],effect:z,colour_label:z,colour:z,brightness:z,speed:z,brightness_label:z,speed_label:z,category:[z;3],action:[z;3],parameter:[ParamControls::new(z);3],macro_choice:z,macro_name:z,macro_text:z,macro_validate:z,event_type:z,event_value:z,event_add:z,event_ops:[z;5],record_button:z,macro_file_ops:[z;2],macro_index:0,draft,bank,store,profile_choice:z,profile_name:z,profile_active:z,profile_indicator:z,profile_ops:[z;7],profile_last:z,last_apply:"".into(),pending_apply:None,busy:None,live:Worker::start(),last:None,live_dpi:z,tray_checkbox:z,tray_enabled:false,activity:activity_ui::Observer::default(),activity_shown:false});
 app.init();set(app.log,&startup_note);SetWindowLongPtrW(window,-21,(&mut *app as *mut App) as L);SetTimer(window,2,250,null_mut());ShowWindow(window,5);SendMessageW(window,0x127,0x10001,0);UpdateWindow(window);
 let mut msg:Msg=std::mem::zeroed();while GetMessageW(&mut msg,null_mut(),0,0)>0{if matches!(msg.message,activity_ui::INPUT|activity_ui::TOPOLOGY)||IsDialogMessageW(window,&mut msg)==0{TranslateMessage(&msg);DispatchMessageW(&msg);}}
 DeleteObject(font);DeleteObject(heading);DeleteObject(small);DeleteObject(page_font);DeleteObject(battery_font);theme::cleanup();
}}
}
