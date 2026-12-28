// lidcal LID VAD LIST : p(en) among fa,en at 1.2 2.0 3.2 5.0 s and full
use tinyasr::lid::Model;
fn main(){let a:Vec<String>=std::env::args().collect();let mut m=Model::from_bytes(&std::fs::read(&a[1]).unwrap()).unwrap();m.set_vad(&std::fs::read(&a[2]).unwrap()).unwrap();
 for l in std::fs::read_to_string(&a[3]).unwrap().lines(){let (id,p)=l.split_once('\t').unwrap();let x:Vec<f32>=std::fs::read(p).unwrap().chunks_exact(4).map(|c|f32::from_le_bytes(c.try_into().unwrap())).collect();
  print!("{id}");for t in [1.2,2.0,3.2,5.0,1e3]{let n=((t*16000.) as usize).min(x.len());match m.detect(&x[..n],&["fa","en"]){Some((c,p))=>print!("\t{}{:.2}",c,p),None=>print!("\t-")}}println!();}}
