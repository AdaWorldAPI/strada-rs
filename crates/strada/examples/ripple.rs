//! Can the phases behind the two openings tell the hand what the string does?
//! Held tones under many forces; each 200 ms window is labelled by the slips counted in
//! the string, and judged only by what arrives at a listener.
use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};
use strada::aperture::{Scene, Slits};
use strada::bow::{Size, flowing_force};
use strada::observe::Complex;
use strada::stage::rooted;

const PARTIALS: usize = 9;
const SEEDS: u64 = 3;

#[derive(Clone)]
struct Window {
    slips: f64,
    /// Mean triple products: phase of partial 1 plus k minus k+1, which no delay changes.
    shape: [Complex; PARTIALS - 1],
    size: [f64; PARTIALS - 1],
    amp: [f64; PARTIALS],
}

fn take(hz: f64, pull: f64, seed: u64, scene: &Scene) -> Vec<Window> {
    let z = Size::Violin.string(hz);
    let mut v = Violin::new(&rooted(ViolinPreset::golden_earth()), seed);
    let (mut slits, mut out) = (Slits::default(), [[0.0; 2]; FRAME]);
    let (mut n, mut last) = (0u64, 0);
    let beats = (hz * 0.010).round().max(1.0);
    let block = (beats * 48_000.0 / hz).round() as usize;
    let (mut sum, mut at) = ([Complex::default(); PARTIALS], 0);
    let zero = Window {
        slips: 0.0,
        shape: [Complex::default(); PARTIALS - 1],
        size: [0.0; PARTIALS - 1],
        amp: [0.0; PARTIALS],
    };
    let (mut w, mut all) = (zero.clone(), vec![]);
    for ms in 0..1400u32 {
        let e = (f64::from(ms) / 40.0).min(1.0);
        let force = pull * flowing_force(hz, z, 0.45, 0.13) * e.max(0.4);
        v.render(
            BowFrame {
                pitch_hz: hz as f32,
                speed: (0.45 * e) as f32,
                force: force as f32,
                contact: 0.13,
                string: z as f32,
            },
            &mut out,
        );
        for s in &out {
            let y = slits.run(0.5 * f64::from(s[0] + s[1]), scene)[1];
            n += 1;
            let back = Complex::polar(1.0, -core::f64::consts::TAU * (hz * n as f64 / 48_000.0).fract());
            let mut turn = back;
            for a in &mut sum {
                *a = a.plus(Complex { re: y * turn.re, im: y * turn.im });
                turn = turn.times(back);
            }
            at += 1;
            if at == block {
                for k in 0..PARTIALS - 1 {
                    let t = sum[0].times(sum[k]).against(sum[k + 1]);
                    w.shape[k] = w.shape[k].plus(t);
                    w.size[k] += t.norm();
                }
                for (a, s) in w.amp.iter_mut().zip(&sum) {
                    *a += s.norm();
                }
                (sum, at) = ([Complex::default(); PARTIALS], 0);
            }
        }
        if ms % 200 == 199 {
            w.slips = (v.slips() - last) as f64 / (0.2 * hz);
            last = v.slips();
            if ms > 200 {
                all.push(w);
            }
            w = zero.clone();
        }
    }
    all
}

/// Chance that a bad window scores lower than a good one; 0.5 is guessing.
fn told(good: &[f64], bad: &[f64]) -> f64 {
    let n: f64 = good
        .iter()
        .flat_map(|g| {
            bad.iter().map(move |b| {
                if g > b {
                    1.0
                } else if g == b {
                    0.5
                } else {
                    0.0
                }
            })
        })
        .sum();
    n / (good.len() * bad.len()).max(1) as f64
}

fn main() {
    let tones = [196.0, 246.9, 293.7, 370.0, 440.0, 554.4, 659.3, 830.6];
    let scene = |x: f64| Scene { spread: 12.0, x, ..Scene::default() };
    println!("windows, share clean | told apart by: steadiness of phase, remembered phase, loudness of partials, both");
    std::thread::scope(|s| {
        let jobs: Vec<_> = tones
            .map(|hz| {
                s.spawn(move || {
                    let side = scene(0.0).first_silence(hz, 2.0).unwrap_or(1.0);
                    [0.0, side, 0.5 * side].map(|x| {
                        let sc = scene(x);
                        let sets: Vec<Vec<Window>> = (0..SEEDS)
                            .map(|seed| {
                                [0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.15, 1.3, 1.6, 2.0]
                                    .iter()
                                    .flat_map(|f| take(hz, *f, 11 + seed, &sc))
                                    .collect()
                            })
                            .collect();
                        let clean = |w: &Window| (w.slips - 1.0).abs() < 0.03;
                        let unit = |c: Complex| {
                            let n = c.norm().max(1e-30);
                            Complex { re: c.re / n, im: c.im / n }
                        };
                        // the memory comes from the first player, the judging is done on the others
                        let mut mem = [Complex::default(); PARTIALS - 1];
                        let mut bright = [0.0; PARTIALS];
                        for w in sets[0].iter().filter(|w| clean(w)) {
                            for k in 0..PARTIALS - 1 {
                                mem[k] = mem[k].plus(unit(w.shape[k]));
                            }
                            let t: f64 = w.amp.iter().sum();
                            for k in 0..PARTIALS {
                                bright[k] += w.amp[k] / t;
                            }
                        }
                        let norm = bright.iter().map(|b| b * b).sum::<f64>().sqrt().max(1e-30);
                        let score = |w: &Window| {
                            let size: f64 = w.size.iter().sum::<f64>().max(1e-30);
                            let steady = w.shape.iter().map(|c| c.norm()).sum::<f64>() / size;
                            let close = (0..PARTIALS - 1)
                                .map(|k| {
                                    let m = unit(mem[k]);
                                    let u = unit(w.shape[k]);
                                    u.re * m.re + u.im * m.im
                                })
                                .sum::<f64>()
                                / (PARTIALS - 1) as f64;
                            let len = w.amp.iter().map(|a| a * a).sum::<f64>().sqrt().max(1e-30);
                            let loud = (0..PARTIALS).map(|k| w.amp[k] * bright[k]).sum::<f64>() / len / norm;
                            [steady, close, loud, close + 4.0 * loud]
                        };
                        let (good, bad): (Vec<_>, Vec<_>) = sets[1..].iter().flatten().partition(|w| clean(w));
                        let (g, b): (Vec<_>, Vec<_>) =
                            (good.iter().map(|w| score(w)).collect(), bad.iter().map(|w| score(w)).collect());
                        let col = |v: &[[f64; 4]], i: usize| v.iter().map(|s| s[i]).collect::<Vec<_>>();
                        (g.len(), b.len(), [0, 1, 2, 3].map(|i| told(&col(&g, i), &col(&b, i))))
                    })
                })
            })
            .into_iter()
            .collect();
        let mut mean = [[0.0; 4]; 3];
        for (hz, j) in tones.iter().zip(jobs) {
            for (p, (g, b, t)) in j.join().unwrap().into_iter().enumerate() {
                println!(
                    "{hz:6.1} Hz {}: {:3} {:3.0} % | {:.2} {:.2} {:.2} {:.2}",
                    ["middle     ", "first silence", "between    "][p],
                    g + b,
                    100.0 * g as f64 / (g + b) as f64,
                    t[0],
                    t[1],
                    t[2],
                    t[3]
                );
                for i in 0..4 {
                    mean[p][i] += t[i] / tones.len() as f64;
                }
            }
        }
        for m in mean {
            println!("mean {:.2} {:.2} {:.2} {:.2}", m[0], m[1], m[2], m[3]);
        }
    });
}
