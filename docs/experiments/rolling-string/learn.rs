//! A hand practises swelling tones on either string, then plays them as other players and
//! between the tones it knows.
use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};
use strada::{
    bow::{Size, flowing_force},
    stage::rooted,
};

/// Force over the usual one, how it changes with speed, and the place on the string.
type Way = [f64; 3];
const KNOWN: [f64; 8] = [196.0, 246.9, 293.7, 370.0, 440.0, 554.4, 659.3, 830.6];
const BETWEEN: [f64; 4] = [220.0, 329.6, 493.9, 740.0];

/// Share of 50 ms windows that slip once a period, in a tone that swells and fades.
fn take(roll: [f64; 2], hz: f64, seed: u64, way: Option<Way>) -> f64 {
    let p = ViolinPreset { roll, room: 0.0, f_holes: 0.0, open_strings: 0.0, ..rooted(ViolinPreset::golden_earth()) };
    let (mut v, mut out, z) = (Violin::new(&p, seed), [[0.0f32; 2]; FRAME], Size::Violin.string(hz));
    let loud = [0.35, 0.50, 0.65][(seed % 3) as usize];
    let (mut ok, mut all, mut last) = (0, 0, 0);
    for ms in 0..1300u32 {
        let t = f64::from(ms) / 1300.0;
        let swell = (core::f64::consts::PI * t).sin();
        let e = (f64::from(ms) / 30.0).min(1.0).min(f64::from(1300 - ms) / 30.0);
        let speed = loud * (0.5 + 0.5 * swell);
        let hz =
            hz * 2f64.powf(0.01 * (t * 4.0).min(1.0) * (core::f64::consts::TAU * 5.6 * f64::from(ms) / 1000.0).sin());
        let (pull, beta) = way.map_or((0.75 + 0.7 * swell, 0.13), |w| (w[0] * (speed / 0.35).powf(w[1]), w[2]));
        v.render(
            BowFrame {
                pitch_hz: hz as f32,
                speed: (speed * e) as f32,
                force: (pull * flowing_force(hz, z, speed, beta) * e.max(0.4)) as f32,
                contact: beta as f32,
                string: z as f32,
            },
            &mut out,
        );
        if ms % 50 == 49 {
            let r = (v.slips() - last) as f64 / (0.05 * hz);
            last = v.slips();
            if (100..1250).contains(&ms) {
                all += 1;
                ok += u32::from((r - 1.0).abs() < 0.12);
            }
        }
    }
    100.0 * f64::from(ok) / f64::from(all)
}
fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let (s, n) = v.fold((0.0, 0.0), |a, x| (a.0 + x, a.1 + 1.0));
    s / n
}

fn practise(roll: [f64; 2], hz: f64) -> Way {
    let mut ways: Vec<(Way, Vec<f64>)> = vec![];
    for a in [0.6, 0.75, 0.9, 1.1, 1.35, 1.7, 2.1] {
        for g in [-0.7, -0.35, 0.0, 0.35] {
            for b in [0.10, 0.13, 0.17] {
                ways.push(([a, g, b], vec![]));
            }
        }
    }
    // most ways are given up early
    for (keep, seeds) in [(24, 0..3u64), (8, 3..9), (1, 9..21)] {
        for w in &mut ways {
            for s in seeds.clone() {
                w.1.push(take(roll, hz, 1000 + s, Some(w.0)));
            }
        }
        ways.sort_by(|a, b| mean(b.1.iter().copied()).total_cmp(&mean(a.1.iter().copied())));
        ways.truncate(keep);
    }
    ways[0].0
}
fn way_at(known: &[Way], hz: f64) -> Way {
    let i = KNOWN.iter().rposition(|k| *k <= hz).unwrap_or(0).min(KNOWN.len() - 2);
    let u = ((hz / KNOWN[i]).ln() / (KNOWN[i + 1] / KNOWN[i]).ln()).clamp(0.0, 1.0);
    core::array::from_fn(|k| known[i][k] * (1.0 - u) + known[i + 1][k] * u)
}
fn spread<T: Send, R: Send>(items: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    let n = items.len();
    let (queue, done) = (
        std::sync::Mutex::new(items.into_iter().enumerate().collect::<Vec<_>>()),
        std::sync::Mutex::new((0..n).map(|_| None).collect::<Vec<Option<R>>>()),
    );
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let Some((i, x)) = queue.lock().unwrap().pop() else { break };
                    let r = f(x);
                    done.lock().unwrap()[i] = Some(r);
                }
            });
        }
    });
    done.into_inner().unwrap().into_iter().map(|r| r.unwrap()).collect()
}
fn main() {
    let strings = [("sideways only", [0.0, 1.0]), ("rolling", [5.2, 17.0])];
    let jobs: Vec<([f64; 2], f64)> = strings.iter().flat_map(|s| KNOWN.map(|hz| (s.1, hz))).collect();
    let ways = spread(jobs, |(r, hz)| practise(r, hz));
    for (i, (name, _)) in strings.iter().enumerate() {
        println!("{name}:");
        for (hz, w) in KNOWN.iter().zip(&ways[8 * i..]) {
            println!("  {hz:5.1} Hz force {:.2} speed^{:+.2} place {:.2}", w[0], w[1], w[2]);
        }
    }
    for (set, tones) in [("practised tones", &KNOWN[..]), ("tones between", &BETWEEN[..])] {
        // four rows: old hand and learnt hand on either string, same players in each
        let n = 15u64;
        let jobs: Vec<(usize, bool, f64, u64)> = (0..2)
            .flat_map(|i| {
                [false, true]
                    .into_iter()
                    .flat_map(move |l| tones.iter().flat_map(move |hz| (0..n).map(move |s| (i, l, *hz, 5000 + s))))
            })
            .collect();
        let r = spread(jobs, |(i, l, hz, s)| take(strings[i].1, hz, s, l.then(|| way_at(&ways[8 * i..8 * i + 8], hz))));
        let m = tones.len() * n as usize;
        let row = |k: usize| &r[k * m..(k + 1) * m];
        let gain = |a: usize, b: usize| {
            let d: Vec<f64> = row(a).iter().zip(row(b)).map(|(x, y)| x - y).collect();
            let g = mean(d.iter().copied());
            (g, d.iter().map(|x| (x - g).powi(2)).sum::<f64>().sqrt() / d.len() as f64)
        };
        println!("{set}, {m} takes a row");
        for i in 0..2 {
            let g = gain(2 * i + 1, 2 * i);
            println!(
                "  {:14} old hand {:3.0} %, learnt {:3.0} %, {:+.1} ± {:.1}",
                strings[i].0,
                mean(row(2 * i).iter().copied()),
                mean(row(2 * i + 1).iter().copied()),
                g.0,
                g.1
            );
        }
        let g = gain(3, 1);
        println!("  rolling over sideways, both learnt {:+.1} ± {:.1}", g.0, g.1);
    }
}
