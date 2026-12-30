// live MODEL VAD LIST THREADS CLOCK RTF : live text plus the CPU it cost, as a share of one core over the audio.
// SLOW=8 makes the engine believe the computer is 8 times slower
use tinyasr::*;
extern "C"{fn getrusage(w:i32,r:*mut [i64;18])->i32;}
fn cpu()->f64{let mut r=[0i64;18];unsafe{getrusage(0,&mut r)};(r[0]+r[2]) as f64+((r[1] as i32 as i64)+(r[3] as i32 as i64)) as f64*1e-6}
fn main(){
 let a:Vec<String>=std::env::args().collect(); let n:usize=a[4].parse().unwrap(); let clock=a[5]=="1"; let rtf:f32=a[6].parse().unwrap();
 let mut m=Models::load_file(&a[1],&a[2]).unwrap(); m.set_threads(n);
 let (mut c,mut d,mut worst,mut fin)=(0f64,0f64,0f64,0f64); let mut k=0;
 for l in std::fs::read_to_string(&a[3]).unwrap().lines(){let(id,f)=l.split_once('\t').unwrap();
  let b=std::fs::read(f).unwrap();let pcm:Vec<f32>=b.chunks_exact(4).map(|c|f32::from_le_bytes([c[0],c[1],c[2],c[3]])).collect();
  let c0=cpu();let mut o=Options{low_cpu:std::env::var("FULL").is_err(),decode_rtf:rtf,..Default::default()};
  if clock{let t=std::time::Instant::now();let slow:f64=std::env::var("SLOW").map_or(1.0,|v|v.parse().unwrap());o.clock=Some(Box::new(move||slow*t.elapsed().as_secs_f64()));}
  let mut s=Session::new(&m,"fa",o).unwrap();let mut ws:Vec<Word>=vec![];
  for x in pcm.chunks(1920){let t=std::time::Instant::now();for e in s.push(x){match e{Event::Commit(w)=>ws.extend(w),Event::Replace(w)=>ws=w,_=>{}}};worst=worst.max(t.elapsed().as_secs_f64())}
  let t=std::time::Instant::now();for e in s.finish(){match e{Event::Commit(w)=>ws.extend(w),Event::Replace(w)=>ws=w,_=>{}}}fin+=t.elapsed().as_secs_f64();k+=1;
  c+=cpu()-c0;d+=pcm.len() as f64/16000.;
  let mut t=String::new();for w in &ws{if !t.is_empty()&&!w.join{t.push(' ')}t.push_str(&w.text)}println!("{id}\t{}",t.replace('\n'," "));}
 eprintln!("threads {n} clock {clock} rtf {rtf}: CPU {:.0}% of a core, slowest push {:.0} ms, mean finish {:.0} ms",100.*c/d,worst*1e3,fin/k as f64*1e3);
}
