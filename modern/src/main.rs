#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod model;
#[cfg(any(windows,test))] mod app_preferences;
mod write_plan;
#[cfg(any(windows,test))] mod apply_trace;
#[cfg(windows)]
#[path="../../src/bin/pegasus_gui/tray.rs"] mod tray;
#[cfg(windows)] mod background;
#[cfg(windows)] mod tray_handoff;
#[cfg(any(windows,test))] mod tray_recovery;
mod lighting_strip;
#[cfg(windows)] use model::tray_session;
#[cfg(windows)] mod native_text;
#[cfg(any(windows,test))] mod record_session;
#[cfg(windows)] mod native_record;
#[cfg(any(windows,test))] mod capture_session;
#[cfg(windows)] mod native_capture;
#[cfg(windows)]
#[path="../../src/bin/pegasus_gui/ble.rs"] mod ble;
#[cfg(windows)]
#[path="../../src/bin/pegasus_gui/live.rs"] mod live;
#[cfg(windows)]
#[path="../../src/bin/pegasus_gui/profile_files.rs"] mod profile_files;
use model::State;
use pegasus_control::{buttons, macros, profiles, protocol::Mode,settings::{self,Group}};
use slint::{Color,Model,ModelRc,SharedString,VecModel};
use slint::ComponentHandle as _;
use std::{cell::{RefCell,Cell},rc::Rc,path::PathBuf,time::{Duration,Instant}};
slint::include_modules!();
fn strings<I,S>(items:I)->ModelRc<SharedString> where I:IntoIterator<Item=S>,S:AsRef<str>{
 ModelRc::new(VecModel::from(items.into_iter().map(|s|SharedString::from(s.as_ref())).collect::<Vec<_>>()))
}
fn color(rgb:[u8;3])->Color{Color::from_rgb_u8(rgb[0],rgb[1],rgb[2])}
#[cfg(windows)]
fn sync_capture(ui:&MainWindow,job:&native_capture::Job){
 let view=job.view();
 if ui.get_capture_listening()!=view.listening{ui.set_capture_listening(view.listening);}
 if ui.get_capture_ready()!=view.ready{ui.set_capture_ready(view.ready);}
 if ui.get_capture_label().as_str()!=view.label.as_str(){ui.set_capture_label(view.label.into());}
 if ui.get_capture_status().as_str()!=view.status.as_str(){ui.set_capture_status(view.status.into());}
 if ui.get_capture_error()!=view.error{ui.set_capture_error(view.error);}
}
#[cfg(windows)]
fn close_capture(ui:&MainWindow){
 ui.set_capture_active(false);ui.set_capture_listening(false);ui.set_capture_ready(false);
 ui.set_dialog_mode(0);ui.invoke_focus_dialog();
}
#[cfg(windows)]
fn sync_record(ui:&MainWindow,job:&native_record::Job){
 let view=job.view();
 if ui.get_record_listening()!=view.listening{ui.set_record_listening(view.listening);}
 if ui.get_record_ready()!=view.ready{ui.set_record_ready(view.ready);}
 if ui.get_record_error()!=view.error{ui.set_record_error(view.error);}
 if ui.get_record_text().as_str()!=view.text.as_str(){ui.set_record_text(view.text.into());}
 if ui.get_record_status().as_str()!=view.status.as_str(){ui.set_record_status(view.status.into());}
}
#[cfg(windows)]
fn close_record(ui:&MainWindow){
 ui.set_recording_active(false);ui.set_record_listening(false);ui.set_record_ready(false);
 ui.set_record_replace_confirm(false);ui.set_dialog_mode(0);ui.invoke_focus_dialog();
}
fn sync_macro_save(ui:&MainWindow,s:&State){
 let status=s.macro_save_status();
 if ui.get_macro_save_status().as_str()!=status.as_str(){ui.set_macro_save_status(status.into());}
}
fn flush_macro_save(ui:&MainWindow,s:&mut State){
 if let Err(e)=s.flush_macro_save(){
  s.set_notice(format!("Macro autosave: {e}"),false);ui.set_notice(s.notice.as_str().into());
 }
 sync_macro_save(ui,s);
}
fn sync(ui:&MainWindow,s:&State){
 sync_macro_save(ui,s);
 let d=&s.draft;
 ui.set_rate(model::RATES.iter().position(|v|*v==d.rate).unwrap_or(3) as i32);
 ui.set_lod(i32::from(d.lod)-1);ui.set_sleep(i32::from(d.sleep)-1);ui.set_scroll(s.scroll.as_str().into());ui.set_scroll_value(s.scroll.parse::<i32>().unwrap_or(1).clamp(1,20));
 ui.set_motion(d.motion_sync);ui.set_movement_off(d.move_off);ui.set_active_dpi(i32::from(d.active_dpi));
 if ui.get_page()==1{
 let rows=ui.get_dpi_rows();
 let data=(0..6).map(|i|DpiRow{value:s.dpi[i].as_str().into(),enabled:d.dpi[i].enabled,shade:color(model::DPI_RGB[i]),label:model::DPI_NAMES[i].into()}).collect::<Vec<_>>();
 if rows.row_count()==6{for (i,row) in data.into_iter().enumerate(){let prev=rows.row_data(i);if prev.as_ref().map_or(true,|p|p.enabled!=row.enabled||p.value!=row.value){rows.set_row_data(i,row);}}}
 else{ui.set_dpi_rows(ModelRc::new(VecModel::from(data)));}
 }
 if ui.get_page()==2{let e=d.effect;ui.set_effect(e.index() as i32);
 let c=if e==settings::Effect::Breathing{d.breathing_colour}else{d.static_colour};
 ui.set_colour_index(settings::COLOURS.iter().position(|v|*v==c).unwrap_or(0) as i32);
 ui.set_brightness(i32::from(d.brightness[e.index()]));ui.set_speed(i32::from(d.speed[e.index()]));
 ui.set_has_colour(e.has_colour());ui.set_has_brightness(e.has_brightness());ui.set_has_speed(e.has_speed());}
 if ui.get_page()==3{ui.set_button_slot(s.button as i32);
 let a=&d.buttons[s.button];let (cat,num)=buttons::category_position(a.action).unwrap_or((0,0));
 ui.set_categories(strings(buttons::CATEGORIES.iter().map(|(n,_)|if *n=="Mouse"{"Mouse functions"}else{*n})));
 ui.set_actions(strings(buttons::CATEGORIES[cat].1.iter().copied()));
 ui.set_category(cat as i32);ui.set_selected_action(num as i32);ui.set_parameter(a.parameter.as_str().into());ui.set_parameter_hint(model::hint(a.action).into());
 ui.set_button_summary(strings(d.buttons.iter().map(|a|buttons::name(a.action).unwrap_or("Unknown"))));
 ui.set_button_rows(ModelRc::new(VecModel::from(d.buttons.iter().map(|a|{
  let (cat,num)=buttons::category_position(a.action).unwrap_or((0,0));
  ButtonRow{category:cat as i32,action:num as i32,actions:strings(buttons::CATEGORIES[cat].1.iter().copied()),parameter:a.parameter.as_str().into(),hint:model::hint(a.action).into(),capture:model::capture_kind(a.action).is_some()}
 }).collect::<Vec<_>>())));}
 if ui.get_page()==4{sync_macro_library(ui,s);sync_macro_editor(ui,s);}
 if ui.get_page()==5{ui.set_profile_names(strings(s.bank.profiles.iter().map(|p|p.name.as_str())));ui.set_profile_index(s.profile_slot as i32);ui.set_active_profile(s.bank.active as i32);}
 ui.set_profile_label(s.bank.active().name.as_str().into());ui.set_notice(s.notice.as_str().into());
}
// Preserve existing repeater instances when the number of rows stays the same.
fn sync_strings(ui_model:ModelRc<SharedString>,values:Vec<String>,replace:impl FnOnce(ModelRc<SharedString>)){
 if ui_model.row_count()==values.len(){
  for (i,value) in values.iter().enumerate(){
   if ui_model.row_data(i).as_ref().map(|v|v.as_str())!=Some(value.as_str()){
    ui_model.set_row_data(i,value.as_str().into());
   }
  }
 }else{replace(strings(values));}
}
fn sync_macro_library(ui:&MainWindow,s:&State){
 sync_strings(ui.get_macro_names(),s.draft.macros.iter().map(|m|m.name.clone()).collect(),|model|ui.set_macro_names(model));
 ui.set_macro_slot(s.macro_slot as i32);
}
fn sync_macro_editor(ui:&MainWindow,s:&State){
 let m=&s.draft.macros[s.macro_slot];
 if ui.get_macro_name().as_str()!=m.name.as_str(){ui.set_macro_name(m.name.as_str().into());}
 if ui.get_macro_text().as_str()!=m.text.as_str(){ui.set_macro_text(m.text.as_str().into());}
 sync_lines(ui,s);
}
fn sync_event_selection(ui:&MainWindow,s:&State){
 ui.set_macro_line_index(s.selected_line() as i32);
 if ui.get_event_line().as_str()!=s.event_line.as_str(){ui.set_event_line(s.event_line.as_str().into());}
 if ui.get_event_text().as_str()!=s.event_text.as_str(){ui.set_event_text(s.event_text.as_str().into());}
}
fn sync_lines(ui:&MainWindow,s:&State){
 sync_strings(ui.get_macro_lines(),s.macro_lines(),|model|ui.set_macro_lines(model));
 sync_event_selection(ui,s);
}
fn directory()->PathBuf{std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.to_path_buf())).unwrap_or_else(||PathBuf::from("."))}
#[cfg(windows)]
fn choose(export:bool,macro_file:bool)->Result<Option<PathBuf>,String>{
 unsafe{if macro_file{profile_files::choose_macro(std::ptr::null_mut(),export)}else{profile_files::choose(std::ptr::null_mut(),export)}}
}
#[cfg(not(windows))]
fn choose(_export:bool,_macro_file:bool)->Result<Option<PathBuf>,String>{Err("Native file chooser is available on Windows.".into())}
#[cfg(windows)]
struct Exclusive(*mut std::ffi::c_void);
#[cfg(windows)]
impl Exclusive{
 fn acquire()->Result<Self,String>{
  #[link(name="kernel32")] extern "system"{fn CreateMutexW(p:*mut std::ffi::c_void,owner:i32,name:*const u16)->*mut std::ffi::c_void;fn GetLastError()->u32;fn CloseHandle(h:*mut std::ffi::c_void)->i32;}
  let name:Vec<u16>="Local\\PegasusControl.Stage8\0".encode_utf16().collect();
  unsafe{let h=CreateMutexW(std::ptr::null_mut(),0,name.as_ptr());let err=GetLastError();if h.is_null(){return Err("Cannot acquire Pegasus ownership mutex".into());}if err==183{CloseHandle(h);return Err("Close the other Pegasus Control window (including tray) first.".into());}Ok(Self(h))}
 }
}
#[cfg(windows)]
impl Drop for Exclusive{fn drop(&mut self){#[link(name="kernel32")]extern "system"{fn CloseHandle(h:*mut std::ffi::c_void)->i32;}unsafe{CloseHandle(self.0);}}}
#[cfg(windows)]
fn selection(i:i32)->pegasus_control::monitor::Selection{
 use pegasus_control::monitor::Selection::*;match i{1=>Wireless,2=>Wired,3=>Bluetooth,_=>Auto}
}
#[cfg(windows)]
fn native_image(text:&str,w:u32,h:u32,font:u32)->Option<slint::Image>{
 let (width,height,rgba)=native_text::raster(text,w,h,font)?;
 let pixels=slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba,width,height);
 Some(slint::Image::from_rgba8(pixels))
}
fn update_battery_text(ui:&MainWindow,value:&str){
 #[cfg(windows)] {
  if !cfg!(feature="software-repaired") && (ui.get_battery_value().as_str()!=value || !ui.get_battery_rendered()){
   let size=if value.ends_with('%'){32}else{20};
   match native_image(value,180,42,size){
    Some(im)=>{ui.set_battery_image(im);ui.set_battery_rendered(true);}
    None=>ui.set_battery_rendered(false)
   }
  }
 }
 ui.set_battery_value(value.into());
}
// Changing the root background forces software damage tracking to cover the
// entire window. Merely requesting a redraw may repaint only damaged widgets.
fn redraw_surface(ui:&MainWindow){
 if cfg!(feature="software-repaired"){
  ui.set_redraw_serial((ui.get_redraw_serial()+1)%7);
  ui.window().request_redraw();
 }
}
fn clear_status(ui:&MainWindow){
 ui.set_write_ready(false);
 ui.set_connection_status("Checking connection".into());ui.set_actual_mode(ui.get_connection());ui.set_battery(-1);update_battery_text(ui,"Unavailable");ui.set_battery_band("".into());ui.set_battery_voltage("".into());ui.set_battery_caption("Battery unavailable".into());
 ui.set_connected(false);ui.set_connection_detail("".into());ui.set_live_led("".into());ui.set_live_dpi("Not reported".into());ui.set_live_light("Not reported".into());ui.set_live_colour(color([109,119,134]));ui.set_diagnostics("Waiting for a verified report".into());
}
#[cfg(windows)]
fn telemetry(ui:&MainWindow,snap:&live::Snapshot){
 if snap.selection!=selection(ui.get_connection()){return;}
 ui.set_write_ready(write_plan::target(0,false,snap.selection,&snap.reading).is_some());
 let d=model::battery_display(&snap.reading);
 let (mode,status,detail,connected)=model::connection_display(&snap.reading,ui.get_connection());
 ui.set_connection_detail(detail.into());
 ui.set_actual_mode(mode);ui.set_connected(connected);ui.set_connection_status(status.into());ui.set_battery(d.percent.map(i32::from).unwrap_or(-1));
 ui.set_battery_caption(if d.percent.is_some(){"Estimated battery"}else if mode==2{"Battery unknown"}else{"Battery unavailable"}.into());
 update_battery_text(ui,&d.value);ui.set_battery_band(d.band.into());ui.set_battery_voltage(d.voltage.into());ui.set_diagnostics(d.detail.into());
 if let Some(e)=snap.event.filter(|_|snap.reading.mode().is_some()){
  let i=e.dpi as usize;let effect=e.effect as usize;
  if i<6 && (1..=10).contains(&effect){ui.set_live_dpi(format!("Stage {}",i+1).into());ui.set_live_led(format!("{} LED",model::DPI_NAMES[i]).into());ui.set_live_colour(color(model::DPI_RGB[i]));ui.set_live_light(model::EFFECT_NAMES[effect-1].into());return;}
 }
 ui.set_live_dpi("Not reported".into());ui.set_live_led("".into());ui.set_live_light("Not reported".into());ui.set_live_colour(color([109,119,134]));
}
// Keep configuration confirmation inside Slint. No nested native modal loop.
fn show_dialog(ui:&MainWindow,mode:i32,message:&str){
 let rows=message.lines().map(|line|(line.chars().count()/48+1) as i32).sum::<i32>();
 ui.set_open_menu(0);
 ui.set_dialog_text(message.into());
 ui.set_dialog_rows(rows.max(3));
 ui.set_dialog_mode(mode);
 ui.invoke_focus_dialog();
}
// Confirmation stays in the visible Slint window, never a hidden native modal.
fn show_discard(ui:&MainWindow,pending:&Cell<&'static str>,action:&'static str){
 let (verb,detail)=match action{
  "exit"=>("Discard and exit","Unsaved macro changes will be lost if you exit."),
  "reload"=>("Discard and reload","Reload will discard unsaved macro changes and restore the saved profile."),
  "restore-macro"=>("Discard and restore","Restore macro will discard the unsaved changes to this macro."),
  "import-macro"=>("Continue to import","Importing a valid file will replace the unsaved changes to this macro."),
  _=>return,
 };
 pending.set(action);ui.set_discard_label(verb.into());
 show_dialog(ui,5,&format!("{detail}\nYour last valid saved macros will be preserved."));
}
#[cfg(windows)]
type PendingWrite=(pegasus_control::monitor::Selection,Mode,Group,settings::Draft);
#[cfg(windows)]
type RefreshJob=(Instant,std::sync::mpsc::Receiver<pegasus_control::monitor::Reading>);
#[cfg(windows)]
struct ApplyJob{rx:std::sync::mpsc::Receiver<Result<usize,String>>,active:usize,group:Group,draft:settings::Draft}
fn main()->Result<(),Box<dyn std::error::Error>>{
 // Isolate backend selection to this process and its native tray child.
 if cfg!(feature="software-repaired"){std::env::set_var("SLINT_BACKEND","winit-software");}
 #[cfg(windows)]
 let resume_session={
  let mut args=std::env::args().skip(1);
  if args.next().as_deref()==Some("--tray-resume"){args.next().and_then(|s|model::Resume::decode(&s))}else{None}
 };
 #[cfg(windows)]
 let _guard=match Exclusive::acquire(){Ok(g)=>g,Err(e)=>{
  if background::request_native_open(){return Ok(());}
  #[link(name="user32")] extern "system"{fn MessageBoxW(h:*mut std::ffi::c_void,text:*const u16,title:*const u16,flags:u32)->i32;}
  let text:Vec<u16>=e.encode_utf16().chain(Some(0)).collect();let title:Vec<u16>="Pegasus Control\0".encode_utf16().collect();
  unsafe{MessageBoxW(std::ptr::null_mut(),text.as_ptr(),title.as_ptr(),0x30);}
  return Ok(());
 }};
 // Load a transient close-to-tray journal before constructing the UI or
 // starting its worker. The exclusive process guard is already held.
 #[allow(unused_mut)] let mut initial_state=State::open(directory());
 #[cfg(windows)] let (resume_session,recovered_name)={
  match tray_recovery::Recovery::read(&initial_state.directory){
   Ok(Some(recovery))=>match recovery.restore(&mut initial_state){
    Ok((r,name))=>(Some(r),Some(name)),
    Err(e)=>{initial_state.set_notice(format!("Tray recovery: {e}"),false);(resume_session,None)}
   },
   Ok(None)=>(resume_session,None),
   Err(e)=>{initial_state.set_notice(format!("Tray recovery: {e}; file preserved."),false);(resume_session,None)}
  }
 };
 let ui=MainWindow::new()?;
 ui.set_software_quality(cfg!(feature="software-repaired"));
 #[cfg(windows)] if !cfg!(feature="software-repaired"){if let Some(im)=native_image("Kreo Pegasus",300,56,26){ui.set_brand_image(im);ui.set_brand_rendered(true);}}
 update_battery_text(&ui,"Unavailable");
 #[cfg(windows)]
 let worker=Rc::new(match resume_session{Some(r)=>live::Worker::start_with(selection(r.connection)),None=>live::Worker::start()});
 #[cfg(windows)] let refresh_job=Rc::new(RefCell::new(None::<RefreshJob>));
 #[cfg(windows)] let apply_job=Rc::new(RefCell::new(None::<ApplyJob>));
 #[cfg(windows)] let pending_write=Rc::new(RefCell::new(None::<PendingWrite>));
 #[cfg(windows)] let background=Rc::new(RefCell::new(None::<background::Background>));
 #[cfg(windows)] ui.set_background_supported(true);
 let hidden=Rc::new(Cell::new(false));
 // A regular Windows taskbar minimize is separate from Close-to-tray.
 let minimized=Rc::new(Cell::new(false));
 let state=Rc::new(RefCell::new(initial_state));
 let discard=Rc::new(Cell::new(""));
 #[cfg(windows)] let record_job=Rc::new(RefCell::new(None::<native_record::Job>));
 #[cfg(windows)] let capture_job=Rc::new(RefCell::new(None::<native_capture::Job>));
 #[cfg(windows)] let capture_timer=Rc::new(slint::Timer::default());
 #[cfg(windows)] {ui.set_recording_supported(true);ui.set_capture_supported(true);}
 #[cfg(windows)] if let Some(r)=resume_session{
  if recovered_name.is_none(){state.borrow_mut().restore_tray_session(r);}ui.set_connection(r.connection);ui.set_page(r.page);
 }
 sync(&ui,&state.borrow());ui.set_new_profile({
  let s=state.borrow();s.bank.profiles[s.profile_slot].name.as_str().into()
 });
 #[cfg(windows)] if let Some(name)=recovered_name.as_ref(){ui.set_new_profile(name.as_str().into());}
 #[cfg(windows)] let preferences_path=app_preferences::path(&state.borrow().directory);
 #[cfg(windows)] {
  let error=match app_preferences::load_background(&preferences_path){
   Ok(true)=>match background::Background::start(){
    Ok(tray)=>{*background.borrow_mut()=Some(tray);ui.set_background_enabled(true);None},
    Err(e)=>Some(format!("Background mode unavailable: {e}")),
   },
   Ok(false)=>None,
   Err(e)=>Some(format!("Unable to load application preferences: {e}")),
  };
  if let Some(e)=error{
   let mut s=state.borrow_mut();
   let message=if s.notice.is_empty(){e}else{format!("{} · {e}",s.notice)};
   s.set_notice(message.clone(),false);ui.set_notice(message.into());
  }
 }
 let light_timer=Rc::new(slint::Timer::default());
 #[cfg(windows)] let last_snapshot=Rc::new(RefCell::new(None::<live::Snapshot>));
 let animation_state=Rc::new(RefCell::new(None::<([[u8;3];12],u32,u32,usize)>));
 let update_animation={
  let weak=ui.as_weak();let state=state.clone();let previous=animation_state.clone();let hidden=hidden.clone();let minimized=minimized.clone();let start=Instant::now();
  Rc::new(move ||{
    let Some(ui)=weak.upgrade() else{return;};
    if hidden.get() || minimized.get() || ui.get_page()!=2{return;}
    if let Ok(mut s)=state.try_borrow_mut(){
      let colours=model::light(&s.draft,start.elapsed().as_secs_f32(),s.trigger);
      s.trigger=(s.trigger-0.033).max(0.);
      let (w,h)=if cfg!(feature="software-repaired"){lighting_strip::dimensions(ui.get_led_strip_width(),ui.window().scale_factor())}else{(0,0)};
      let frame=(colours,w,h,s.draft.effect.index());
      if previous.borrow().as_ref()!=Some(&frame){
        if cfg!(feature="software-repaired"){
         if s.draft.effect!=settings::Effect::Off{
          let rgba=lighting_strip::rgba(colours,w,h);
          let buf=slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba,w,h);
          ui.set_led_strip_image(slint::Image::from_rgba8(buf));
         }else{ui.set_led_strip_image(slint::Image::default());}
        }else{
         let model=ui.get_led_colours();if model.row_count()==12{for (i,rgb) in colours.into_iter().enumerate(){model.set_row_data(i,color(rgb));}}else{ui.set_led_colours(ModelRc::new(VecModel::from(colours.into_iter().map(color).collect::<Vec<_>>())));}
        }
        *previous.borrow_mut()=Some(frame);
      }
    }
  })
 };
 let restart_animation={
  let weak=ui.as_weak();let timer=light_timer.clone();let animation=update_animation.clone();let hidden=hidden.clone();let minimized=minimized.clone();
  Rc::new(move||{timer.stop();let Some(ui)=weak.upgrade()else{return;};if !hidden.get() && !minimized.get() && ui.get_page()==2{animation();
   if ui.get_effect()>1{let tick=animation.clone();timer.start(slint::TimerMode::Repeated,Duration::from_millis(33),move||tick());}
  }})
 };
 {
 let weak=ui.as_weak();let state=state.clone();
 let animation=update_animation.clone();let restart=restart_animation.clone();
 #[cfg(windows)] let last_snapshot=last_snapshot.clone();
 #[cfg(windows)] let worker=worker.clone();
 #[cfg(windows)] let background=background.clone();
 #[cfg(windows)] let preferences_path=preferences_path.clone();
 #[cfg(windows)] let recording=record_job.clone();
 #[cfg(windows)] let capturing=capture_job.clone();
 #[cfg(windows)] let refreshing=refresh_job.clone();
 ui.on_number(move |kind,index,value|{
  let Some(ui)=weak.upgrade()else{return;};
  if ui.get_applying() || ui.get_dialog_mode()!=0{return;}
  #[cfg(windows)] if recording.borrow().is_some() || capturing.borrow().is_some(){return;}
  if kind=="background"{
   #[cfg(windows)] {
    let mut bg=background.borrow_mut();
    let enabled=value!=0;
    let result=if enabled==bg.is_some(){Ok(())}
     else if enabled{
      // Create the tray first; commit the preference only if both steps succeed.
      background::Background::start().and_then(|tray|{
       app_preferences::save_background(&preferences_path,true)?;
       *bg=Some(tray);Ok(())
      })
     }else{
      app_preferences::save_background(&preferences_path,false).map(|_|{*bg=None;})
     };
    ui.set_background_enabled(bg.is_some());
    let mut s=state.borrow_mut();
    match result{
     Ok(())=>{s.set_notice(String::new(),true);ui.set_notice("".into());},
     Err(e)=>{let message=format!("Unable to change background preference: {e}");s.set_notice(message.clone(),false);ui.set_notice(message.into());},
    }
   }
   return;
  }
  if kind=="connection"{
   #[cfg(windows)] {*refreshing.borrow_mut()=None;ui.set_refreshing(false);ui.set_refresh_dim(false);}
   clear_status(&ui);
   #[cfg(windows)] { *last_snapshot.borrow_mut()=None; }
   #[cfg(windows)] let _=worker.send.send(live::Command::Select(selection(value)));
   return;
  }
  let Ok(mut s)=state.try_borrow_mut()else{return;};
  let i=index.max(0) as usize;let v=value.max(0) as usize;
  if kind=="scroll-value" && (1..=20).contains(&v){s.scroll=v.to_string();ui.set_scroll_value(v as i32);ui.set_scroll(s.scroll.as_str().into());return;}
  // Event actions update only the macro editor; no global sync, library model
  // rebuild, telemetry or lighting animation work on repeated Up/Down clicks.
  if kind=="edit-event" || kind=="event-select"{
   let result=if kind=="edit-event"{s.edit_event(v)}else{s.select_event(v)};
   s.set_notice(result.err().unwrap_or_default(),false);
   if kind=="edit-event"{s.queue_macro_save(Instant::now());sync_macro_editor(&ui,&s);sync_macro_save(&ui,&s);}else{sync_event_selection(&ui,&s);}
   ui.set_notice(s.notice.as_str().into());return;
  }
  let result:Result<(),String>=(||{
   match kind.as_str(){
    "rate"=>s.draft.rate=*model::RATES.get(v).ok_or("Invalid rate")?,
    "lod" if v<2=>s.draft.lod=v as u8+1,
    "sleep" if v<9=>s.draft.sleep=v as u8+1,
    "scroll-value" if (1..=20).contains(&v)=>s.scroll=v.to_string(),
    "motion"=>s.draft.motion_sync=v!=0,
    "move-off"=>s.draft.move_off=v!=0,
    "dpi-enabled" if i<6=>s.draft.dpi[i].enabled=v!=0,
    "active-dpi" if v<6=>s.draft.active_dpi=v as u8,
    "effect"=>s.draft.effect=*settings::EFFECT_ORDER.get(v).ok_or("Invalid effect")?,
    "colour"=>{let c=*settings::COLOURS.get(v).ok_or("Invalid colour")?;if s.draft.effect==settings::Effect::Breathing{s.draft.breathing_colour=c;}else{s.draft.static_colour=c;}},
    "brightness" if (1..=3).contains(&v)=>{let e=s.draft.effect.index();s.draft.brightness[e]=v as u8;},
    "speed" if (1..=5).contains(&v)=>{let e=s.draft.effect.index();s.draft.speed[e]=v as u8;},
    "button-slot" if v<3=>s.button=v,
    "category" if i<3=>{let a=buttons::category_action(v,0).ok_or("Invalid category")?;s.button=i;s.set_assignment(a);},
    "button-action" if i<3=>{let (cat,_)=buttons::category_position(s.draft.buttons[i].action).ok_or("Invalid category")?;let a=buttons::category_action(cat,v).ok_or("Invalid action")?;s.button=i;s.set_assignment(a);},
    "macro-slot" if v<macros::LIBRARY_SIZE=>{s.macro_slot=v;s.event_line="1".into();let _=s.select_event(0);},
    "profile-index" if v<s.bank.profiles.len()=>{s.profile_slot=v;ui.set_new_profile(s.bank.profiles[v].name.as_str().into());},
    _=>return Err("Unsupported control value".into())
   }Ok(())
  })();
  s.set_notice(result.err().unwrap_or_default(),false);sync(&ui,&s);drop(s);if kind=="effect"{restart();}else{animation();}
 });
 }
 {
 let weak=ui.as_weak();let state=state.clone();
 let restart=restart_animation.clone();let animation=update_animation.clone();let previous=animation_state.clone();let discard=discard.clone();
 #[cfg(windows)] let worker=worker.clone();
 #[cfg(windows)] let recording=record_job.clone();
 #[cfg(windows)] let capturing=capture_job.clone();
 #[cfg(windows)] let refreshing=refresh_job.clone();
 #[cfg(windows)] let applying=apply_job.clone();
 #[cfg(windows)] let pending=pending_write.clone();
 #[cfg(windows)] let last=last_snapshot.clone();
 #[cfg(windows)] let capture_tick=capture_timer.clone();
 ui.on_action(move |kind,index,value|{
  let Some(ui)=weak.upgrade()else{return;};
  if ui.get_applying(){return;}
  #[cfg(windows)] if capturing.borrow().is_some(){
   if kind=="cancel-dialog"{
    capturing.borrow_mut().take();capture_tick.stop();close_capture(&ui);return;
   }
   if kind=="capture-use"{
    // Never accept a partial capture or stale selection.
    let ready=capturing.borrow().as_ref().and_then(|job|job.selected());
    if let Some(value)=ready{
     let Some(job)=capturing.borrow_mut().take()else{return;};
     let Ok(mut s)=state.try_borrow_mut()else{drop(job);capture_tick.stop();close_capture(&ui);return;};
     let (message,temporary)=match s.accept_capture(job.active,job.slot,&job.original,value){
      Ok(())=>("Captured assignment. Apply changes to write it to the mouse.".into(),true),
      Err(e)=>(e,false),
     };
     drop(job);capture_tick.stop();close_capture(&ui);s.set_notice(message,temporary);sync(&ui,&s);
    }
    return;
   }
   if let Some(job)=capturing.borrow().as_ref(){
    match kind.as_str(){
     "capture-start"=>{ui.invoke_focus_dialog();job.start();},
     "capture-outside"=>job.outside(),
     "capture-mouse-down" if index>=0=>job.mouse(index as usize,true),
     "capture-mouse-up" if index>=0=>job.mouse(index as usize,false),
     _=>{},
    }
    sync_capture(&ui,job);
   }
   return;
  }
  #[cfg(windows)] if recording.borrow().is_some(){
   if kind=="cancel-dialog"{
    recording.borrow_mut().take();capture_tick.stop();close_record(&ui);return;
   }
   if kind=="record-append"||kind=="record-replace"{
    if kind=="record-replace" && ui.get_record_has_existing() && !ui.get_record_replace_confirm(){
     ui.set_record_replace_confirm(true);return;
    }
    let mode=if kind=="record-append"{pegasus_control::recording::Commit::Append}else{pegasus_control::recording::Commit::Replace};
    let combined=recording.borrow().as_ref().and_then(|job|job.combined(mode));
    ui.set_record_replace_confirm(false);
    if let Some(text)=combined{
     let Some(job)=recording.borrow_mut().take()else{return;};
     let Ok(mut s)=state.try_borrow_mut()else{drop(job);capture_tick.stop();close_record(&ui);return;};
     let (message,temporary)=match s.accept_recording(job.active,job.slot,&job.original,&text){
      Ok(())=>match s.flush_macro_save(){
       Ok(_) if !s.macro_unsaved(job.slot)=>("Recording saved locally.".into(),true),
       Ok(_)=>("Recording retained in editor; macro is not yet saved.".into(),false),
       Err(e)=>(format!("Recording retained in editor. Autosave: {e}"),false),
      },Err(e)=>(e,false),
     };
     drop(job);capture_tick.stop();close_record(&ui);s.set_notice(message,temporary);sync(&ui,&s);
    }else if let Some(job)=recording.borrow().as_ref(){sync_record(&ui,job);}
    return;
   }
   if let Some(job)=recording.borrow().as_ref(){
    match kind.as_str(){
     "record-start"=>{ui.set_record_replace_confirm(false);ui.invoke_focus_dialog();job.start(ui.get_record_timing(),ui.get_record_fixed().as_str(),ui.get_record_movement(),ui.window().scale_factor());},
     "record-stop"=>job.stop(),
     "record-outside"=>job.outside(),
     _=>{},
    }
    sync_record(&ui,job);
   }
   return;
  }
  let mut kind=kind;
  let mut confirmed_discard=false;
  if kind=="confirm-discard"{
   if ui.get_dialog_mode()!=5{return;}
   let action=discard.replace("");
   ui.set_dialog_mode(0);
   if action=="exit"{let _=slint::quit_event_loop();return;}
   if action.is_empty(){return;}
   kind=action.into();confirmed_discard=true;
  }
  if kind=="cancel-dialog"{
   discard.set("");
   #[cfg(windows)] {*pending.borrow_mut()=None;}
   ui.set_dialog_mode(0);return;
  }
  if kind=="confirm-apply"{
   #[cfg(windows)] {
    if ui.get_dialog_mode()!=1 || applying.borrow().is_some() || refreshing.borrow().is_some() || recording.borrow().is_some() || capturing.borrow().is_some(){return;}
    let Some((selected,mode,group,draft))=pending.borrow_mut().take()else{ui.set_dialog_mode(0);return;};
    ui.set_dialog_mode(0);
    let snap=worker.current();
    if selection(ui.get_connection())!=selected || snap.selection!=selected || snap.reading.mode()!=Some(mode){
     show_dialog(&ui,2,"Connection changed or is no longer verified. No settings sent.");return;
    }
    ui.set_applying(true);
    let (tx,rx)=std::sync::mpsc::channel();
    let log_dir=directory();
    let active=state.borrow().bank.active;let saved_draft=draft.clone();
    let job=live::Command::Job(Box::new(move||{
     let mut trace=apply_trace::Trace::new();
     trace.line(&format!("Pegasus Control {} | mode={mode:?} group={group:?} selection={selected:?}",env!("CARGO_PKG_VERSION")));
     let result=(||{
      use pegasus_control::{monitor::Presence,transport::{self,WindowsLink}};
      if transport::presence(selected)?!=Presence::One(mode){return Err("Connection changed. No settings sent.".into());}
      let link=WindowsLink::open(mode,true)?;
      trace.line("Device interface opened and descriptor verified");
      let mut link=apply_trace::TracingLink::new(link,&mut trace);
      // Core performs a fresh status query before the first settings
      // packet, then stops on the first missing/mismatched acknowledgement.
      settings::apply_draft(&mut link,mode,&draft,group,|_|{}).map_err(|e|format!("{e}. Settings may be partially applied; do not retry blindly."))
     })();
     trace.line(&format!("RESULT: {result:?}"));
     // Persist only after the transaction ends. A later success does not overwrite the last failure.
     let failed=result.is_err();
     // Preserve a successful recovery trace across later ordinary successes.
     // This is diagnostic only; successful replays still require every ACK.
     if !failed && trace.saw_mixed_open(){
      let _=trace.save(&log_dir.join("PegasusControl.last-recovered-apply.txt"));
     }
     let file=if failed{"PegasusControl.last-failed-apply.txt"}else{"PegasusControl.last-successful-apply.txt"};
     let result=match trace.save(&log_dir.join(file)){
      Ok(())=>result,
      Err(e)=>match result{
       Err(original)=>Err(format!("{original}\nDiagnostic file could not be saved: {e}")),
       Ok(n)=>Ok(n), // Never report a successful hardware write as a transaction failure.
      },
     };
     let _=tx.send(result);
    }));
    if worker.send.send(job).is_ok(){
     *applying.borrow_mut()=Some(ApplyJob{rx,active,group,draft:saved_draft});*last.borrow_mut()=None;
     ui.set_write_ready(false);ui.set_notice("Applying configuration...".into());
    }else{ui.set_applying(false);ui.set_notice("Status worker unavailable. No settings sent.".into());}
   }
   return;
  }
  if ui.get_dialog_mode()!=0{return;}
  #[cfg(windows)] {
   if recording.borrow().is_some() || capturing.borrow().is_some(){return;}
   if kind=="capture-button" && ui.get_page()==3 && (0..3).contains(&index){
    let Ok(s)=state.try_borrow()else{return;};
    let slot=index as usize;
    let original=s.draft.buttons[slot].clone();
    let name=buttons::name(original.action).unwrap_or("Input");
    match native_capture::Job::open(s.bank.active,slot,original){
     Ok(job)=>{
      ui.set_open_menu(0);ui.set_capture_title(format!("Capture {name}").into());
      ui.set_capture_instruction(match name{
       "Combo Key"=>"Hold a modifier and one ordinary key together, then release every key.",
       "Fire Key"=>"Click Left, Right or Middle inside the capture area. Count and delay stay unchanged.",
       "Keyboard Repeat"=>"Press and release one supported key. Count and interval stay unchanged.",
       _=>"Press and release one supported keyboard key.",
      }.into());
      ui.set_capture_mouse_mode(name=="Fire Key");
      sync_capture(&ui,&job);*capturing.borrow_mut()=Some(job);
      ui.set_capture_active(true);ui.set_dialog_mode(3);ui.invoke_focus_dialog();
      let weak=ui.as_weak();let jobs=capturing.clone();
      // Update only this small overlay; no animation timer at idle.
      capture_tick.start(slint::TimerMode::Repeated,Duration::from_millis(33),move||{
       if let Some(ui)=weak.upgrade(){if let Some(job)=jobs.borrow().as_ref(){sync_capture(&ui,job);}}
      });
     }
     Err(e)=>ui.set_notice(e.into()),
    }
    return;
   }
   if kind=="record-macro" && ui.get_page()==4{
    let Ok(s)=state.try_borrow()else{return;};
    match native_record::Job::open(s.bank.active,s.macro_slot,s.draft.macros[s.macro_slot].text.clone()){
     Ok(job)=>{
      ui.set_open_menu(0);ui.set_record_timing(0);ui.set_record_fixed("100".into());ui.set_record_movement(false);
      ui.set_record_has_existing(!job.original.trim().is_empty());ui.set_record_replace_confirm(false);
      sync_record(&ui,&job);*recording.borrow_mut()=Some(job);
      ui.set_recording_active(true);ui.set_dialog_mode(4);ui.invoke_focus_dialog();
      let weak=ui.as_weak();let jobs=recording.clone();
      capture_tick.start(slint::TimerMode::Repeated,Duration::from_millis(33),move||{
       if let Some(ui)=weak.upgrade(){if let Some(job)=jobs.borrow().as_ref(){sync_record(&ui,job);}}
      });
     }
     Err(e)=>ui.set_notice(e.into()),
    }
    return;
   }
  }
  if kind=="refresh"{
   #[cfg(windows)] {
    if refreshing.borrow().is_some(){return;}
    let (tx,rx)=std::sync::mpsc::channel();
    if worker.send.send(live::Command::Refresh(Some(tx))).is_ok(){
     *refreshing.borrow_mut()=Some((Instant::now(),rx));
     ui.set_refreshing(true);ui.set_refresh_dim(true);ui.set_notice("".into());
    }else{ui.set_notice("Status worker unavailable.".into());}
   }
   return;
  }
  if kind=="apply" || kind=="select-stage"{
   #[cfg(windows)] {
    if refreshing.borrow().is_some() || applying.borrow().is_some() || !ui.get_write_ready(){return;}
    let selected=selection(ui.get_connection());
    let snap=worker.current();
    if snap.selection!=selected{ui.set_notice("Wait for a verified active connection.".into());return;}
    let Some((mode,group))=write_plan::target(ui.get_page(),kind=="select-stage",selected,&snap.reading)else{
     ui.set_notice("No verified connection for this settings group.".into());return;
    };
    let draft=match state.try_borrow(){
     Ok(s)=>match s.collect(){Ok(d)=>d,Err(e)=>{ui.set_notice(e.into());return;}},
     Err(_)=>return,
    };
    let message=match write_plan::confirmation(mode,group,&draft,kind=="select-stage"){
     Ok(m)=>m,Err(e)=>{ui.set_notice(e.into());return;}
    };
    // Capture the exact draft shown to the user. No job is queued here.
    *pending.borrow_mut()=Some((selected,mode,group,draft));
    show_dialog(&ui,1,&message);
   }
   return;
  }
  let Ok(mut s)=state.try_borrow_mut()else{return;};
  let v=value.to_string();let i=index.max(0) as usize;
  // Raw editable fields are stored without resetting focus or caret on each keystroke.
  match kind.as_str(){
   "scroll"=>{s.scroll=v;return;},
   "dpi-value" if i<6=>{s.dpi[i]=v;return;},
   "parameter" if i<3=>{s.draft.buttons[i].parameter=v;return;},
   "macro-name"=>{let slot=s.macro_slot;s.draft.macros[slot].name=v;s.queue_macro_save(Instant::now());sync_macro_library(&ui,&s);sync_macro_save(&ui,&s);return;},
   "macro-text"=>{s.replace_macro_text(&v);s.queue_macro_save(Instant::now());sync_lines(&ui,&s);sync_macro_save(&ui,&s);return;},
   "event-line"=>{s.event_line=v;return;},
   "event-text"=>{s.event_text=v;return;},
   "lighting-trigger"=>{s.trigger=1.;drop(s);animation();return;},
   "lighting-resize"=>{drop(s);animation();return;},
    "page"=>{
    if cfg!(feature="software-repaired") && ui.get_page()!=2{ui.set_led_strip_image(slint::Image::default());}
    sync(&ui,&s);drop(s);
    *previous.borrow_mut()=None;restart();
    return;
   },
   _=>{}
  }
  if !confirmed_discard{
   let action=match kind.as_str(){
    "reload" if !s.unsaved_macro_slots().is_empty()=>Some("reload"),
    "restore-macro" if s.macro_unsaved(s.macro_slot)=>Some("restore-macro"),
    "import-macro" if s.macro_unsaved(s.macro_slot)=>Some("import-macro"),
    _=>None,
   };
   if let Some(action)=action{show_discard(&ui,&discard,action);return;}
  }
  let result:Result<String,String>=(||{
   match kind.as_str(){
    "save"=>{s.save()?;Ok("Draft saved locally.".into())},
    "reload"=>{s.reload()?;Ok("Saved draft restored.".into())},
    "load-profile"=>{s.flush_macro_save()?;s.load_profile()?;Ok("Profile loaded locally.".into())},
    "new-profile"=>{let name=s.suggested_name(&v,"New profile");s.new_profile(&name,settings::Draft::default())?;ui.set_new_profile(name.as_str().into());Ok(format!("Created {name}; use selected to switch."))},
    "duplicate-profile"=>{if s.profile_slot==s.bank.active{s.flush_macro_save()?;}let p=&s.bank.profiles[s.profile_slot];let fallback=format!("{} copy",p.name.chars().take(16).collect::<String>());let name=s.suggested_name(&v,&fallback);let d=p.draft.clone();s.new_profile(&name,d)?;ui.set_new_profile(name.as_str().into());Ok(format!("Duplicated saved profile as {name}."))},
    "syntax"=>Ok("PRESS A / DELAY 100 / RELEASE A / MOUSEPRESS LEFT / MOUSERELEASE LEFT / MOVE 10 0. Match every press with its release.".into()),
    "rename-profile"=>{let mut next=s.bank.clone();next.rename(s.profile_slot,&v)?;s.commit_bank(next)?;Ok("Profile renamed.".into())},
    "delete-profile"=>{let mut next=s.bank.clone();next.delete(s.profile_slot)?;s.commit_bank(next)?;s.profile_slot=s.bank.active;ui.set_new_profile(s.bank.active().name.as_str().into());Ok("Profile deleted.".into())},
    "import-profile"=>{if let Some(p)=choose(false,false)?{let draft=profiles::import(&p)?;let name=s.suggested_name(&v,"Imported profile");s.new_profile(&name,draft)?;ui.set_new_profile(name.as_str().into());Ok(format!("Imported {name}."))}else{Ok(String::new())}},
    "export-profile"=>{if s.profile_slot==s.bank.active{s.flush_macro_save()?;}let d=&s.bank.profiles[s.profile_slot].draft;if let Some(p)=choose(true,false)?{profiles::export_new(&p,d)?;Ok("Selected saved profile exported.".into())}else{Ok(String::new())}},
    "import-macro"=>{if let Some(p)=choose(false,true)?{s.import_macro(&p)?;s.flush_macro_save()?;Ok("Macro imported and saved locally.".into())}else{Ok(String::new())}},
    "export-macro"=>{let m=&s.draft.macros[s.macro_slot];if let Some(p)=choose(true,true)?{pegasus_control::macro_files::export_new(&p,m)?;Ok("Macro exported.".into())}else{Ok(String::new())}},
    "validate-macro"=>{s.validate_macro()?;s.flush_macro_save()?;Ok("Macro validated.".into())},
    "restore-macro"=>{s.restore_macro();Ok("Selected macro restored from active saved profile.".into())},
    "preview"=>{let group=match ui.get_page(){0=>Group::Performance,1=>Group::Dpi,2=>Group::Lighting,3|4=>Group::Buttons,_=>return Err("Choose a settings page.".into())};let text=s.preview(if i==1{Mode::Wired}else{Mode::Wireless},group)?;let path=s.directory.join("PegasusControl.preview.txt");std::fs::write(&path,text).map_err(|e|e.to_string())?;Ok(format!("Offline preview saved: {}",path.display()))},
    _=>Err("Unknown command".into())
   }
  })();match result{Ok(message)=>s.set_notice(message,true),Err(e)=>s.set_notice(e,false)}sync(&ui,&s);drop(s);restart();
 });
 }
 {
  let hidden=hidden.clone();let animation=light_timer.clone();let close_ui=ui.as_weak();let close_state=state.clone();let discard=discard.clone();
  #[cfg(windows)] let background=background.clone();
  #[cfg(windows)] let recording=record_job.clone();
 #[cfg(windows)] let capturing=capture_job.clone();
  #[cfg(windows)] let pending=pending_write.clone();
  #[cfg(windows)] let capture_tick=capture_timer.clone();
  ui.window().on_close_requested(move||{
   if close_ui.upgrade().is_some_and(|ui|ui.get_applying()){return slint::CloseRequestResponse::KeepWindowShown;}
   #[cfg(windows)] if recording.borrow().is_some(){
    recording.borrow_mut().take();capture_tick.stop();
    if let Some(ui)=close_ui.upgrade(){close_record(&ui);}
    return slint::CloseRequestResponse::KeepWindowShown;
   }
   #[cfg(windows)] if capturing.borrow().is_some(){
    capturing.borrow_mut().take();capture_tick.stop();
    if let Some(ui)=close_ui.upgrade(){close_capture(&ui);}
    return slint::CloseRequestResponse::KeepWindowShown;
   }
   if let Some(ui)=close_ui.upgrade(){
    ui.set_open_menu(0);
    if ui.get_dialog_mode()!=0{
     #[cfg(windows)] {*pending.borrow_mut()=None;}
     discard.set("");ui.set_dialog_mode(0);return slint::CloseRequestResponse::KeepWindowShown;
    }
    let Ok(mut s)=close_state.try_borrow_mut()else{return slint::CloseRequestResponse::KeepWindowShown;};
    flush_macro_save(&ui,&mut s);
    // Transfer clean sessions directly and unsaved sessions via a recovery
    // journal. If either transfer is unsafe, keep the live window in RAM.
    // Never save or discard an unfinished value merely to reduce RAM.
    #[cfg(windows)] let hiding=background.borrow().is_some();
    #[cfg(not(windows))] let hiding=false;
    #[cfg(windows)] if hiding && !ui.get_refreshing(){
     let prepared=(||->Result<(model::Resume,bool),String>{
      if tray_recovery::pending(&s.directory){return Err("An unresolved tray recovery file exists.".into());}
      let placement=background::placement().ok_or("Window placement unavailable")?;
      let name=ui.get_new_profile();
      if let Some(session)=s.tray_resume(ui.get_connection(),ui.get_page(),name.as_str(),placement){
       return Ok((session,false));
      }
      let recovery=tray_recovery::Recovery::capture(&s,ui.get_connection(),ui.get_page(),name.as_str(),placement)?;
      recovery.write(&s.directory)?;Ok((recovery.resume,true))
     })();
     match prepared{
      Ok((session,journal))=>{
       match tray_handoff::start(session){
        Ok(mut child)=>{
         if slint::quit_event_loop().is_ok(){drop(background.borrow_mut().take());hidden.set(true);animation.stop();return slint::CloseRequestResponse::HideWindow;}
         let _=child.kill();let _=child.wait();
        },
        Err(e)=>{let message=format!("Native tray unavailable: {e}");s.set_notice(message.clone(),true);ui.set_notice(message.into());}
       }
       // If the sidecar didn't take over, the live draft is still in RAM.
       // Remove only the journal just created by this attempt.
       if journal{if let Err(e)=tray_recovery::remove(&s.directory){s.set_notice(e.clone(),false);ui.set_notice(e.into());}}
      },
      Err(e)=>{let message=format!("Keeping window in background: {e}");s.set_notice(message.clone(),false);ui.set_notice(message.into());}
     }
    }
    if !hiding&&!s.unsaved_macro_slots().is_empty(){
     show_discard(&ui,&discard,"exit");return slint::CloseRequestResponse::KeepWindowShown;
    }
   }
   #[cfg(windows)] if background.borrow().is_some(){
    hidden.set(true);animation.stop();return slint::CloseRequestResponse::HideWindow;
   }
   let _=slint::quit_event_loop();
   slint::CloseRequestResponse::HideWindow
  });
 }
 #[cfg(windows)] let restore_placement=Rc::new(Cell::new(resume_session.map(|r|r.placement)));
 #[cfg(windows)] let placement_tick=restore_placement.clone();
 #[cfg(windows)] let placement_attempts=Cell::new(4u8);
 let weak=ui.as_weak();let timer=slint::Timer::default();
 #[cfg(windows)] let recording=record_job.clone();
 #[cfg(windows)] let capturing=capture_job.clone();
 #[cfg(windows)] let capture_tick=capture_timer.clone();
 let recorder_state=state.clone();
 #[cfg(windows)] let worker_tick=worker.clone();
 #[cfg(windows)] let refreshing=refresh_job.clone();
 #[cfg(windows)] let applying=apply_job.clone();
 #[cfg(windows)] let pending=pending_write.clone();
 #[cfg(windows)] let last=last_snapshot.clone();
 #[cfg(windows)] let tray_state=background.clone();
 let hidden_tick=hidden.clone();let resume=restart_animation.clone();
 #[cfg(windows)] let minimized_tick=minimized.clone();
 #[cfg(windows)] let suspend=light_timer.clone();
 #[cfg(windows)] let restore_attempts=Cell::new(0u8);
 #[cfg(windows)] let foreground_tick=Cell::new(false);
 timer.start(slint::TimerMode::Repeated,Duration::from_millis(350),move||{
  if let Some(ui)=weak.upgrade(){
   if let Ok(mut s)=recorder_state.try_borrow_mut(){
    if let Some(expired)=s.expire_notice(Instant::now()){if ui.get_notice().as_str()==expired.as_str(){ui.set_notice("".into());}}
    if !ui.get_applying() && ui.get_dialog_mode()==0 && s.macro_save_ready(Instant::now()){
     flush_macro_save(&ui,&mut s);
    }
   }
   #[cfg(windows)] {
    if let Some(p)=placement_tick.get(){
     if background::apply_placement(p){placement_tick.set(None);redraw_surface(&ui);}
     else {let n=placement_attempts.get().saturating_sub(1);placement_attempts.set(n);if n==0{placement_tick.set(None);}}
    }
    let refresh_done={
     let jobs=refreshing.borrow();
     jobs.as_ref().filter(|(started,_)|started.elapsed()>=Duration::from_millis(500)).and_then(|(_,rx)|match rx.try_recv(){
      Ok(r)=>Some(write_plan::refresh_message(&r)),
      Err(std::sync::mpsc::TryRecvError::Disconnected)=>Some("Status check cancelled or unavailable."),
      Err(std::sync::mpsc::TryRecvError::Empty)=>None,
     })
    };
    if let Some(message)=refresh_done{
     *refreshing.borrow_mut()=None;ui.set_refreshing(false);ui.set_refresh_dim(false);
     ui.set_notice(message.into());
     if let Ok(mut s)=recorder_state.try_borrow_mut(){s.set_notice(message.into(),matches!(message,"Status refreshed."|"Bluetooth connection refreshed."));}
    }
    if ui.get_refreshing(){ui.set_refresh_dim(!ui.get_refresh_dim());}
    let apply_done={
     let jobs=applying.borrow();
     jobs.as_ref().and_then(|job|match job.rx.try_recv(){
      Ok(r)=>Some(r),
      Err(std::sync::mpsc::TryRecvError::Disconnected)=>Some(Err("Configuration worker stopped; hardware state unknown.".into())),
      Err(std::sync::mpsc::TryRecvError::Empty)=>None,
     })
    };
    if let Some(result)=apply_done{
     let finished=applying.borrow_mut().take().expect("completed apply job");
     ui.set_applying(false);*last.borrow_mut()=None;
     let (message,temporary,failed)=match result{
      Ok(_)=>match recorder_state.try_borrow_mut(){
       Ok(mut s)=>match s.save_applied(finished.active,finished.group,&finished.draft){
        Ok(())=>("Settings applied and saved.".into(),true,false),
        Err(e)=>(format!("Settings applied, but profile could not be saved: {e}"),false,false),
       },
       Err(_)=>("Settings applied, but profile could not be saved.".into(),false,false),
      },
      Err(e)=>(e,false,true),
     };
     if let Ok(mut s)=recorder_state.try_borrow_mut(){s.set_notice(message.clone(),temporary);sync(&ui,&s);}
     ui.set_notice(message.clone().into());
     if failed{show_dialog(&ui,2,&message);}
    }
    // Tray status must be refreshed before the hidden-window early return.
    // Reuse the existing worker snapshot; do not start any extra HID polling.
    let snap=worker_tick.current();
    if let Some(bg)=tray_state.borrow().as_ref(){
     let selected=ui.get_connection();
     let reading=if !ui.get_applying()&&snap.selection==selection(selected){Some(&snap.reading)}else{None};
     bg.update_tooltip(&model::tray_tooltip(reading,selected));
    }
    if ui.get_applying(){return;}
    if capturing.borrow().is_some() && background::is_main_minimized(){
     capturing.borrow_mut().take();capture_tick.stop();close_capture(&ui);
    }
    if recording.borrow().is_some() && background::is_main_minimized(){
     recording.borrow_mut().take();capture_tick.stop();close_record(&ui);
    }
    if recording.borrow().is_some() || capturing.borrow().is_some(){return;}
    let event=tray_state.borrow().as_ref().map(|b|b.event()).unwrap_or(0);
    if event==tray::EXIT{
     let Ok(mut s)=recorder_state.try_borrow_mut()else{return;};
     flush_macro_save(&ui,&mut s);
     if s.unsaved_macro_slots().is_empty(){let _=slint::quit_event_loop();return;}
     drop(s);
     if ui.show().is_ok(){
      hidden_tick.set(false);*last.borrow_mut()=None;resume();restore_attempts.set(4);
      background::restore_main_window();redraw_surface(&ui);
      *pending.borrow_mut()=None;show_discard(&ui,&discard,"exit");
     }else{ui.set_notice("Unable to open the unsaved macro warning. Exit cancelled.".into());}
     return;
    }
    if event==tray::OPEN || event==background::LOST{
     if event==background::LOST{*tray_state.borrow_mut()=None;ui.set_background_enabled(false);ui.set_notice("Tray icon lost; background disabled.".into());}
     match ui.show(){
      Ok(())=>{hidden_tick.set(false);*last.borrow_mut()=None;resume();restore_attempts.set(4);}
      Err(_)=>{let _=slint::quit_event_loop();return;}
     }
    }
    if restore_attempts.get()>0{
     // Native restoration may need a tick if Winit recreated the window.
     if background::restore_main_window(){restore_attempts.set(0);redraw_surface(&ui);}
     else{
      let remaining=restore_attempts.get()-1;restore_attempts.set(remaining);
      if remaining==0{
       *tray_state.borrow_mut()=None;ui.set_background_enabled(false);
       ui.set_notice("Tray restoration unavailable; background disabled.".into());
      }
     }
    }
    // The native Minimize button always keeps the window on the taskbar.
    // Only the close handler hides it to the tray. Stop preview animation
    // during normal minimization too, then resume on taskbar restoration.
    let iconic=background::is_main_minimized();
    if minimized_tick.replace(iconic)!=iconic{
     if iconic{suspend.stop();ui.set_open_menu(0);}
     else if !hidden_tick.get(){resume();redraw_surface(&ui);}
    }
    if cfg!(feature="software-repaired"){
     let foreground=!hidden_tick.get() && !iconic && background::is_main_foreground();
     if foreground_tick.replace(foreground)!=foreground && foreground{redraw_surface(&ui);}
    }
    if hidden_tick.get() || iconic{return;}
    if snap.selection==selection(ui.get_connection()) && last.borrow().as_ref()!=Some(&snap){
      telemetry(&ui,&snap);*last.borrow_mut()=Some(snap);
    }
   }
   #[cfg(not(windows))] if ui.get_connection_status().as_str()!="Windows monitoring only" {ui.set_connection_status("Windows monitoring only".into());}
  }
 });
 ui.show()?;
 #[cfg(windows)] if recovered_name.is_some(){
  let mut s=state.borrow_mut();
  if let Err(e)=tray_recovery::remove(&s.directory){s.set_notice(e.clone(),false);ui.set_notice(e.into());}
 }
 #[cfg(windows)] if let Some(p)=restore_placement.get(){if background::apply_placement(p){restore_placement.set(None);}}
 redraw_surface(&ui);
 restart_animation();
 slint::run_event_loop_until_quit()?;drop(timer);drop(light_timer);Ok(())
}
