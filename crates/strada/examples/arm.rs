//! Does an arm that remembers play better? `arm file.f32 ...`, 48 kHz mono, at least
//! 24 s: she plays one passage twice, then the next one, with and without what she felt.
use strada::bow::Muscle;
use strada::lift::{HOP, Track};
use strada::passage::{Passage, Take};

/// How much of the notes does not come back after four periods, in dB.
fn lock(p: &Passage, take: &Take) -> f64 {
    let (x, mut miss, mut all) = (&take.sound, 0.0, 1e-12);
    for t in p.knots.iter().flat_map(|k| k.span[0]..k.span[1].saturating_sub(6)) {
        let hz = f64::from(take.bow.get(t).map_or(0.0, |b| b.pitch_hz));
        let part = (-8..=8).filter(|_| hz > 100.0).map(|c| {
            let lag = 4.0 * 48_000.0 / (hz * 2f64.powf(f64::from(c) / 800.0));
            let (i, f) = (lag as usize, lag.fract() as f32);
            let (mut m, mut p) = (0.0f32, 0.0f32);
            for j in (HOP * t..HOP * (t + 1)).filter(|j| j + i + 1 < x.len()) {
                let y = x[j + i] * (1.0 - f) + x[j + i + 1] * f;
                m += (x[j] - y).powi(2);
                p += x[j].powi(2) + y * y;
            }
            (m, p)
        });
        if let Some((m, p)) = part.min_by(|a, b| a.0.total_cmp(&b.0)) {
            miss += f64::from(m);
            all += f64::from(p);
        }
    }
    10.0 * (miss / all).log10()
}

fn main() {
    for file in std::env::args().skip(1) {
        let x: Vec<f32> = std::fs::read(&file).unwrap().as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        let track = Track::of(&x);
        let (one, two) = (Passage::cut(&track, 0, 1_200), Passage::cut(&track, 1_200, 2_400));
        let runs: Vec<[[f64; 2]; 4]> = std::thread::scope(|s| {
            let jobs: Vec<_> = (1..=8)
                .map(|seed| {
                    let (mut one, mut two) = (one.clone(), two.clone());
                    s.spawn(move || {
                        let fresh = one.play(seed);
                        one.hand = fresh.hand;
                        let again = one.play(seed + 100);
                        let mut other = one.clone();
                        other.hand = [0; Muscle::BYTES];
                        let plain = two.play(seed + 200);
                        two.hand = again.hand;
                        let knows = two.play(seed + 200);
                        let d = |p: &Passage, t: &Take| [lock(p, t), 100.0 * f64::from(p.against(t))];
                        let o = other.play(seed + 100);
                        [d(&other, &o), d(&one, &again), d(&two, &plain), d(&two, &knows)]
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for (k, what) in ["misses in dB", "distance, %"].iter().enumerate() {
            let m = |a: usize| runs.iter().map(|r| r[a][k]).sum::<f64>() / 8.0;
            println!(
                "{file} {what}: fresh {:.2}, again {:.2}; next passage fresh {:.2}, knowing {:.2}",
                m(0),
                m(1),
                m(2),
                m(3)
            );
        }
    }
}
