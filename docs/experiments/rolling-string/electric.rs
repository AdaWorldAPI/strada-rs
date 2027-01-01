use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};
use strada::bow::{Size, flowing_force};
#[derive(Clone, Copy, Debug, PartialEq)]
enum Stroke {
    Spring,
    Accent,
    Pluck,
    Held,
}
fn electric(roll: [f64; 2]) -> ViolinPreset {
    let mut p = ViolinPreset { roll, room: 0.0, f_holes: 0.0, open_strings: 0.0, ..ViolinPreset::golden_earth() };
    // solid wood hardly gives way at the bridge
    for m in &mut p.modes {
        m[2] *= 0.15;
    }
    p.with_rosin(1.1)
}
fn frame(st: Stroke, hz: f64, ms: u32, len: u32, dir: f64, pull: f64) -> BowFrame {
    let z = Size::Violin.string(hz);
    let t = f64::from(ms);
    let (speed, push, beta) = match st {
        // the bow drops, draws and is gone again
        Stroke::Spring => {
            let on = 60.0f64.min(0.6 * f64::from(len));
            let e = if t < on { (core::f64::consts::PI * t / on).sin() } else { 0.0 };
            (0.9 * (0.6 + 0.4 * e), e, 0.12)
        }
        // it sits, bites, and runs on
        Stroke::Accent => {
            let end = ((f64::from(len) - t) / 20.0).clamp(0.0, 1.0);
            (
                (0.75 * (t / 12.0).min(1.0) * (0.55 + 0.45 * (-t / 70.0).exp())) * end,
                (1.0 + 0.9 * (-t / 35.0).exp()) * end,
                0.11,
            )
        }
        Stroke::Held => {
            let e = (t / 40.0).min(1.0);
            (0.4 * e, e.max(0.4), 0.13)
        }
        // a finger that takes the string along and lets go
        Stroke::Pluck => (0.45, if t < 5.0 { 30.0 } else { 0.0 }, 0.20),
    };
    BowFrame {
        pitch_hz: hz as f32,
        speed: (dir * speed) as f32,
        force: (pull * push * flowing_force(hz, z, if st == Stroke::Pluck { 0.45 } else { speed.max(0.2) }, beta))
            as f32,
        contact: beta as f32,
        string: z as f32,
    }
}
fn phrase(roll: [f64; 2], st: Stroke, seed: u64, pull: f64, notes: &[(f64, u32)]) -> (Vec<f64>, Vec<u64>, Vec<usize>) {
    let mut v = Violin::new(&electric(roll), seed);
    let (mut x, mut sl, mut at, mut out) = (vec![], vec![], vec![], [[0.0f32; 2]; FRAME]);
    for (i, (hz, len)) in notes.iter().enumerate() {
        at.push(sl.len());
        for ms in 0..*len {
            v.render(frame(st, *hz, ms, *len, if i % 2 == 0 { 1.0 } else { -1.0 }, pull), &mut out);
            x.extend(v.pickup);
            sl.push(v.slips());
        }
    }
    (x, sl, at)
}
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let f = |m: f64| 440.0 * 2f64.powf((m - 69.0) / 12.0);
    let run: Vec<(f64, u32)> =
        (0..24).map(|i| (f([62.0, 69.0, 65.0, 74.0, 57.0, 70.0][i % 6] + [0.0, 2.0, 5.0, -2.0][i / 6]), 125)).collect();
    let long: Vec<(f64, u32)> = run.iter().step_by(4).map(|n| (n.0, 600)).collect();
    println!("difference between the two strings, and strokes that reach one slip a period");
    for st in [Stroke::Spring, Stroke::Accent, Stroke::Pluck, Stroke::Held] {
        for pull in if st == Stroke::Pluck {
            vec![1.0]
        } else if st == Stroke::Spring {
            vec![1.8, 2.5, 3.5, 5.0]
        } else if st == Stroke::Accent {
            vec![1.0, 1.4]
        } else {
            vec![1.0, 1.4]
        } {
            let rows: Vec<[f64; 6]> = std::thread::scope(|s| {
                (0..8u64)
                    .map(|seed| {
                        let notes = if st == Stroke::Held { &long } else { &run };
                        s.spawn(move || {
                            let [a, b] = [[0.0, 1.0], [5.2, 17.0]].map(|r| phrase(r, st, seed, pull, notes));
                            let clean = |p: &(Vec<f64>, Vec<u64>, Vec<usize>)| {
                                // the stroke's own time under the bow, without its first 15 ms
                                let to = match st {
                                    Stroke::Spring => 55,
                                    Stroke::Accent => 105,
                                    Stroke::Pluck => 100,
                                    Stroke::Held => 500,
                                };
                                let n =
                                    p.2.iter()
                                        .zip(notes)
                                        .filter(|(at, n)| {
                                            let w = f64::from(to - 15) * 1e-3 * n.0;
                                            ((p.1[**at + to as usize] - p.1[**at + 15]) as f64 / w - 1.0).abs() < 0.15
                                        })
                                        .count();
                                100.0 * n as f64 / notes.len() as f64
                            };
                            // energy above 1.5 kHz against all, first 30 ms of every note
                            let bright = |p: &(Vec<f64>, Vec<u64>, Vec<usize>)| {
                                let (mut lo, mut hi, mut all) = (0.0, 0.0, 1e-30);
                                for at in &p.2 {
                                    for v in &p.0[at * 48..(at + 30) * 48] {
                                        lo += 0.178 * (v - lo);
                                        hi += (v - lo).powi(2);
                                        all += v * v;
                                    }
                                }
                                10.0 * f64::log10(hi / all)
                            };
                            let e = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>().sqrt();
                            let level = 20.0 * (e(&b.0) / e(&a.0)).log10();
                            [clean(&a), clean(&b), bright(&a), bright(&b), level, 0.0]
                        })
                    })
                    .collect::<Vec<_>>()
                    .into_iter()
                    .map(|j| j.join().unwrap())
                    .collect()
            });
            let m: [f64; 6] = core::array::from_fn(|i| rows.iter().map(|r| r[i]).sum::<f64>() / 8.0);
            let sd = |a: usize, b: usize| {
                let g = m[b] - m[a];
                (rows.iter().map(|r| (r[b] - r[a] - g).powi(2)).sum::<f64>()).sqrt() / 8.0
            };
            println!(
                "{st:?} force x{pull}: clean {:3.0} -> {:3.0} % (± {:.0}), treble in the attack {:+.1} ± {:.1} dB, level {:+.1} dB",
                m[0],
                m[1],
                sd(0, 1),
                m[3] - m[2],
                sd(2, 3),
                m[4]
            );
        }
    }
    // Bach, Toccata in D minor, beginning
    let mut bach = vec![
        (81.0, 110),
        (79.0, 90),
        (81.0, 900),
        (79.0, 110),
        (77.0, 110),
        (76.0, 110),
        (74.0, 110),
        (73.0, 260),
        (74.0, 800),
    ];
    for _ in 0..1 {
        for m in [
            73.0, 74.0, 76.0, 73.0, 74.0, 76.0, 73.0, 74.0, 76.0, 77.0, 79.0, 76.0, 77.0, 79.0, 76.0, 77.0, 79.0, 81.0,
            82.0, 79.0, 81.0, 82.0, 79.0, 81.0, 82.0, 79.0, 81.0, 77.0, 79.0, 76.0, 77.0, 74.0, 76.0, 73.0,
        ] {
            bach.push((m, 105));
        }
        bach.push((74.0, 900));
    }
    let notes: Vec<(f64, u32)> = bach.iter().map(|n| (f(n.0), n.1)).collect();
    for st in [Stroke::Spring, Stroke::Accent, Stroke::Pluck] {
        for (n, r) in [("plain", [0.0, 1.0]), ("roll", [5.2, 17.0])] {
            let x = phrase(r, st, 3, if st == Stroke::Spring { 2.5 } else { 1.2 }, &notes).0;
            std::fs::write(
                format!("{dir}/el-{st:?}-{n}.f32"),
                x.iter().flat_map(|v| (*v as f32).to_le_bytes()).collect::<Vec<u8>>(),
            )
            .unwrap();
        }
    }
}
