// pack MODEL VAD BEAM I16FILE TSV(id off n) THREADS -> id \t text (file mode, full context)
use std::{io::Write,os::unix::fs::FileExt,sync::{Mutex,atomic::{AtomicUsize,Ordering}}};
use tinyasr::*;
fn main(){let a:Vec<String>=std::env::args().collect();let m=Models::load_file(&a[1],&a[2]).unwrap();let beam:usize=a[3].parse().unwrap();
 let f=std::fs::File::open(&a[4]).unwrap();let l:Vec<(String,u64,usize)>=std::fs::read_to_string(&a[5]).unwrap().lines().map(|l|{let v:Vec<&str>=l.split('\t').collect();(v[0].into(),v[1].parse().unwrap(),v[2].parse().unwrap())}).collect();
 let n=AtomicUsize::new(0);let out=Mutex::new(std::io::BufWriter::new(std::io::stdout()));let t=std::time::Instant::now();
 std::thread::scope(|s|{for _ in 0..a[6].parse::<usize>().unwrap(){s.spawn(||loop{let i=n.fetch_add(1,Ordering::Relaxed);if i>=l.len(){break}
  let mut b=vec![0u8;l[i].2*2];f.read_exact_at(&mut b,l[i].1*2).unwrap();let pcm:Vec<f32>=b.chunks_exact(2).map(|c|i16::from_le_bytes([c[0],c[1]]) as f32/32768.).collect();
  let mut r=Transcription::new(&m,"fa",beam).unwrap();r.push(&pcm);r.finish();let mut o=String::new();
  while let Some(ws)=r.next(){for w in ws{if !o.is_empty()&&!w.join{o.push(' ')}o.push_str(&w.text)}}
  writeln!(out.lock().unwrap(),"{}\t{}",l[i].0,o.replace('\n'," ")).unwrap();});}});
 let s:usize=l.iter().map(|x|x.2).sum();eprintln!("{:.2} h in {:.0} s",s as f64/57.6e6,t.elapsed().as_secs_f64());}
