//! Hear a 16-bit stereo 48 kHz WAV, lift its leading voice, play it with the bow.
//! `cargo run --release --example lift -- in.wav out.wav`
//! The result has the recording on the left and the bow on the right.
use ndarray::hpc::audio::bowed::transcribe;
use strada::{FRAME, lift::*, observe::cents, sid::Clock, stage::*};

fn compare(a: &Track, b: &dyn Fn(usize) -> f64) -> (f64, f64) {
    let (mut both, mut same, mut octave) = (0, 0, 0);
    for (t, s) in a.sung.iter().enumerate() {
        let hz = b(t);
        if s.hz > 0.0 && hz > 0.0 {
            both += 1;
            let c = cents(f64::from(s.hz), hz);
            same += usize::from(c.abs() < 60.0);
            octave += usize::from((c.abs() - 1200.0).abs() < 60.0);
        }
    }
    (same as f64 / both.max(1) as f64, octave as f64 / both.max(1) as f64)
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let raw = std::fs::read(&args[0])?;
    let data = raw.windows(4).position(|w| w == b"data").map_or(44, |p| p + 8);
    let pcm: Vec<[f32; 2]> = raw[data..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| [0, 2].map(|i| f32::from(i16::from_le_bytes([b[i], b[i + 1]])) / 32768.0))
        .collect();
    let mono: Vec<f32> = pcm.iter().map(|s| 0.5 * (s[0] + s[1])).collect();
    let clock = std::time::Instant::now();
    let track = Track::of(&mono);
    println!("{:.1} s heard in {:.2} s", track.seconds(), clock.elapsed().as_secs_f64());
    let led = track.sung.iter().filter(|s| s.hz > 0.0).count();
    println!(
        "a voice leads {:.0} % of the time, {} strokes",
        100.0 * led as f64 / track.sung.len() as f64,
        track.sung.iter().filter(|s| s.stroke).count()
    );
    let phrase = transcribe(&mono, 48_000);
    let (same, octave) = compare(&track, &|t| {
        let s = t as f32 * 0.01;
        phrase
            .notes
            .iter()
            .find(|n| s >= n.start + 0.03 && s < n.start + n.length - 0.03)
            .map_or(0.0, |n| f64::from(n.hz()))
    });
    println!(
        "ndarray's transcribe: {} notes, same pitch {:.0} %, an octave apart {:.0} %",
        phrase.notes.len(),
        100.0 * same,
        100.0 * octave
    );
    let mut s = Stage::new(Clock::Pal, 7);
    for w in track.tune(Clock::Pal, 0) {
        s.write(w);
    }
    s.target = Mix { chip: [0.0; 3], bow: [1.0, 0.0, 0.0], room: 0.5, ..Mix::CHIP };
    let mut out = [[0.0; 2]; FRAME];
    let mut bow = Vec::new();
    for _ in 0..LEAD as usize + mono.len() / FRAME {
        s.render(&mut out);
        bow.extend(out.iter().map(|s| 0.5 * (s[0] + s[1])));
    }
    bow.drain(..LEAD as usize * FRAME);
    let again = Track::of(&bow);
    let (same, octave) = compare(&track, &|t| again.sung.get(t).map_or(0.0, |s| f64::from(s.hz)));
    println!("the bow, heard again: same pitch {:.0} %, an octave apart {:.0} %", 100.0 * same, 100.0 * octave);
    let late = (-10..=20i64)
        .max_by(|&a, &b| {
            let fit = |l: i64| {
                compare(&track, &|t| {
                    usize::try_from(t as i64 + l).ok().and_then(|t| again.sung.get(t)).map_or(0.0, |s| f64::from(s.hz))
                })
                .0
            };
            fit(a).total_cmp(&fit(b))
        })
        .unwrap_or(0);
    for l in [-4i64, -2, 0, 2, 4, 6, 8] {
        let fit = compare(&track, &|t| {
            usize::try_from(t as i64 + l).ok().and_then(|t| again.sung.get(t)).map_or(0.0, |s| f64::from(s.hz))
        })
        .0;
        print!("{l}:{fit:.3} ");
    }
    println!();
    println!("the bow answers {} ms after the recording", 10 * late);
    if let Some(name) = args.get(1) {
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        let g = [0.12 / rms(&mono), 0.12 / rms(&bow)];
        let mut w = raw[..data].to_vec();
        for (a, b) in mono.iter().zip(&bow) {
            for v in [a * g[0], b * g[1]] {
                w.extend(((v * 32767.0).clamp(-32767.0, 32767.0) as i16).to_le_bytes());
            }
        }
        std::fs::write(name, w)?;
    }
    for t in (0..track.sung.len()).step_by(track.sung.len() / 24 + 1) {
        let s = track.sung[t];
        println!(
            "  {:5.2} s  {:7.1} Hz  {:6.1} dB  bright {:.2}  clear {:.2}",
            t as f64 * 0.01,
            s.hz,
            s.level,
            s.bright,
            s.clear
        );
    }
    Ok(())
}
