//! Does the string lock better in a real line? One player alone, over several players.
//! `settle piece,from,seconds,voice ...`: misses of a period against its eighth follower.
use strada::director::{Director, Piece};
use strada::stage::{LOOK, LOOK_PLAYER};

fn main() {
    for a in std::env::args().skip(1) {
        let v: Vec<u64> = a.split(',').map(|x| x.parse().unwrap()).collect();
        let runs: Vec<[f64; 3]> = std::thread::scope(|s| {
            let jobs: Vec<_> = (1..=4)
                .map(|seed| {
                    let v = v.clone();
                    s.spawn(move || {
                        let mut d = Director::new(Piece::at(v[0] as usize).unwrap(), seed);
                        d.jump(1000 * v[1]);
                        let (mut out, mut look) = ([[0.0f32; 2]; 48], [0.0f32; LOOK]);
                        let (mut x, mut hz) = (Vec::<f64>::new(), Vec::new());
                        let k = 16 + LOOK_PLAYER * v[3] as usize;
                        for ms in 0..1000 * v[2] {
                            d.render(&mut out);
                            x.extend(d.stage.solo(v[3] as usize));
                            if ms % 10 == 0 {
                                d.stage.look(&mut look);
                                hz.push((look[k] as f64, look[k + 1].abs(), look[k + 4]));
                            }
                        }
                        let (mut all, mut once, mut n) = (Vec::new(), 0, 0);
                        // places where the pitch stays within three cents for a tenth of a second
                        for t in (0..hz.len() - 40).step_by(5) {
                            let w = &hz[t..t + 16];
                            let h = w[0].0;
                            if h < 50.0 || w.iter().any(|q| (1200.0 * (q.0 / h).log2()).abs() > 12.0 || q.1 < 0.1) {
                                continue;
                            }
                            let slips = f64::from(w[10].2 - w[0].2) / (0.1 * h);
                            n += 1;
                            once += usize::from((0.93..1.07).contains(&slips));
                            let miss = (-12..=12)
                                .map(|c| {
                                    let lag = 4.0 * 48_000.0 / (h * 2f64.powf(f64::from(c) / 1200.0));
                                    let (i, f) = (lag as usize, lag.fract());
                                    let (mut m, mut p) = (0.0f64, 1e-12f64);
                                    for j in 480 * t..480 * (t + 8) {
                                        let y = x[j + i] * (1.0 - f) + x[j + i + 1] * f;
                                        m += (x[j] - y).powi(2);
                                        p += x[j].powi(2) + y * y;
                                    }
                                    10.0 * (m / p).log10()
                                })
                                .fold(f64::MAX, f64::min);
                            all.push(miss);
                        }
                        all.sort_by(f64::total_cmp);
                        [all[all.len() / 2], all[9 * all.len() / 10], 100.0 * once as f64 / n as f64]
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        let m = |i: usize| {
            let m = runs.iter().map(|r| r[i]).sum::<f64>() / 4.0;
            (m, (runs.iter().map(|r| (r[i] - m).powi(2)).sum::<f64>() / 12.0).sqrt())
        };
        println!(
            "{a}: lock median {:.1} ± {:.1} dB, worst tenth {:.1} ± {:.1} dB, once a period {:.0} ± {:.0} %",
            m(0).0,
            m(0).1,
            m(1).0,
            m(1).1,
            m(2).0,
            m(2).1
        );
    }
}
