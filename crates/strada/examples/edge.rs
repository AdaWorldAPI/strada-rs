//! Where on the string, and how hard, a tone locks into one standing wave: for each pitch
//! a map over force and contact point. `edge [speed]`.
use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};
use strada::bow::{Size, flowing_force};
use strada::stage::{rooted, viola};

/// Forces as multiples of [`flowing_force`], and contact points.
const FORCES: [f64; 9] = [0.55, 0.7, 0.85, 1.0, 1.2, 1.45, 1.75, 2.1, 2.5];
const PLACES: [f64; 5] = [0.08, 0.11, 0.14, 0.17, 0.20];

/// How much of one second does not come back after eight periods, in dB, and how long it
/// took from the first touch until it did, in ms.
fn lock(x: &[f64], hz: f64) -> (f64, f64) {
    let away = |from: usize, to: usize| {
        // the period that fits best, a few cents around
        (-10..=10)
            .map(|c| {
                let lag = 8.0 * 48_000.0 / (hz * 2f64.powf(f64::from(c) / 1200.0));
                let (whole, rest) = (lag as usize, lag.fract());
                let (mut miss, mut all) = (0.0, 1e-12);
                for i in from..to {
                    let then = x[i + whole] * (1.0 - rest) + x[i + whole + 1] * rest;
                    miss += (x[i] - then).powi(2);
                    all += x[i].powi(2) + then * then;
                }
                10.0 * (miss / all).log10()
            })
            .fold(f64::MAX, f64::min)
    };
    let start = (0..40).find(|k| away(k * 960, k * 960 + 1_920) < -8.0).map_or(f64::NAN, |k| k as f64 * 20.0);
    (away(40_000, 64_000), start)
}

fn main() {
    let speed: f64 = std::env::args().nth(1).map_or(0.45, |s| s.parse().unwrap());
    let all = [
        (
            "violin",
            ViolinPreset {
                f_holes: 0.0,
                open_strings: 0.0,
                room: 0.0,
                ..rooted(ViolinPreset::golden_earth()).with_rosin(0.82)
            },
            Size::Violin,
            [220.0, 311.0, 415.0, 554.0, 740.0, 988.0, 1319.0],
        ),
        (
            "viola",
            ViolinPreset { f_holes: 0.0, open_strings: 0.0, room: 0.0, ..viola().with_rosin(0.82) },
            Size::Viola,
            [139.0, 175.0, 220.0, 311.0, 415.0, 554.0, 740.0],
        ),
    ];
    std::thread::scope(|scope| {
        let jobs: Vec<_> = all
            .iter()
            .flat_map(|(name, p, size, tones)| tones.map(|hz| (name, p, size, hz)))
            .map(|(name, p, size, hz)| {
                scope.spawn(move || {
                    let z = size.string(hz);
                    let mut text = format!(
                        "{name} {hz:.0} Hz, lock in dB (ms until it locks)\n         contact {PLACES:>10.2?}\n"
                    );
                    for f in FORCES {
                        text += &format!("  force {f:<5}");
                        for beta in PLACES {
                            let force = f * flowing_force(hz, z, speed, beta);
                            let mut violin = Violin::new(p, 3);
                            let mut out = [[0.0; 2]; FRAME];
                            let mut x = Vec::new();
                            for ms in 0..1_550 {
                                let ease = (f64::from(ms) / 40.0).min(1.0);
                                let bow = BowFrame {
                                    pitch_hz: hz as f32,
                                    speed: (speed * ease) as f32,
                                    force: (force * ease.max(0.3)) as f32,
                                    contact: beta as f32,
                                    string: z as f32,
                                };
                                violin.render(bow, &mut out);
                                x.extend(out.map(|s| f64::from(s[0])));
                            }
                            let (db, ms) = lock(&x, hz);
                            text += &format!("  {db:>5.1}({ms:>3.0})");
                        }
                        text += "\n";
                    }
                    text
                })
            })
            .collect();
        for j in jobs {
            print!("{}", j.join().unwrap());
        }
    });
}
