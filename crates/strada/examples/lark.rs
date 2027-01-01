//! A lark over a held chord: fast pentatonic figures up to D7, played by our own bow
//! over soft strings. The truth is in the registers.
use strada::{FRAME, RATE, lift::Track, observe::cents, sid::Clock, stage::*, tune::*};

fn main() {
    let five = [1.0, 9.0 / 8.0, 4.0 / 3.0, 3.0 / 2.0, 16.0 / 9.0]; // D E G A C
    let hz = |i: i32| 293.66 * five[i.rem_euclid(5) as usize] * 2f64.powi(i.div_euclid(5));
    let mut notes: Vec<(f64, i32, u8)> = Vec::new();
    for (from, to, len) in [(0, 9, 9), (4, 12, 7), (7, 15, 6)] {
        notes.push((hz(from), 40, 7));
        // up in threes, always falling back a step
        let mut i = from;
        while i <= to {
            for k in [0, 1, 2] {
                notes.push((hz((i + k).min(15)), -len, 8));
            }
            i += 2;
        }
        notes.push((hz(to), -70, 9));
        notes.push((hz(to - 2), 60, 6));
    }
    let frames = 20 + notes.iter().map(|n| n.1.unsigned_abs()).sum::<u32>();
    let tune = Tune::compile(Clock::Pal, &[Line::new(0, SAW, 10, &notes)], &[(0, 14)], frames);
    for chord in [0.0f32, 0.35, 0.7, 1.4] {
        let mut s = Stage::with_tune(&tune, 5);
        s.target = Mix { chip: [0.0; 3], bow: [1.0, 0.0, 0.0], room: 0.6, ..Mix::CHIP };
        let mut out = [[0.0; 2]; FRAME];
        let (mut pcm, mut told) = (vec![], vec![]);
        for ms in 0..(tune.seconds() * 1000.0) as usize {
            s.render(&mut out);
            pcm.extend(out.iter().map(|s| 0.5 * (s[0] + s[1])));
            if ms % 10 == 0 {
                let r = s.registers();
                told.push(if r.gate(0) { Clock::Pal.pitch(r.word(0)) } else { 0.0 });
            }
        }
        let loud = (pcm.iter().map(|v| v * v).sum::<f32>() / pcm.len() as f32).sqrt();
        for (i, v) in pcm.iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            for (k, f) in [82.4f32, 123.5, 185.0, 220.0, 293.7].iter().enumerate() {
                let sway = 1.0 + 0.002 * (t * (4.1 + k as f32 * 0.37)).sin();
                for h in 1..6 {
                    *v += chord * loud * 0.35 / h as f32
                        * (core::f32::consts::TAU * f * sway * t * h as f32 + k as f32).sin();
                }
            }
        }
        let track = Track::of(&pcm);
        let score = |lo: f64, hi: f64| {
            let (mut n, mut ok, mut oct) = (0, 0, 0);
            for (s, t) in track.sung.iter().zip(&told).filter(|(_, t)| **t > lo && **t <= hi) {
                n += 1;
                let c = if s.hz > 0.0 { cents(f64::from(s.hz), *t).abs() } else { 9e9 };
                ok += usize::from(c < 50.0);
                oct += usize::from((c - 1200.0).abs() < 50.0);
            }
            format!("{:3.0} % (octave {:2.0} %)", 100.0 * ok as f64 / n as f64, 100.0 * oct as f64 / n as f64)
        };
        println!(
            "chord {chord:4.2}: all {}  to 800 Hz {}  to 1600 {}  above {}",
            score(0.0, 9e9),
            score(0.0, 800.0),
            score(800.0, 1600.0),
            score(1600.0, 9e9)
        );
    }
}
