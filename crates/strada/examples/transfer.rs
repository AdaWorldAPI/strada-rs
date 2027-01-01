//! Starwake's melody, plain and the way somebody in a recording plays.
//! `transfer in.wav out-prefix`; writes 48 kHz mono f32.
use strada::graph::rows;
use strada::lift::Track;
use strada::passage::Passage;
use strada::performer::{Performer, starwake};
use strada::recall::{Feeling, recall};

fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let raw = std::fs::read(&a[0])?;
    let data = raw.windows(4).position(|w| w == b"data").map_or(44, |p| p + 8);
    let side = |b: &[u8; 4], i: usize| f32::from(i16::from_le_bytes([b[i], b[i + 1]])) / 65536.0;
    let pcm: Vec<f32> = raw[data..].as_chunks::<4>().0.iter().map(|b| side(b, 0) + side(b, 2)).collect();
    let who = Performer::of(&rows(&Passage::new(Track::of(&pcm))));
    println!("{who:.1?}");
    let mut melody = starwake(32);
    melody.sung.truncate(32 * 32);
    let plain = rows(&Passage::new(melody));
    for (name, rows) in [("plain", plain.clone()), ("carried", who.play(&plain))] {
        let (line, _) = recall(&rows, &Feeling::default()).unwrap();
        let take = Passage::new(line).play(7);
        let pcm: Vec<u8> = take.sound.iter().flat_map(|s| s.to_le_bytes()).collect();
        std::fs::write(format!("{}-{name}.f32", a[1]), pcm)?;
    }
    Ok(())
}
