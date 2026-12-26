//! Render only the device name and battery value using the Windows font
//! rasterizer, avoiding the GPU text path which failed for these two fields.
//! No font files, GPU allocations or machine settings are modified.
use std::{ffi::c_void,ptr::null_mut};
type H=*mut c_void;
#[repr(C)] struct BitmapHeader{size:u32,width:i32,height:i32,planes:u16,bit_count:u16,compression:u32,size_image:u32,x_pels:i32,y_pels:i32,clr_used:u32,clr_important:u32}
#[repr(C)] struct BitmapInfo{header:BitmapHeader,colors:[u32;1]}
#[repr(C)] struct Rect{left:i32,top:i32,right:i32,bottom:i32}
#[link(name="gdi32")] extern "system" {
    fn CreateCompatibleDC(dc:H)->H;
    fn DeleteDC(dc:H)->i32;
    fn CreateDIBSection(dc:H,info:*const BitmapInfo,usage:u32,bits:*mut *mut c_void,section:H,offset:u32)->H;
    fn CreateFontW(height:i32,width:i32,escapement:i32,orientation:i32,weight:i32,italic:u32,underline:u32,strike:u32,charset:u32,out_precision:u32,clip_precision:u32,quality:u32,pitch:u32,face:*const u16)->H;
    fn SelectObject(dc:H,obj:H)->H;
    fn DeleteObject(obj:H)->i32;
    fn SetBkMode(dc:H,mode:i32)->i32;
    fn SetTextColor(dc:H,color:u32)->u32;
    fn GdiFlush()->i32;
}
#[link(name="user32")] extern "system" {
    fn DrawTextW(dc:H,text:*const u16,count:i32,rect:*mut Rect,format:u32)->i32;
}
fn selected(h:H)->bool{!h.is_null() && h as isize != -1}
/// A bounded top-down RGBA image at twice the logical pixel size.
pub fn raster(text:&str,width:u32,height:u32,font_px:u32)->Option<(u32,u32,Vec<u8>)>{
    if width==0 || height==0 || width>400 || height>80 || font_px==0 || font_px>40 || text.len()>64{return None;}
    let width=width*2;let height=height*2;
    let n=(width*height*4) as usize;
    let utf16:Vec<u16>=text.encode_utf16().collect();
    let face:Vec<u16>="Segoe UI\0".encode_utf16().collect();
    let info=BitmapInfo{header:BitmapHeader{size:40,width:width as i32,height:-(height as i32),planes:1,bit_count:32,compression:0,size_image:0,x_pels:0,y_pels:0,clr_used:0,clr_important:0},colors:[0]};
    unsafe{
        let dc=CreateCompatibleDC(null_mut());
        if dc.is_null(){return None;}
        let mut bits=null_mut();
        let bmp=CreateDIBSection(dc,&info,0,&mut bits,null_mut(),0);
        let font=CreateFontW(-((font_px*2) as i32),0,0,0,700,0,0,0,1,0,0,4,0,face.as_ptr());
        let mut old_bmp=null_mut();let mut old_font=null_mut();
        let mut out=None;
        if !bmp.is_null() && !bits.is_null() && !font.is_null(){
            old_bmp=SelectObject(dc,bmp);
            old_font=SelectObject(dc,font);
            if selected(old_bmp) && selected(old_font){
                std::ptr::write_bytes(bits.cast::<u8>(),0,n);
                SetBkMode(dc,1);SetTextColor(dc,0x00ff_ffff);
                let mut rect=Rect{left:0,top:0,right:width as i32,bottom:height as i32};
                // DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX.
                let drawn=DrawTextW(dc,utf16.as_ptr(),utf16.len() as i32,&mut rect,0x824);
                GdiFlush();
                if drawn>0{
                    let source=std::slice::from_raw_parts(bits.cast::<u8>(),n);
                    let mut rgba=Vec::with_capacity(n);let mut visible=false;
                    for bgra in source.chunks_exact(4){
                        let a=bgra[0].max(bgra[1]).max(bgra[2]);
                        visible|=a>0;
                        rgba.extend_from_slice(&[240,241,244,a]);
                    }
                    if visible{out=Some((width,height,rgba));}
                }
            }
        }
        if selected(old_font){SelectObject(dc,old_font);}
        if selected(old_bmp){SelectObject(dc,old_bmp);}
        DeleteDC(dc);
        if !font.is_null(){DeleteObject(font);}
        if !bmp.is_null(){DeleteObject(bmp);}
        out
    }
}
