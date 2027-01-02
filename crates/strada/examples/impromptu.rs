//! Pieces for the choir that nobody wrote: `impromptu out-prefix seed [glad [awake]]`. Writes the sound
//! (i16, one channel) and the lips of the first singer, four numbers a line.
use strada::impromptu::{Mood, sing};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize, d: f64| a.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let begun = std::time::Instant::now();
    let s = sing(n(1, 7.0) as u64, Mood { glad: n(2, 0.8), awake: n(3, 0.5) });
    let long = s.sound.len() as f64 / f64::from(s.rate);
    println!(
        "{long:.1} s at {} Hz, {} places of the lips, {:.1} times real time",
        s.rate,
        s.lips.len(),
        long / begun.elapsed().as_secs_f64()
    );
    std::fs::write(format!("{}.i16", a[0]), s.sound.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    let lips: String = s.lips.iter().map(|[ms, j, p, w]| format!("{ms}\t{j}\t{p}\t{w}\n")).collect();
    std::fs::write(format!("{}.lips", a[0]), lips).unwrap();
}
