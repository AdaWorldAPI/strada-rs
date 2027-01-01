//! The voice she follows, taken out of a recording: `part in.f32 out-prefix`, 48 kHz mono.
//! Writes the recording without the voice, and the voice.
use strada::lift::{HOP, Lifter};
use strada::observe::{db, rms};
use strada::part::voice;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let x: Vec<f32> = std::fs::read(&a[0]).unwrap().as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
    let mut lifter = Lifter::new(&x);
    while lifter.done() < 1.0 {
        lifter.more();
    }
    let track = lifter.finish();
    let mut part = x.clone();
    voice(&mut part, &track.sung);
    let rest: Vec<f32> = x.iter().zip(&part).map(|(a, b)| a - b).collect();
    // levels where somebody was followed
    let on = |y: &[f32]| -> Vec<f64> {
        let sung = track.sung.iter().zip(y.chunks(HOP)).filter(|(s, _)| s.hz > 0.0);
        sung.flat_map(|(_, c)| c.iter().map(|v| f64::from(*v))).collect()
    };
    let whole = rms(&on(&x));
    let share = track.sung.iter().filter(|s| s.hz > 0.0).count() as f64 / track.sung.len() as f64;
    println!(
        "followed {:.0} %, voice {:.1} dB, rest {:.1} dB of the recording",
        100.0 * share,
        db(rms(&on(&part)) / whole),
        db(rms(&on(&rest)) / whole)
    );
    for (name, y) in [("rest", &rest), ("voice", &part)] {
        let bytes: Vec<u8> = y.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(format!("{}-{name}.f32", a[1]), bytes).unwrap();
    }
}
