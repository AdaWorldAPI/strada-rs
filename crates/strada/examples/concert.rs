//! The concerts as files: `concert out-prefix [number [seconds]]`. With `PLAIN` set they are played as
//! they are written.
use strada::band::Band;
use strada::score::CONCERTS;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let only = a.get(1).and_then(|n| n.parse::<usize>().ok());
    let seconds = a.get(2).and_then(|n| n.parse().ok()).unwrap_or(40);
    for (n, c) in CONCERTS.iter().enumerate().filter(|c| only.is_none_or(|o| o == c.0)) {
        let mut b = Band::new(7);
        b.concert(n);
        b.understand(std::env::var("PLAIN").is_err());
        let mut out = [[0.0f32; 2]; 48];
        let begun = std::time::Instant::now();
        let mut pcm = Vec::with_capacity(seconds * 96_000);
        for _ in 0..1000 * seconds {
            b.render(&mut out);
            pcm.extend_from_slice(out.as_flattened());
        }
        let speed = seconds as f64 / begun.elapsed().as_secs_f64();
        let rms = (pcm.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / pcm.len() as f64).sqrt();
        let high = pcm.iter().filter(|x| x.abs() > 0.7).count() as f64 / pcm.len() as f64;
        println!(
            "{}: {:.1} dB, {:.2} % against the ceiling, {speed:.1} times real time",
            c.name,
            20.0 * rms.log10(),
            100.0 * high
        );
        std::fs::write(format!("{}{n}.f32", a[0]), pcm.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>())
            .unwrap();
    }
}
