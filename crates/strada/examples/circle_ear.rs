//! Closes the circle: what arrives behind the two openings moves the bow's pressure.
//! The ear compares the phases of the partials with those it remembers of a good tone.
use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};
use strada::aperture::{Scene, Slits};
use strada::bow::{Size, flowing_force};
use strada::observe::Complex;
use strada::stage::rooted;

const PARTIALS: usize = 9;
const SEEDS: usize = 7;
type Shape = [Complex; PARTIALS - 1];

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    Fixed,
    Counter,
    Ripple,
    Direct,
    Scrambled,
}

fn unit(c: Complex) -> Complex {
    let n = c.norm().max(1e-30);
    Complex { re: c.re / n, im: c.im / n }
}
fn close(a: &Shape, b: &Shape) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| {
            let (a, b) = (unit(*a), unit(*b));
            a.re * b.re + a.im * b.im
        })
        .sum::<f64>()
        / (PARTIALS - 1) as f64
}

struct Ear {
    n: u64,
    block: usize,
    at: usize,
    sum: [Complex; PARTIALS],
    shape: Shape,
}
impl Ear {
    fn new(hz: f64) -> Self {
        Ear {
            n: 0,
            block: ((hz * 0.010).round().max(1.0) * 48_000.0 / hz).round() as usize,
            at: 0,
            sum: Default::default(),
            shape: Default::default(),
        }
    }
    fn hear(&mut self, y: f64, hz: f64) {
        self.n += 1;
        let back = Complex::polar(1.0, -core::f64::consts::TAU * (hz * self.n as f64 / 48_000.0).fract());
        let mut turn = back;
        for a in &mut self.sum {
            *a = a.plus(Complex { re: y * turn.re, im: y * turn.im });
            turn = turn.times(back);
        }
        self.at += 1;
        if self.at == self.block {
            for k in 0..PARTIALS - 1 {
                // remembers for about 60 ms
                let t = self.sum[0].times(self.sum[k]).against(self.sum[k + 1]);
                let s = &mut self.shape[k];
                *s = Complex { re: 0.84 * s.re + t.re, im: 0.84 * s.im + t.im };
            }
            (self.sum, self.at) = (Default::default(), 0);
        }
    }
}

/// Plays one tone; calls `judge(shape, slips)` every 100 ms, which answers the new pull.
/// Returns the share of 100 ms windows from 0.5 s on that slip once a period.
fn play(
    hz: f64,
    start: f64,
    seed: u64,
    hand: Hand,
    ms_all: u32,
    mut judge: impl FnMut(&Shape, f64, f64) -> f64,
) -> f64 {
    let z = Size::Violin.string(hz);
    let mut v = Violin::new(&rooted(ViolinPreset::golden_earth()), seed);
    let (mut slits, mut out, mut ear) = (Slits::default(), [[0.0; 2]; FRAME], Ear::new(hz));
    let mut scene = Scene { spread: 12.0, x: 0.6, ..Scene::default() };
    let (mut last, mut pull, mut goal, mut ok, mut all) = (0, start, start, 0, 0);
    let mut dice = seed | 1;
    for ms in 0..ms_all {
        if hand == Hand::Scrambled && ms % 25 == 0 {
            dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            scene.phase = core::f64::consts::TAU * (dice >> 40) as f64 / (1u64 << 24) as f64;
        }
        pull += 0.03 * (goal - pull);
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
            let x = 0.5 * f64::from(s[0] + s[1]);
            let y = slits.run(x, &scene)[1];
            ear.hear(if hand == Hand::Direct { x } else { y }, hz);
        }
        if ms % 100 == 99 {
            let slips = (v.slips() - last) as f64 / (0.1 * hz);
            last = v.slips();
            if ms >= 500 {
                all += 1;
                ok += usize::from((slips - 1.0).abs() < 0.06);
            }
            if ms > 200 {
                goal = judge(&ear.shape, slips, goal).clamp(0.5, 2.2);
            }
        }
    }
    ok as f64 / f64::from(all.max(1))
}

/// What practice left behind: the phases of a good tone and how far a good one strays.
fn practise(hz: f64, hand: Hand) -> (Shape, f64) {
    let mut kept: Vec<(Shape, bool)> = vec![];
    for (i, f) in [0.55, 0.7, 0.85, 1.0, 1.2, 1.5, 1.9].into_iter().enumerate() {
        play(hz, f, 900 + i as u64, hand, 1000, |s, slips, g| {
            kept.push((*s, (slips - 1.0).abs() < 0.04));
            g
        });
    }
    let mut mem = Shape::default();
    for (s, _) in kept.iter().filter(|k| k.1) {
        for k in 0..PARTIALS - 1 {
            mem[k] = mem[k].plus(unit(s[k]));
        }
    }
    // the bar that separates good from bad best
    let scored: Vec<(f64, bool)> = kept.iter().map(|(s, g)| (close(s, &mem), *g)).collect();
    let n = |g: bool| scored.iter().filter(|s| s.1 == g).count().max(1) as f64;
    let right = |bar: f64| {
        scored.iter().filter(|s| s.1 && s.0 >= bar).count() as f64 / n(true)
            + scored.iter().filter(|s| !s.1 && s.0 < bar).count() as f64 / n(false)
    };
    let bar = scored.iter().map(|s| s.0).max_by(|a, b| right(*a).total_cmp(&right(*b))).unwrap_or(0.0);
    (mem, bar)
}

fn main() {
    let tones = [196.0, 246.9, 293.7, 370.0, 440.0, 554.4, 659.3, 830.6];
    let hands = [
        (Hand::Fixed, "fixed"),
        (Hand::Counter, "slip counter"),
        (Hand::Direct, "ear at the string"),
        (Hand::Ripple, "ear behind the openings"),
        (Hand::Scrambled, "the same, ripples scrambled"),
    ];
    let starts = [0.6, 1.0, 1.6];
    let rows: Vec<Vec<[[f64; SEEDS]; 3]>> = std::thread::scope(|s| {
        let jobs: Vec<_> = tones
            .map(|hz| {
                s.spawn(move || {
                    hands
                        .map(|(hand, _)| {
                            let (mem, bar) = if matches!(hand, Hand::Fixed | Hand::Counter) {
                                Default::default()
                            } else {
                                practise(hz, if hand == Hand::Scrambled { Hand::Ripple } else { hand })
                            };
                            starts.map(|start| {
                                core::array::from_fn(|seed| {
                                    // which way the last change went, and how good the tone was before it
                                    let (mut way, mut was) = (1.0f64, f64::NAN);
                                    play(hz, start, 140 + seed as u64, hand, 3000, |shape, slips, goal| match hand {
                                        Hand::Fixed => goal,
                                        Hand::Counter => {
                                            if slips > 1.06 {
                                                goal * 1.10
                                            } else if slips < 0.94 {
                                                goal * 0.92
                                            } else {
                                                goal
                                            }
                                        }
                                        _ => {
                                            let now = close(shape, &mem);
                                            if now >= bar {
                                                was = f64::NAN;
                                                return goal;
                                            }
                                            // worse than before: the other way
                                            if now < was - 0.02 || goal >= 2.19 || goal <= 0.51 {
                                                way = -way;
                                            }
                                            was = now;
                                            goal * if way > 0.0 { 1.10 } else { 0.91 }
                                        }
                                    })
                                })
                            })
                        })
                        .to_vec()
                })
            })
            .into_iter()
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    println!(
        "share of moments in one standing wave, started too light / right / too heavy; gain over a fixed hand, same takes"
    );
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    for (i, (_, name)) in hands.iter().enumerate() {
        let m = [0, 1, 2].map(|k| 100.0 * mean(&rows.iter().flat_map(|r| r[i][k]).collect::<Vec<_>>()));
        let against = |j: usize| {
            let d: Vec<f64> = rows
                .iter()
                .flat_map(|r| (0..3).flat_map(move |k| (0..SEEDS).map(move |n| 100.0 * (r[i][k][n] - r[j][k][n]))))
                .collect();
            let a = mean(&d);
            (a, (d.iter().map(|x| (x - a).powi(2)).sum::<f64>()).sqrt() / d.len() as f64)
        };
        let (f, c) = (against(0), against(hands.len() - 1));
        println!(
            "{name:28} {:3.0} {:3.0} {:3.0}  mean {:3.0} | over fixed {:+.1} ± {:.1}, over scrambled {:+.1} ± {:.1}",
            m[0],
            m[1],
            m[2],
            mean(&m),
            f.0,
            f.1,
            c.0,
            c.1
        );
    }
}
