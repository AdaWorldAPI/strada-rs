//! What is lost when only the rows are kept: the same passage, with the same seeds,
//! played from the line and from the rows. `memory in.wav second length`
use strada::lift::Track;
use strada::passage::Passage;
use strada::recall::{Feeling, recall};

fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let raw = std::fs::read(&a[0])?;
    let data = raw.windows(4).position(|w| w == b"data").map_or(44, |p| p + 8);
    let side = |b: &[u8; 4], i: usize| f32::from(i16::from_le_bytes([b[i], b[i + 1]])) / 65536.0;
    let n = |i: usize| a[i].parse::<usize>().unwrap() * 100;
    let pcm: Vec<f32> = raw[data..].as_chunks::<4>().0.iter().map(|b| side(b, 0) + side(b, 2)).collect();
    let passage = Passage::cut(&Track::of(&pcm), n(1), n(1) + n(2));
    let rows = strada::graph::rows(&passage);
    let (line, _) = recall(&rows, &Feeling::default()).unwrap();
    let pairs = || passage.track.sung.iter().zip(&line.sung).filter(|(x, y)| x.hz > 0.0 && y.hz > 0.0);
    let rms = |f: &dyn Fn(f32, f32, f32, f32) -> f32| {
        (pairs().map(|(x, y)| f(x.hz, y.hz, x.level, y.level).powi(2)).sum::<f32>() / pairs().count() as f32).sqrt()
    };
    println!(
        "{} notes, {} bytes; line {:.1} cents and {:.1} dB rms off, {} of {} looks covered",
        rows.len() - 1,
        512 * rows.len(),
        rms(&|x, y, _, _| 1200.0 * (x / y).log2()),
        rms(&|_, _, x, y| x - y),
        pairs().count(),
        passage.track.sung.iter().filter(|s| s.hz > 0.0).count()
    );
    let kept = Passage::new(line);
    let mean = |p: &Passage| (900..904).map(|s| passage.against(&p.play(s))).sum::<f32>() / 4.0;
    println!("distance from the recording: from the line {:.3}, from the rows {:.3}", mean(&passage), mean(&kept));
    Ok(())
}
