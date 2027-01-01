//! Hair, rosin, pressure, contact and verve by ear. The aim is not "beautiful" in the
//! abstract: it is what the ear hears from ndarray's approved player at the same
//! notes and bow speeds. Distance is counted in that player's own scatter.
use ndarray::hpc::audio::bowed::{Articulation, Ear, HeardNote, Phrase, Player, Violin, ViolinPreset};
use strada::{FRAME, bow::*, sid::*};
const PITCH: [f32; 8] = [56., 60., 64., 67., 70., 74., 78., 82.];
const TIMES: [(f64, f64); 4] = [(0.0, 0.16), (0.16, 0.16), (0.32, 0.16), (0.48, 0.45)];
fn v(h: &HeardNote) -> [f64; 5] {
    [h.regular, h.ground, h.bright, h.hollow, (h.rough + 1e-4).ln()].map(f64::from)
}
fn hz(m: f32) -> f64 {
    440.0 * 2f64.powf((f64::from(m) - 69.0) / 12.0)
}
fn judge(y: &[f32], m: f32, lead: f64) -> [[f64; 5]; 2] {
    let e = Ear::new();
    let w = |i: usize| {
        let (t, l) = TIMES[i];
        let a = ((lead + t + 0.28 * l) * 48e3) as usize;
        let b = ((lead + t + 0.93 * l) * 48e3) as usize;
        v(&e.note(&y[a..b], hz(m) as f32))
    };
    let s = [w(1), w(2)];
    [core::array::from_fn(|k| 0.5 * (s[0][k] + s[1][k])), w(3)]
}
type Way = [f64; 5]; // force, verve, contact, hair, grain and rubbing
fn ours(m: f32, level: u8, seed: u64, w: Way) -> [[f64; 5]; 2] {
    let p = ViolinPreset::golden().with_rosin(0.82);
    let p = ViolinPreset { room: 0., hair: p.hair * w[3], grain: p.grain * w[4], rub: p.rub * w[4], ..p };
    let (mut viol, mut hand) = (Violin::new(&p, seed), Bowing::new(Clock::Pal, 0, seed));
    let t = Touch { force: w[0], verve: w[1], contact: w[2], ..Touch::default() };
    let mut r = Registers::default();
    let [lo, hi] = Clock::Pal.word(hz(m)).to_le_bytes();
    for (a, b) in [(0, lo), (1, hi), (5, 0x22), (6, level << 4 | 8), (24, 15)] {
        r.store(a, b);
    }
    let (mut o, mut y) = ([[0f32; 2]; FRAME], vec![]);
    for ms in 0..1100u64 {
        let s = ms as f64 / 1000.0;
        let on = TIMES.iter().any(|(t, l)| s >= *t && s < t + l - 0.040);
        r.store(4, 0x20 | u8::from(on));
        viol.render(hand.step(&r, viol.slips(), &t, None), &mut o);
        y.extend(o.iter().map(|s| 0.5 * (s[0] + s[1])));
    }
    judge(&y, m, AHEAD as f64 / 1000.0)
}
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).take(3).map(|x| x.parse().unwrap()).collect();
    let (from, n, full) = (a[0], a[1], a[2] == 0);
    let found: Option<Way> = std::env::args().nth(4).map(|s| {
        let v: Vec<f64> = s.split(',').map(|x| x.parse().unwrap()).collect();
        v.try_into().unwrap()
    });
    let cells: Vec<(f32, u8, f32)> = PITCH.iter().flat_map(|&m| [(m, 7u8, 0.337f32), (m, 10, 0.537)]).collect();
    // the approved player at the same notes: mean and scatter of every quality
    let goal: Vec<[[(f64, f64); 5]; 2]> = std::thread::scope(|s| {
        let h: Vec<_> = cells
            .iter()
            .map(|&(m, _, d)| {
                s.spawn(move || {
                    let x: Vec<_> = (0..8)
                        .map(|k| {
                            let p = Phrase::new(60.)
                                .dynamic(d)
                                .vibrato(0.)
                                .notes(&[(m, 0.16), (m, 0.16), (m, 0.16), (m, 0.45)], Articulation::Detache);
                            let mut pl = Player::confident(
                                ViolinPreset { room: 0., ..ViolinPreset::golden().with_rosin(0.82) },
                                500 + k,
                            );
                            pl.attentive = false;
                            let t = pl.play(&p);
                            judge(&t.mono(), m, 0.25)
                        })
                        .collect();
                    core::array::from_fn(|i| {
                        core::array::from_fn(|q| {
                            let u = x.iter().map(|r: &[[f64; 5]; 2]| r[i][q]).sum::<f64>() / 8.;
                            (u, (x.iter().map(|r| (r[i][q] - u).powi(2)).sum::<f64>() / 7.).sqrt().max(0.02))
                        })
                    })
                })
            })
            .collect();
        h.into_iter().map(|j| j.join().unwrap()).collect()
    });
    // mean distance per seed, and the same split by quality
    let score = |w: Way| -> (Vec<f64>, [f64; 5]) {
        std::thread::scope(|s| {
            let (cells, goal) = (&cells, &goal);
            let h: Vec<_> = (from..from + n)
                .map(|seed| {
                    s.spawn(move || {
                        let mut by = [0.; 5];
                        for (c, g) in cells.iter().zip(goal) {
                            let y = ours(c.0, c.1, seed, w);
                            for i in 0..2 {
                                for q in 0..5 {
                                    by[q] +=
                                        ((y[i][q] - g[i][q].0) / g[i][q].1).abs().min(6.) / (2 * cells.len()) as f64;
                                }
                            }
                        }
                        by
                    })
                })
                .collect();
            let r: Vec<[f64; 5]> = h.into_iter().map(|j| j.join().unwrap()).collect();
            (
                r.iter().map(|b| b.iter().sum::<f64>() / 5.).collect(),
                core::array::from_fn(|q| r.iter().map(|b| b[q]).sum::<f64>() / n as f64),
            )
        })
    };
    let base = score([1., 1., 0., 1., 1.]);
    let show = |name: &str, r: &(Vec<f64>, [f64; 5])| {
        let m = r.0.iter().sum::<f64>() / n as f64;
        let w = r.0.iter().zip(&base.0).filter(|(a, b)| a < b).count();
        println!(
            "{name:<26} {m:5.3}  better {w:2}/{n}   regular {:.2} ground {:.2} bright {:.2} hollow {:.2} rough {:.2}",
            r.1[0], r.1[1], r.1[2], r.1[3], r.1[4]
        );
        m
    };
    show("as it is", &base);
    if let Some(w) = found {
        show("found", &score(w));
        return;
    }
    let mut best: Way = [1., 1., 0., 1., 1.];
    let mut low = base.0.iter().sum::<f64>() / n as f64;
    let ways: [(&str, &[f64]); 5] = [
        ("pressure", &[0.7, 0.85, 1.2, 1.5]),
        ("verve", &[0.0, 0.5, 1.5]),
        ("contact", &[-0.02, 0.02]),
        ("hair", &[0.5, 1.5]),
        ("rosin", &[0.5, 1.5]),
    ];
    for _ in 0..if full { 1 } else { 2 } {
        for (i, (name, tries)) in ways.iter().enumerate() {
            let old = best;
            for t in *tries {
                let mut w = old;
                w[i] = *t;
                let m = show(&format!("{name} {t}"), &score(w));
                if m < low {
                    low = m;
                    best = w;
                }
            }
        }
    }
    println!("best {best:?} {low:.3}");
}
