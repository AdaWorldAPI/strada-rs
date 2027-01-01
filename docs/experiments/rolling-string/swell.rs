use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};
use strada::{
    bow::{Size, flowing_force},
    stage::rooted,
};
fn take(roll: [f64; 2], seed: u64, pull: f64, hz: f64) -> f64 {
    let p = ViolinPreset { roll, ..rooted(ViolinPreset::golden_earth()) };
    let mut v = Violin::new(&p, seed);
    let mut out = [[0.0f32; 2]; FRAME];
    let z = Size::Violin.string(hz);
    let (mut ok, mut all, mut last) = (0, 0, 0);
    for ms in 0..1500u32 {
        let t = f64::from(ms) / 1500.0;
        let swell = (core::f64::consts::PI * t).sin();
        let e = (f64::from(ms) / 30.0).min(1.0).min(f64::from(1500 - ms) / 30.0);
        let speed = 0.25 + 0.25 * swell;
        let hz = hz
            * 2f64
                .powf(0.12 / 12.0 * (t * 4.0).min(1.0) * (core::f64::consts::TAU * 5.6 * f64::from(ms) / 1000.0).sin());
        v.render(
            BowFrame {
                pitch_hz: hz as f32,
                speed: (speed * e) as f32,
                force: (pull * (0.75 + 0.7 * swell) * flowing_force(hz, z, speed, 0.13) * e.max(0.4)) as f32,
                contact: 0.13,
                string: z as f32,
            },
            &mut out,
        );
        if ms % 50 == 49 {
            let r = (v.slips() - last) as f64 / (0.05 * hz);
            last = v.slips();
            if ms > 100 {
                all += 1;
                ok += u32::from((r - 1.0).abs() < 0.12);
            }
        }
    }
    100.0 * f64::from(ok) / f64::from(all)
}
fn many() {
    for pull in [0.7, 1.0, 1.4, 2.0] {
        let d: Vec<[f64; 2]> = std::thread::scope(|s| {
            let js: Vec<_> = [196.0, 293.7, 440.0, 659.3]
                .map(|hz| {
                    s.spawn(move || {
                        (0..8)
                            .map(|n| [take([0.0, 1.0], n, pull, hz), take([5.2, 17.0], n, pull, hz)])
                            .collect::<Vec<_>>()
                    })
                })
                .into_iter()
                .collect();
            js.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        let n = d.len() as f64;
        let m = [0, 1].map(|i| d.iter().map(|x| x[i]).sum::<f64>() / n);
        let g = m[1] - m[0];
        let e = d.iter().map(|x| (x[1] - x[0] - g).powi(2)).sum::<f64>().sqrt() / n;
        println!("swelling tones, force x{pull}: plain {:.0} %, rolling {:.0} %, {g:+.1} ± {e:.1}", m[0], m[1]);
    }
}
fn main() {
    if std::env::args().nth(1).is_none() {
        return many();
    }
    let dir = std::env::args().nth(1).unwrap();
    for (name, roll) in [("plain", [0.0, 1.0]), ("roll", [5.2, 17.0])] {
        let p = ViolinPreset { roll, ..rooted(ViolinPreset::golden_earth()) };
        let mut v = Violin::new(&p, 5);
        let mut pcm = vec![];
        let mut out = [[0.0f32; 2]; FRAME];
        let (mut ok, mut all) = (0, 0);
        // each tone swells from light to heavy and back
        for (i, hz) in [196.0, 293.7, 440.0, 392.0, 293.7, 196.0].into_iter().enumerate() {
            let z = Size::Violin.string(hz);
            let (dir, mut last) = (if i % 2 == 0 { 1.0 } else { -1.0 }, v.slips());
            for ms in 0..1500u32 {
                let t = f64::from(ms) / 1500.0;
                let swell = (core::f64::consts::PI * t).sin();
                let e = (f64::from(ms) / 30.0).min(1.0).min(f64::from(1500 - ms) / 30.0);
                let speed = 0.25 + 0.25 * swell;
                let hz = hz
                    * 2f64.powf(
                        0.12 / 12.0
                            * (t * 4.0).min(1.0)
                            * (core::f64::consts::TAU * 5.6 * f64::from(ms) / 1000.0).sin(),
                    );
                v.render(
                    BowFrame {
                        pitch_hz: hz as f32,
                        speed: (dir * speed * e) as f32,
                        force: ((0.75 + 0.7 * swell) * flowing_force(hz, z, speed, 0.13) * e.max(0.4)) as f32,
                        contact: 0.13,
                        string: z as f32,
                    },
                    &mut out,
                );
                pcm.extend(out.iter().flatten().flat_map(|x| x.to_le_bytes()));
                if ms % 50 == 49 {
                    let r = (v.slips() - last) as f64 / (0.05 * hz);
                    last = v.slips();
                    if ms > 100 {
                        all += 1;
                        ok += u32::from((r - 1.0).abs() < 0.12);
                    }
                }
            }
        }
        println!("{name}: once a period {} %", 100 * ok / all);
        std::fs::write(format!("{dir}/hear-{name}.f32"), pcm).unwrap();
    }
}
