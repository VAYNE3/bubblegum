// conf FA ENFA VAD LIST
use tinyasr::*;
fn main(){let a:Vec<String>=std::env::args().collect();let f=Models::load_file(&a[1],&a[3]).unwrap();let e=Models::load_file(&a[2],&a[3]).unwrap();
 for l in std::fs::read_to_string(&a[4]).unwrap().lines(){let (id,p)=l.split_once('\t').unwrap();let x:Vec<f32>=std::fs::read(p).unwrap().chunks_exact(4).map(|c|f32::from_le_bytes(c.try_into().unwrap())).collect();
  print!("{id}");for t in [1.2,2.0,3.2,5.0,10.]{let n=((t*16000.) as usize).min(x.len());let mut b=x[..n].to_vec();b.extend(std::iter::repeat(0.).take(4000));
   for r in [f.confidence(&b,"fa"),e.confidence(&b,"en"),e.confidence(&b,"fa")]{match r{Some((c,k))=>print!("\t{c:.3},{k}"),None=>print!("\t-9,0")}}}println!();}}
