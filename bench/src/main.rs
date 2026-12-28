// bench MODEL VAD MODE(file|live) BEAM LIST(lines: id \t path.f32) [ctx] -> id \t text ; timing to stderr
use std::sync::{Arc,Mutex,atomic::{AtomicUsize,Ordering}};
use tinyasr::*;
fn join(ws:&[Word])->String{let mut s=String::new();for w in ws{if !s.is_empty()&&!w.join{s.push(' ')}s.push_str(&w.text)}s.replace('\n'," ")}
fn main(){
 let a:Vec<String>=std::env::args().collect();
 let m=Arc::new(Models::load_file(&a[1],&a[2]).unwrap());
 eprintln!("langs {:?} chunk {}",m.langs(),m.chunk_ms());
 let live=a[3]=="live"; let beam:usize=a[4].parse().unwrap();
 let list:Vec<(String,String)>=std::fs::read_to_string(&a[5]).unwrap().lines().map(|l|{let(x,y)=l.split_once('\t').unwrap();(x.into(),y.into())}).collect();
 let ctx=a.get(6).cloned();
 let n=AtomicUsize::new(0);let out=Mutex::new(vec![]);let tot=Mutex::new((0f64,0f64));
 std::thread::scope(|s|{for _ in 0..4{s.spawn(||loop{let i=n.fetch_add(1,Ordering::SeqCst);if i>=list.len(){break}
  let b=std::fs::read(&list[i].1).unwrap();let pcm:Vec<f32>=b.chunks_exact(4).map(|c|f32::from_le_bytes([c[0],c[1],c[2],c[3]])).collect();
  let t=std::time::Instant::now();
  let text=if live{let mut se=Session::new(&m,"fa",Options{beam,..Default::default()}).unwrap();let mut ws=vec![];
    let mut take=|e:Vec<Event>|for e in e{match e{Event::Commit(w)=>ws.extend(w),Event::Replace(w)=>ws=w,_=>{}}};
    for c in pcm.chunks(1600){let e=se.push(c);take(e)} let e=se.finish();take(e);join(&ws)}
  else{let mut f=Transcription::new(&m,"fa",beam).unwrap();if let Some(c)=&ctx{let p:Vec<&str>=c.split(",").collect();f.set_context_phrases(&p,0.0);}
    f.push(&pcm);f.finish();let mut ws=vec![];while let Some(w)=f.next(){ws.extend(w)}join(&ws)};
  let mut g=tot.lock().unwrap();g.0+=pcm.len() as f64/16000.;g.1+=t.elapsed().as_secs_f64();drop(g);
  out.lock().unwrap().push((i,text));});}});
 let mut o=out.into_inner().unwrap();o.sort();for(i,t)in o{println!("{}\t{}",list[i].0,t)}
 let g=tot.into_inner().unwrap();eprintln!("audio {:.0}s cpu {:.1}s = {:.0}x realtime/thread",g.0,g.1,g.0/g.1);
}
