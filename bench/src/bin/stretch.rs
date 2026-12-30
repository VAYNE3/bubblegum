// stretch MODEL VAD LIST : how much surer the small model is of each stretch of speech as English than as Persian
// (id, start s, length s, lead, pieces). Cuts like the app's engine (duo.rs, `stretch_end`).
use tinyasr::*;
const RATE: usize = 16_000;
fn power(x: &[f32]) -> f32 { x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32 }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let m = Models::load_file(&a[1], &a[2]).unwrap();
    let list = std::fs::read_to_string(&a[3]).unwrap();
    let rows: Vec<&str> = list.lines().collect();
    std::thread::scope(|s| for k in 0..4 { let (rows, m) = (&rows, &m); s.spawn(move || for l in rows.iter().skip(k).step_by(4) {
        let (id, f) = l.split_once('\t').unwrap();
        let pcm: Vec<f32> = std::fs::read(f).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let (mut from, mut at) = (0, 0); let mut out = String::new();
        while at < pcm.len() { at = (at + 1920).min(pcm.len()); let n = at - from; let x = &pcm[from..at];
            let end = n >= 6 * RATE || (n >= 3 * RATE && power(&x[n - RATE / 5..]) < 0.05 * power(x));
            if !end { continue }
            let mut p = x.to_vec(); p.resize(n + RATE / 4, 0.0);
            let r = |g: &str| m.confidence(&p, g).unwrap_or((-9.0, 0)); let (e, f) = (r("en"), r("fa"));
            out += &format!("{id}\t{:.1}\t{:.1}\t{:.2}\t{}\t{:.2}\t{:.2}\n", from as f32 / 16e3, n as f32 / 16e3, e.0 - f.0, e.1.max(f.1), e.0, f.0); from = at; }
        print!("{out}"); }); });
}
