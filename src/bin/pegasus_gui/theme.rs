//! Presentation-only native dark theme. The original Win32 controls retain
//! keyboard, accessibility, selection, validation and command semantics.
use std::{cell::Cell,ffi::c_void,ptr::null_mut};
type H=*mut c_void;
#[repr(C)] #[derive(Clone,Copy)] struct Rect { left:i32,top:i32,right:i32,bottom:i32 }
#[repr(C)] struct Point { x:i32,y:i32 }
#[repr(C)] struct DrawItem { kind:u32,id:u32,item:u32,action:u32,state:u32,hwnd:H,dc:H,rect:Rect,data:usize }
#[repr(C)] struct HighContrast { size:u32,flags:u32,scheme:*mut u16 }
#[repr(C)] struct Paint { dc:H,erase:i32,rect:Rect,restore:i32,update:i32,reserved:[u8;32] }
#[link(name="user32")] extern "system" {
 fn GetClientRect(h:H,r:*mut Rect)->i32;
 fn GetWindowRect(h:H,r:*mut Rect)->i32;
 fn ScreenToClient(h:H,p:*mut Point)->i32;
 fn GetParent(h:H)->H;
 fn GetFocus()->H;
 fn IsWindowEnabled(h:H)->i32;
 fn GetClassNameW(h:H,b:*mut u16,n:i32)->i32;
 fn FillRect(dc:H,r:*const Rect,b:H)->i32;
 fn DrawTextW(dc:H,text:*const u16,count:i32,r:*mut Rect,flags:u32)->i32;
 fn GetWindowTextW(h:H,b:*mut u16,n:i32)->i32;
 fn SendMessageW(h:H,msg:u32,w:usize,l:isize)->isize;
 fn InvalidateRect(h:H,r:*const Rect,erase:i32)->i32;
 fn GetSysColor(index:i32)->u32;
 fn SystemParametersInfoW(action:u32,param:u32,data:*mut c_void,flags:u32)->i32;
 fn BeginPaint(h:H,p:*mut Paint)->H;
 fn EndPaint(h:H,p:*const Paint)->i32;
}
#[link(name="gdi32")] extern "system" {
 fn CreateSolidBrush(colour:u32)->H;
 fn CreatePen(style:i32,width:i32,colour:u32)->H;
 fn DeleteObject(h:H)->i32;
 fn SetBkColor(dc:H,col:u32)->u32;
 fn SetTextColor(dc:H,col:u32)->u32;
 fn SetBkMode(dc:H,mode:i32)->i32;
 fn SelectObject(dc:H,h:H)->H;
 fn RoundRect(dc:H,l:i32,t:i32,r:i32,b:i32,w:i32,h:i32)->i32;
 fn MoveToEx(dc:H,x:i32,y:i32,p:*mut Point)->i32;
 fn LineTo(dc:H,x:i32,y:i32)->i32;
}
#[link(name="comctl32")] extern "system" {
 fn SetWindowSubclass(h:H,cb:unsafe extern "system" fn(H,u32,usize,isize,usize,usize)->isize,id:usize,reference:usize)->i32;
 fn DefSubclassProc(h:H,m:u32,a:usize,b:isize)->isize;
 fn RemoveWindowSubclass(h:H,cb:unsafe extern "system" fn(H,u32,usize,isize,usize,usize)->isize,id:usize)->i32;
}
#[link(name="uxtheme")] extern "system" { fn SetWindowTheme(h:H,sub_app:*const u16,sub_id:*const u16)->i32; }
#[link(name="dwmapi")] extern "system" {
 fn DwmSetWindowAttribute(h:H,attribute:u32,data:*const c_void,size:u32)->i32;
}
const fn rgb(r:u32,g:u32,b:u32)->u32{r|(g<<8)|(b<<16)}
const BASE:u32=rgb(22,23,25);
const PANEL:u32=rgb(32,34,38);
const FIELD:u32=rgb(43,46,51);
const INK:u32=rgb(237,239,242);
const MUTED:u32=rgb(172,179,190);
const BORDER:u32=rgb(59,64,71);
const ACCENT:u32=rgb(170,191,238);
const ACCENT_INK:u32=rgb(23,32,45);
const SELECT:u32=rgb(45,52,65);
const PRESS:u32=rgb(65,76,94);
const DISABLED:u32=rgb(39,42,47);
const DISABLED_TEXT:u32=rgb(125,132,144);
const GAUGE_ID:u32=290;
thread_local! {
 static SCALE:Cell<i32>=const{Cell::new(96)};
 static SELECTED:Cell<u32>=const{Cell::new(200)};
 static RATE:Cell<u32>=const{Cell::new(313)};
 static PERCENT:Cell<Option<u8>>=const{Cell::new(None)};
 static HIGH:Cell<bool>=const{Cell::new(false)};
 static BRUSHES:Cell<[usize;3]>=const{Cell::new([0;3])};
}
fn px(n:i32)->i32{SCALE.with(|s|n*s.get()/96)}
fn high()->bool{HIGH.with(|h|h.get())}
unsafe fn color(c:u32,system:i32)->u32{if high(){GetSysColor(system)}else{c}}
unsafe fn backgrounds()->[u32;3]{[color(BASE,15),color(PANEL,15),color(FIELD,5)]}
pub unsafe fn init(scale:i32){
 SCALE.with(|s|s.set(scale));
 let mut hc=HighContrast{size:std::mem::size_of::<HighContrast>() as u32,flags:0,scheme:null_mut()};
 HIGH.with(|h|h.set(SystemParametersInfoW(0x42,hc.size,(&mut hc as *mut HighContrast).cast(),0)!=0&&hc.flags&1!=0));
 BRUSHES.with(|b|b.set(backgrounds().map(|c|CreateSolidBrush(c) as usize)));
}
pub unsafe fn title_bar(h:H){if !high(){let enabled:i32=1;let _=DwmSetWindowAttribute(h,20,(&enabled as *const i32).cast(),4);}}
pub unsafe fn cleanup(){BRUSHES.with(|b|for h in b.replace([0;3]){if h!=0{DeleteObject(h as H);}});}
fn brush(i:usize)->H{BRUSHES.with(|b|b.get()[i] as H)}
pub unsafe fn redraw(h:H){if !h.is_null(){InvalidateRect(h,std::ptr::null(),1);}}
pub unsafe fn select_page(page:usize){SELECTED.with(|s|s.set(200+page as u32));}
pub unsafe fn select_rate(i:usize){RATE.with(|s|s.set(310+i as u32));}
pub unsafe fn battery(gauge:H,value:Option<u8>){PERCENT.with(|p|p.set(value.filter(|n|*n<=100)));redraw(gauge);}
fn bounds(l:i32,t:i32,r:i32,b:i32)->Rect{Rect{left:px(l),top:px(t),right:px(r),bottom:px(b)}}
unsafe fn client(h:H)->Rect{let mut r=Rect{left:0,top:0,right:0,bottom:0};GetClientRect(h,&mut r);r}
unsafe fn solid(dc:H,r:Rect,c:u32){if r.right<=r.left||r.bottom<=r.top{return;}let b=CreateSolidBrush(c);if !b.is_null(){FillRect(dc,&r,b);DeleteObject(b);}}
unsafe fn round(dc:H,r:Rect,c:u32,edge:u32,radius:i32){
 if r.right<=r.left||r.bottom<=r.top{return;}
 let b=CreateSolidBrush(c);let p=CreatePen(0,1,edge);
 if b.is_null()||p.is_null(){if !b.is_null(){DeleteObject(b);}if !p.is_null(){DeleteObject(p);}return;}
 let ob=SelectObject(dc,b);let op=SelectObject(dc,p);
 RoundRect(dc,r.left,r.top,r.right,r.bottom,px(radius),px(radius));
 SelectObject(dc,op);SelectObject(dc,ob);DeleteObject(p);DeleteObject(b);
}
fn region(x:i32,y:i32)->usize{
 let page=SELECTED.with(|s|s.get());
 if (x>=px(562)&&y<px(76))||(y>=px(524)&&x>=px(16)){return 1;}
 if y>=px(118)&&y<px(match page{200=>434,201=>472,202=>359,_=>522}){
   if page==200&&y>=px(338)&&y<px(344){0}else{1}
 }else{0}
}
unsafe fn parent_bg(h:H)->u32{
 let mut r=client(h);if GetWindowRect(h,&mut r)==0{return backgrounds()[1];}
 let mut p=Point{x:r.left,y:r.top};ScreenToClient(GetParent(h),&mut p);backgrounds()[region(p.x,p.y)]
}
pub unsafe fn erase(hwnd:H,dc:H)->bool{
 if brush(0).is_null(){return false;}
 FillRect(dc,&client(hwnd),brush(0));
 let panel=color(PANEL,15);
 round(dc,bounds(562,4,712,76),panel,panel,14);
 let page=SELECTED.with(|s|s.get());
 if page==200{
   round(dc,bounds(16,118,712,338),panel,panel,14);
   round(dc,bounds(16,344,712,434),panel,panel,14);
   if !high(){solid(dc,bounds(32,392,696,393),BORDER);}
 }else{
   round(dc,bounds(16,118,712,match page{201=>472,202=>359,_=>522}),panel,panel,14);
 }
 round(dc,bounds(16,524,712,608),panel,panel,14);
 true
}
pub unsafe fn control_color(parent:H,dc:H,child:H,msg:u32)->Option<isize>{
 let mut r=client(child);if GetWindowRect(child,&mut r)==0{return None;}
 let mut p=Point{x:r.left,y:r.top};ScreenToClient(parent,&mut p);
 let mut name=[0u16;20];let n=GetClassNameW(child,name.as_mut_ptr(),20);
 let edit=n==4&&String::from_utf16_lossy(&name[..4]).eq_ignore_ascii_case("EDIT");
 let i=if edit||matches!(msg,0x133|0x134){2}else{region(p.x,p.y)};
 let b=brush(i);if b.is_null(){return None;}
 SetBkColor(dc,backgrounds()[i]);SetTextColor(dc,if IsWindowEnabled(child)==0{color(DISABLED_TEXT,17)}else{color(INK,8)});SetBkMode(dc,2);
 Some(b as isize)
}
unsafe fn text(dc:H,h:H,buf:&[u16],mut r:Rect,ink:u32,flags:u32){
 let font=SendMessageW(h,0x31,0,0) as H;
 let old=if font.is_null(){null_mut()}else{SelectObject(dc,font)};
 SetBkMode(dc,1);SetTextColor(dc,ink);
 DrawTextW(dc,buf.as_ptr(),buf.len() as i32,&mut r,flags|0x800|0x8000);
 if !old.is_null(){SelectObject(dc,old);}
}
unsafe fn window_text(h:H)->Vec<u16>{let mut b=[0u16;256];let n=GetWindowTextW(h,b.as_mut_ptr(),256).clamp(0,255) as usize;b[..n].to_vec()}

fn inset(r:Rect,n:i32)->Rect{Rect{left:r.left+px(n),top:r.top+px(n),right:r.right-px(n),bottom:r.bottom-px(n)}}
// Tiny line glyphs (drawn at the UI scale, independent of icon fonts).
unsafe fn nav_icon(dc:H,id:u32,x:i32,y:i32,ink:u32){
 let pen=CreatePen(0,px(2).max(1),ink);if pen.is_null(){return;}
 let old=SelectObject(dc,pen);
 let path=|points:&[(i32,i32)]|{
  if let Some(&(a,b))=points.first(){MoveToEx(dc,x+px(a),y+px(b),null_mut());
  for &(a,b) in &points[1..]{LineTo(dc,x+px(a),y+px(b));}}
 };
 match id{
  200=>{path(&[(1,13),(1,8),(4,4),(8,2),(12,4),(15,8),(15,13)]);path(&[(8,11),(11,6)]);},
  201=>{path(&[(5,2),(2,2),(2,5)]);path(&[(11,2),(14,2),(14,5)]);path(&[(2,11),(2,14),(5,14)]);path(&[(14,11),(14,14),(11,14)]);path(&[(8,5),(8,11)]);path(&[(5,8),(11,8)]);},
  202=>{path(&[(8,1),(12,6),(13,10),(11,14),(5,14),(3,10),(4,6),(8,1)]);path(&[(6,10),(7,12),(10,12)]);},
  203=>{path(&[(5,1),(11,1),(14,4),(14,12),(11,15),(5,15),(2,12),(2,4),(5,1)]);path(&[(2,7),(14,7)]);path(&[(8,1),(8,7)]);},
  204=>{path(&[(1,3),(15,3),(15,13),(1,13),(1,3)]);path(&[(4,6),(5,6)]);path(&[(8,6),(9,6)]);path(&[(12,6),(13,6)]);path(&[(4,10),(12,10)]);},
  205=>{path(&[(1,5),(8,1),(15,5),(8,9),(1,5)]);path(&[(1,9),(8,13),(15,9)]);path(&[(1,12),(8,16),(15,12)]);},
  _=>{}
 }
 SelectObject(dc,old);DeleteObject(pen);
}

pub unsafe fn draw_item(data:isize)->bool{
 if data==0{return false;}let d=&*(data as *const DrawItem);
 if d.kind==5&&d.id==GAUGE_ID{
   solid(d.dc,d.rect,color(PANEL,15));round(d.dc,d.rect,color(FIELD,16),color(FIELD,16),8);
   if let Some(n)=PERCENT.with(|p|p.get()){
     let right=d.rect.left+(d.rect.right-d.rect.left)*i32::from(n)/100;
     round(d.dc,Rect{right,..d.rect},color(ACCENT,13),color(ACCENT,13),8);
   }return true;
 }
 if d.kind==5&&(300..306).contains(&d.id){
   let colors=[rgb(244,191,35),rgb(38,156,86),rgb(25,174,187),rgb(229,97,157),rgb(48,105,208),rgb(219,66,59)];
   round(d.dc,d.rect,colors[(d.id-300) as usize],color(BORDER,16),5);return true;
 }
 if d.kind!=4{return false;}
 let nav=(200..206).contains(&d.id);let rate=(310..314).contains(&d.id);
 let active=(nav&&SELECTED.with(|s|s.get())==d.id)||(rate&&RATE.with(|s|s.get())==d.id);
 let primary=matches!(d.id,102|105);let disabled=d.state&4!=0;let pressed=d.state&1!=0;
 let filled=(primary||(rate&&active))&&!disabled;
 let fill=if disabled{color(DISABLED,15)}else if filled{color(if pressed{rgb(144,168,220)}else{ACCENT},13)}else if active{color(SELECT,13)}else if pressed{color(PRESS,13)}else{color(FIELD,15)};
 let ink=if disabled{color(DISABLED_TEXT,17)}else if filled{color(ACCENT_INK,14)}else if active{color(ACCENT,14)}else{color(INK,18)};
 solid(d.dc,d.rect,parent_bg(d.hwnd));
 let keyboard=d.state&16!=0&&d.state&0x200==0;
 if nav{
    if active||pressed{round(d.dc,d.rect,fill,fill,10);}
    if active||keyboard{let y=d.rect.bottom-px(3);round(d.dc,Rect{left:d.rect.left+px(17),right:d.rect.right-px(17),top:y,bottom:y+px(2)},color(ACCENT,13),color(ACCENT,13),2);}
 }else{round(d.dc,d.rect,fill,if keyboard&&!filled{color(ACCENT,13)}else{fill},10);}
 if nav{
   nav_icon(d.dc,d.id,d.rect.left+px(7),(d.rect.top+d.rect.bottom-px(16))/2,ink);
   text(d.dc,d.hwnd,&window_text(d.hwnd),Rect{left:d.rect.left+px(29),right:d.rect.right-px(3),..d.rect},ink,0x20|4);
 }else{text(d.dc,d.hwnd,&window_text(d.hwnd),inset(d.rect,4),ink,0x20|4|1);}
 true
}
pub unsafe fn edit_frame(h:H){redraw(h);}
pub unsafe fn native_theme(h:H){
 // Optional appearance hint on modern Windows; unsupported theme names
 // fall back to the standard control. No undocumented message or custom
 // combo/list drawing is used. High contrast keeps the system theme.
 if !high(){
   let mut name=[0u16;20];let n=GetClassNameW(h,name.as_mut_ptr(),20).max(0) as usize;
   let class=String::from_utf16_lossy(&name[..n.min(20)]);
   let theme=if class.eq_ignore_ascii_case("COMBOBOX"){"DarkMode_CFD"}else{"DarkMode_Explorer"};
   let wide:Vec<u16>=theme.encode_utf16().chain(Some(0)).collect();
   let _=SetWindowTheme(h,wide.as_ptr(),std::ptr::null());
 }
}
pub unsafe fn install(h:H,kind:usize){if !high()&&kind==2{let _=SetWindowSubclass(h,subclass,kind,kind);}}
unsafe fn draw_native(h:H,dc:H){
 let r=client(h);solid(dc,r,parent_bg(h));
 let disabled=IsWindowEnabled(h)==0;
 let focus=GetFocus()==h&&SendMessageW(h,0x129,0,0)&1==0; // WM_QUERYUISTATE / UISF_HIDEFOCUS
 let ink=if disabled{DISABLED_TEXT}else{INK};
 let checked=SendMessageW(h,0xf0,0,0)==1;
 let pressed=SendMessageW(h,0xf2,0,0)&4!=0;
 let wide=r.right-r.left>=px(160);
 let width=px(if wide{34}else{17});let height=px(19);
 let y=(r.top+r.bottom-height)/2;
 let left=if wide{r.right-width-px(7)}else{r.left+px(1)};
 let track=Rect{left,right:left+width,top:y,bottom:y+height};
 round(dc,track,if disabled{DISABLED}else if checked{ACCENT}else if pressed{PRESS}else{FIELD},if focus{ACCENT}else if checked{ACCENT}else{BORDER},if wide{19}else{5});
 if wide{
   let knob=px(13);let left=if checked{track.right-knob-px(3)}else{track.left+px(3)};
   let c=if checked&&!disabled{ACCENT_INK}else{MUTED};
   round(dc,Rect{left,right:left+knob,top:y+px(3),bottom:y+px(3)+knob},c,c,13);
 }else if checked{
   let pen=CreatePen(0,px(2).max(1),ACCENT_INK);
   if !pen.is_null(){let old=SelectObject(dc,pen);MoveToEx(dc,track.left+px(4),y+px(9),null_mut());LineTo(dc,track.left+px(7),y+px(12));LineTo(dc,track.left+px(13),y+px(5));SelectObject(dc,old);DeleteObject(pen);}
 }
 // Keyboard focus is indicated on the small switch or checkbox itself,
 // never as a dotted rectangle around the entire control and label.
 let label=if wide{Rect{right:track.left-px(8),..r}}else{Rect{left:track.right+px(5),..r}};
 text(dc,h,&window_text(h),label,ink,0x20|4);
}
unsafe extern "system" fn subclass(h:H,m:u32,a:usize,b:isize,id:usize,_kind:usize)->isize{
 match m{
   0x0f=>{let mut p:Paint=std::mem::zeroed();let dc=BeginPaint(h,&mut p);if !dc.is_null(){draw_native(h,dc);}EndPaint(h,&p);return 0;},
   0x318=>{if a!=0{draw_native(h,a as H);}return 0;},
   0x14=>return 1,

   0x82=>{RemoveWindowSubclass(h,subclass,id);return DefSubclassProc(h,m,a,b);}
   _=>{}
 }
 let result=DefSubclassProc(h,m,a,b);
 // Invalidate on state changes, not on getters or periodic status polling.
 if matches!(m,0x07|0x08|0x0a|0x0c|0x30|0x100|0x101|0x104|0x105|0x201|0x202|0x203|0x215|0x128|0xf1|0xf3|0x20a){InvalidateRect(h,std::ptr::null(),0);}
 result
}
