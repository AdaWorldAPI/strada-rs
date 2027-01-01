//! Does hearing steady the hand? Three arms, same seeds, judged by ndarray's ear.
use ndarray::hpc::audio::bowed::Ear as Judge;
use strada::{FRAME, circle::Fifths, ear::Listens, observe::beating, sid::Clock, stage::*, tune::*};
fn take(t: &Tune, seed: u64, l: Listens, sway: f64, bow: [f64; 3], ms: usize) -> Vec<[f32; 2]> {
    let mut s = Stage::with_tune(t, seed);
    s.listens = l;
    s.touch.sway = sway;
    s.target = Mix { chip: [0.; 3], bow, room: 0., ..Mix::CHIP };
    let mut o = [[0.; 2]; FRAME];
    (0..ms)
        .flat_map(|_| {
            s.render(&mut o);
            o
        })
        .collect()
}
fn main() {
    let a: Vec<u64> = std::env::args().skip(1).map(|x| x.parse().unwrap()).collect();
    let (from, n) = (a[0], a[1]);
    let sway = a.get(2).copied().unwrap_or(1) as f64;
    let arms = [("deaf", Listens::Deaf), ("another", Listens::Another), ("itself", Listens::Itself)];
    // three strings at once so that "another" has somebody to hear; solo voice judged alone
    let flat = Instrument { vibrato: [0.; 3], ..SAW };
    let lines = [
        Line::new(0, flat, 5, &[(330., 350, 9)]),
        Line::new(1, flat, 5, &[(247.5, 350, 9)]),
        Line::new(2, flat, 5, &[(440., 350, 9)]),
    ];
    let solo = Tune::compile(Clock::Pal, &lines, &[(0, 15)], 360);
    let two = two_tones(Fifths::Pure, 220.0, 14);
    let hz = Clock::Pal.pitch(Clock::Pal.word(330.));
    let rows: Vec<_> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..4u64)
            .map(|w| {
                let (solo, two) = (&solo, &two);
                sc.spawn(move || {
                    let mut r = vec![];
                    for seed in (from..from + n).filter(|s| s % 4 == w) {
                        let mut row = vec![];
                        for (_, l) in arms {
                            // the others play, and are heard by nobody but their own ears: gain of the judge's voice only
                            let y = take(solo, seed * 100, l, sway, [1., 1e-9, 1e-9], 6800);
                            let mono: Vec<f32> = y.iter().map(|s| 0.5 * (s[0] + s[1])).collect();
                            let j = Judge::new();
                            let c: Vec<(f64, f64)> = mono[48 * 800..48 * 6700]
                                .as_chunks::<4800>()
                                .0
                                .iter()
                                .map(|w| {
                                    let h = j.note(w, hz as f32);
                                    (h.cents as f64, h.loudness as f64)
                                })
                                .collect();
                            let m = c.iter().map(|x| x.0).sum::<f64>() / c.len() as f64;
                            let sd = (c.iter().map(|x| (x.0 - m).powi(2)).sum::<f64>() / c.len() as f64).sqrt();
                            let off = (c.iter().map(|x| x.0 * x.0).sum::<f64>() / c.len() as f64).sqrt();
                            let lm = c.iter().map(|x| x.1).sum::<f64>() / c.len() as f64;
                            let ls = (c.iter().map(|x| (x.1 - lm).powi(2)).sum::<f64>() / c.len() as f64).sqrt();
                            let y = take(two, seed * 100 + 7, l, sway, [0., 1., 1.], 9000);
                            let b: Vec<f64> = y[48 * 1500..48 * 8900].iter().map(|s| (s[0] + s[1]) as f64).collect();
                            let (rate, depth) = beating(&b, 221.5, 1., 5.5);
                            row.push([off, sd, m, ls, (rate - 2.995).abs(), depth]);
                        }
                        r.push((seed, row));
                    }
                    r
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    println!(
        "{:<8} {:>9} {:>9} {:>9} {:>9} {:>9} {:>9}",
        "", "off c rms", "wander c", "mean c", "loud sd", "|beat| Hz", "depth"
    );
    for (i, (name, _)) in arms.iter().enumerate() {
        let k = rows.len() as f64;
        let m: Vec<String> =
            (0..6).map(|c| format!("{:9.3}", rows.iter().map(|r| r.1[i][c]).sum::<f64>() / k)).collect();
        println!("{name:<8} {}", m.join(" "));
    }
    for c in [0, 1, 3, 4] {
        let w = rows.iter().filter(|r| r.1[2][c] < r.1[0][c]).count();
        let x = rows.iter().filter(|r| r.1[2][c] < r.1[1][c]).count();
        println!("measure {c}: itself better than deaf {w}/{0}, than another {x}/{0}", rows.len());
    }
}
