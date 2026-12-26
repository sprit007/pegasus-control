//! One bounded RGBA preview surface. Rounded edges and interpolation are
//! renderer-independent. No palette or hardware setting changes.
pub fn dimensions(logical_width:f32,scale:f32)->(u32,u32){
 let scale=scale.clamp(0.5,4.0);
 ((logical_width*scale).round().clamp(1.0,2048.0) as u32,(35.0*scale).round().clamp(1.0,140.0) as u32)
}
pub fn rgba(colours:[[u8;3];12],width:u32,height:u32)->Vec<u8>{
 assert!((1..=2048).contains(&width) && (1..=140).contains(&height));
 let (w,h)=(width as usize,height as usize);
 // Calculate the colour once per column (existing 12 LED sample centres).
 let mut row=Vec::with_capacity(w*4);
 for x in 0..w{
  let t=((x as f32+0.5)*12.0/w as f32-0.5).clamp(0.0,11.0);
  let i=t.floor()as usize;let j=(i+1).min(11);let f=t-i as f32;
  for c in 0..3{row.push((colours[i][c] as f32*(1.0-f)+colours[j][c] as f32*f).round()as u8);}
  row.push(255);
 }
 let mut pixels=Vec::with_capacity(w*h*4);
 for _ in 0..h{pixels.extend_from_slice(&row);}
 // Only the four small corner regions need alpha calculations. The 8px
 // logical radius matches the previous GPU strip. Coverage is antialiased.
 let r=(height as f32*8.0/35.0).min(width as f32/2.0).min(height as f32/2.0);
 let n=(r.ceil()as usize).min(w/2).min(h/2);
 for y in 0..n{for x in 0..n{
  let dx=r-(x as f32+0.5);let dy=r-(y as f32+0.5);
  let a=((r+0.5-(dx*dx+dy*dy).sqrt()).clamp(0.0,1.0)*255.0).round()as u8;
  for (xx,yy) in [(x,y),(w-1-x,y),(x,h-1-y),(w-1-x,h-1-y)]{pixels[(yy*w+xx)*4+3]=a;}
 }}
 pixels
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn rounded_solid_and_symmetrical(){
  let (w,h)=(400,52);let p=rgba([[70,120,220];12],w,h);
  let at=|x:u32,y:u32|&p[((y*w+x)*4)as usize..((y*w+x)*4+4)as usize];
  assert_eq!(at(0,0),&[70,120,220,0]);assert_eq!(at(w-1,h-1),at(0,0));
  assert_eq!(at(w/2,0),&[70,120,220,255]);assert_eq!(at(100,20),&[70,120,220,255]);
  assert!(p.chunks_exact(4).any(|q|(1..255).contains(&q[3])));
 }
 #[test]fn gradual_colours_and_no_gaps(){
  let mut c=[[0;3];12];for (i,v) in c.iter_mut().enumerate(){*v=[i as u8*20,0,0];}
  let p=rgba(c,600,35);let row=&p[17*600*4..18*600*4];
  assert!(row.chunks_exact(4).all(|q|q[3]==255));assert!(row.chunks_exact(4).any(|q|q[0]>0&&q[0]<20));
  assert!(row.chunks_exact(4).map(|q|q[0]).collect::<Vec<_>>().windows(2).all(|q|q[0]<=q[1]));
 }
 #[test]fn bounds(){assert_eq!(dimensions(400.0,1.5),(600,53));assert_eq!(dimensions(100000.0,4.0),(2048,140));assert_eq!(rgba([[0;3];12],1,1).len(),4);}
}
