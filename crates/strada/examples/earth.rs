//! How much hair and how much earth an instrument has, on four held tones.
use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};
use strada::bow::{Size, flowing_force};
use strada::observe::{db, partial};
use strada::stage::{rooted, viola};

fn main() {
    let dry = |p: ViolinPreset| ViolinPreset { room: 0.0, ..p.with_rosin(0.82) };
    let all = [
        ("golden", ViolinPreset::golden(), Size::Violin),
        ("golden earth", ViolinPreset::golden_earth(), Size::Violin),
        ("rooted", rooted(ViolinPreset::golden_earth()), Size::Violin),
        ("viola", viola(), Size::Viola),
    ];
    println!(
        "{:<14}{:>8} | a tone on each string: slips a period at first and later, overtones from the 4th, how many clear, wavering, brittle noise above 3 kHz",
        "preset", "level"
    );
    for (name, p, size) in all {
        let p = dry(p);
        let (mut row, mut level) = (String::new(), 0.0);
        let mut file = Vec::new();
        // a viola's strings lie a fifth lower
        let low = if size == Size::Viola { 1.5 } else { 1.0 };
        for hz in [220.0, 330.0, 494.0, 740.0].map(|f: f64| f / low) {
            let z = size.string(hz);
            let mut violin = Violin::new(&p, 3);
            let mut out = [[0.0; 2]; FRAME];
            let mut x = Vec::new();
            let (mut slips, mut start) = (0, 0);
            for ms in 0..1800 {
                let speed = 0.32 * (ms as f64 / 90.0).min(1.0) * ((1800 - ms) as f64 / 90.0).min(1.0);
                let force = 1.15 * flowing_force(hz, z, speed.max(0.05), 0.11);
                if ms == 120 {
                    start = violin.slips();
                }
                if ms == 600 {
                    slips = violin.slips();
                }
                let bow = BowFrame {
                    pitch_hz: hz as f32,
                    speed: speed as f32,
                    force: force as f32,
                    contact: 0.11,
                    string: z as f32,
                };
                violin.render(bow, &mut out);
                x.extend(out.iter().map(|s| 0.5 * f64::from(s[0] + s[1])));
                file.extend(out.iter().flatten().flat_map(|s| s.to_le_bytes()));
            }
            let slips = (violin.slips() - slips) as f64 / (1.2 * hz);
            let x = &x[28_800..76_800];
            // quarters of a second: how strong every partial is, and how steady
            let parts: Vec<&[f64]> = x.as_chunks::<12_000>().0.iter().map(|c| &c[..]).collect();
            let f = (-16..=16)
                .map(|k| hz * 2f64.powf(f64::from(k) / 9600.0))
                .max_by(|a, b| {
                    let p = |f: f64| (1..6).map(|k| partial(x, f * f64::from(k)).norm()).sum::<f64>();
                    p(*a).total_cmp(&p(*b))
                })
                .unwrap();
            let n = ((11_000.0 / f) as usize).min(30);
            let at: Vec<Vec<f64>> =
                (1..=n).map(|k| parts.iter().map(|x| partial(x, f * k as f64).norm()).collect()).collect();
            let beside: Vec<f64> = (1..=n)
                .map(|k| {
                    (parts
                        .iter()
                        .flat_map(|x| [-0.4, 0.4].map(|d| partial(x, f * (k as f64 + d)).norm().powi(2)))
                        .sum::<f64>()
                        / 8.0)
                        .sqrt()
                })
                .collect();
            let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
            let power = |a: usize, b: usize| at[a..b.min(n)].iter().map(|v| mean(v).powi(2)).sum::<f64>();
            let rich = db((power(3, 30) / power(0, 3)).sqrt());
            let clear = at.iter().zip(&beside).filter(|(v, b)| mean(v) > 4.0 * **b).count();
            let waver = (1..n)
                .filter(|k| mean(&at[*k]) > 4.0 * beside[*k])
                .map(|k| {
                    let m = mean(&at[k]);
                    (at[k].iter().map(|v| (v - m).powi(2)).sum::<f64>() / 4.0).sqrt() / m
                })
                .collect::<Vec<_>>();
            let high = (3000.0 / f) as usize;
            let brittle =
                db((beside[high.min(n - 1)..].iter().map(|b| b * b * f / 4.0).sum::<f64>() / power(0, 30)).sqrt());
            level += strada::observe::rms(x) / 4.0;
            row += &format!(
                "  {:.2} {slips:.2} {rich:>5.1} {clear:>2}/{n} {:>2.0}% {brittle:>5.1}",
                start as f64 / (0.12 * hz),
                100.0 * mean(&waver)
            );
        }
        // two and a half octaves in semitones: how evenly do they speak?
        let scale: Vec<f64> = (0..31)
            .map(|k| {
                let hz = 196.0 / low * 2f64.powf((f64::from(k) + 0.3) / 12.0);
                let (mut violin, mut out) = (Violin::new(&p, 3), [[0.0; 2]; FRAME]);
                let z = size.string(hz);
                let bow = BowFrame {
                    pitch_hz: hz as f32,
                    speed: 0.3,
                    force: 1.15 * flowing_force(hz, z, 0.3, 0.11) as f32,
                    contact: 0.11,
                    string: z as f32,
                };
                let x: Vec<f64> = (0..400)
                    .flat_map(|_| {
                        violin.render(bow, &mut out);
                        out.map(|s| f64::from(s[0]))
                    })
                    .collect();
                strada::observe::db(strada::observe::rms(&x[9_600..]))
            })
            .collect();
        let mean = scale.iter().sum::<f64>() / 31.0;
        let (low, high) = scale.iter().fold((0.0f64, 0.0f64), |(l, h), x| (l.min(x - mean), h.max(x - mean)));
        let spread = (scale.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 31.0).sqrt();
        println!(
            "{name:<14}{:>8.1} |{row} | semitones spread {spread:.1} dB, {low:.1}..{high:+.1}",
            20.0 * level.log10()
        );
        if let Some(dir) = std::env::args().nth(1) {
            std::fs::write(format!("{dir}/earth-{}.f32", name.replace(' ', "-")), file).unwrap();
        }
    }
}
