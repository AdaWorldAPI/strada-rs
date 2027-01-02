//! An electric guitar's strings, picked and bowed, with and without the rolling wave: pickup signals.
use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};
use strada::bow::{Size, flowing_force};
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let f = |m: f64| 440.0 * 2f64.powf((m - 69.0) / 12.0);
    // a riff on the middle strings, then a long tone
    let notes: Vec<(f64, u32)> = [(57, 300), (60, 300), (62, 450), (57, 300), (60, 300), (63, 150), (62, 600), (57, 300), (60, 300), (62, 450), (60, 300), (57, 1500)]
        .iter().map(|n| (f(f64::from(n.0)), n.1)).collect();
    std::thread::scope(|s| {
        for stroke in ["pick", "scrape", "bow", "bite"] {
            for (n, roll) in [("plain", [0.0, 1.0]), ("roll", [5.2, 17.0])] {
                for seed in 1..=4u64 {
                    let (notes, dir) = (&notes, &dir);
                    s.spawn(move || {
                        let mut p = ViolinPreset { roll, room: 0.0, f_holes: 0.0, open_strings: 0.0, ..ViolinPreset::golden_earth() };
                        p.modes.iter_mut().for_each(|m| m[2] *= 0.15);
                        let mut v = Violin::new(&p.with_rosin(1.1), seed);
                        let (mut x, mut out, mut good) = (Vec::new(), [[0.0f32; 2]; FRAME], [0u32; 2]);
                        for (i, (hz, len)) in notes.iter().enumerate() {
                            let z = Size::Cello.string(*hz);
                            let dirn = if i % 2 == 0 { 1.0 } else { -1.0 };
                            let mut at = 0;
                            for ms in 0..*len {
                                let t = f64::from(ms);
                                let end = ((f64::from(*len) - t) / 15.0).clamp(0.0, 1.0);
                                let (speed, push, beta) = match stroke {
                                    // takes the string along for 3 ms and lets go
                                    "pick" => (0.6, if t < 3.0 { 30.0 } else { 0.0 }, 0.15),
                                    // the edge of the pick rubs for 25 ms, near the bridge
                                    "scrape" => (1.0, if t < 25.0 { 2.5 } else { 0.0 }, 0.06),
                                    "bow" => (0.4 * (t / 40.0).min(1.0) * end, 1.3 * (t / 40.0).clamp(0.4, 1.0) * end, 0.12),
                                    _ => (0.75 * (t / 12.0).min(1.0) * (0.55 + 0.45 * (-t / 70.0).exp()) * end, (1.2 + 0.9 * (-t / 35.0).exp()) * end, 0.10),
                                };
                                let force = push * flowing_force(*hz, z, speed.max(0.2), beta);
                                v.render(BowFrame { pitch_hz: *hz as f32, speed: (dirn * speed) as f32, force: force as f32, contact: beta as f32, string: z as f32 }, &mut out);
                                x.extend(v.pickup.map(|y| y as f32));
                                if ms == 60 { at = v.slips() }
                            }
                            let w = f64::from(len - 60) * 1e-3 * hz;
                            good[0] += u32::from(((v.slips() - at) as f64 / w - 1.0).abs() < 0.1);
                            good[1] += 1;
                        }
                        println!("{stroke} {n} {seed}: one slip a period in {} of {}", good[0], good[1]);
                        std::fs::write(format!("{dir}/{stroke}-{n}-{seed}.f32"), x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
                    });
                }
            }
        }
    });
}
