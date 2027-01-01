//! What two strings and the number of body resonances do to a comma: for every partial
//! how fast and how deep it beats, and what a vibrato does to it. `strings [out-prefix]`
use strada::bow::{D, G, OneString};
use strada::circle::Fifths;
use strada::observe::{beating, db, partial, rms};
use strada::sid::Clock;
use strada::stage::{Body, Mix, Stage};
use strada::tune::{Instrument, Line, SAW, Tune, two_tones};

fn play(tune: &Tune, strings: [Option<OneString>; 3], body: Body, bow: [f64; 3], ms: usize) -> Vec<[f64; 2]> {
    let mut s = Stage::with_tune(tune, 7);
    s.rebuild(body, 1.0);
    s.strings = strings;
    s.target = Mix { chip: [0.0; 3], bow, room: 0.0, ..Mix::CHIP };
    let mut out = [[0.0; 2]; 48];
    (0..ms)
        .flat_map(|_| {
            s.render(&mut out);
            out.map(|x| x.map(f64::from))
        })
        .collect()
}

fn ear(x: &[[f64; 2]], e: usize) -> Vec<f64> {
    x.iter().map(|s| s[e]).collect()
}

fn main() {
    let prefix = std::env::args().nth(1);
    let one = [None; 3];
    let two = [None, Some(G), Some(D)];
    let bodies = [12u8, 30, 60, 80, 131];
    std::thread::scope(|scope| {
        for body in bodies {
            let prefix = prefix.clone();
            scope.spawn(move || {
                let mut text = format!("--- {body} resonances\n");
                for (name, base, strings) in [("one string", 220.0, one), ("same pitch, G and D free choice", D.open, one), ("open D, stopped G", D.open, two)] {
                    let x = play(&two_tones(Fifths::Pure, base, 14), strings, Body::Few(body), [0.0, 1.0, 1.0], 11_000);
                    let (l, r) = (ear(&x[96_000..], 0), ear(&x[96_000..], 1));
                    let comma = base * (531_441.0 / 524_288.0 - 1.0);
                    text += &format!("{name}: beats");
                    let mut deep = 0;
                    for k in 1..=10 {
                        let f = base * k as f64;
                        let (rate, depth) = beating(&l, f + 0.5 * comma * k as f64, 0.8 * comma * k as f64, 1.2 * comma * k as f64);
                        deep += usize::from(depth > 0.5);
                        text += &format!(" {:.1}/{:.0}%", rate / comma, 100.0 * depth);
                    }
                    let side: Vec<f64> = l.iter().zip(&r).map(|(a, b)| a - b).collect();
                    text += &format!("  deep {deep}/10, side {:.1} dB\n", db(rms(&side) / rms(&l)));
                    if let Some(p) = &prefix {
                        let pcm: Vec<u8> = x.iter().flatten().flat_map(|v| (*v as f32).to_le_bytes()).collect();
                        std::fs::write(format!("{p}-{body}-{}.f32", name.replace([',', ' '], "")), pcm).unwrap();
                    }
                }
                // one violin with a vibrato: how far every partial swings, and whether they swing together
                let sound = Instrument { vibrato: [18.0, 5.5, 0.1], ..SAW };
                let tune = Tune::compile(Clock::Pal, &[Line::new(0, sound, 10, &[(D.open * 1.5, 1000, 9)])], &[(0, 14)], 500);
                let l = ear(&play(&tune, one, Body::Few(body), [1.0, 0.0, 0.0], 7_000), 0);
                let env: Vec<Vec<f64>> = (1..=12)
                    .map(|k| l[96_000..].windows(1920).step_by(480).map(|w| db(partial(w, D.open * 1.5 * k as f64).norm())).collect())
                    .collect();
                let swing: Vec<f64> = env.iter().map(|e| { let m = e.iter().sum::<f64>() / e.len() as f64; rms(&e.iter().map(|x| x - m).collect::<Vec<_>>()) }).collect();
                let mut alike = 0.0;
                let mut n = 0.0;
                for i in 0..12 { for j in 0..i {
                    let m = |e: &Vec<f64>| e.iter().sum::<f64>() / e.len() as f64;
                    let (a, b) = (m(&env[i]), m(&env[j]));
                    let c = env[i].iter().zip(&env[j]).map(|(x, y)| (x - a) * (y - b)).sum::<f64>() / env[i].len() as f64;
                    alike += (c / (swing[i] * swing[j])).abs(); n += 1.0;
                } }
                text += &format!("vibrato: partials swing {:.1} dB rms, alike {:.2}", swing.iter().sum::<f64>() / 12.0, alike / n);
                // a chromatic scale over two octaves: how much one note differs from the next
                let notes: Vec<(f64, i32, u8)> = (0..25).map(|i| (196.0 * 2f64.powf(f64::from(i) / 12.0), 50, 9)).collect();
                let plain = Instrument { vibrato: [0.0; 3], ..SAW };
                let x = play(&Tune::compile(Clock::Pal, &[Line::new(0, plain, 10, &notes)], &[(0, 14)], 1300), one, Body::Few(body), [1.0, 0.0, 0.0], 25_300);
                let (l, r) = (ear(&x, 0), ear(&x, 1));
                let at = |i: usize| 9_600 + 48_000 * i + 19_200..9_600 + 48_000 * i + 38_400;
                let spread = |v: &[f64]| { let m = v.iter().sum::<f64>() / v.len() as f64; rms(&v.iter().map(|x| x - m).collect::<Vec<_>>()) };
                let level: Vec<f64> = (0..25).map(|i| db(rms(&l[at(i)]))).collect();
                let step: f64 = level.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / 24.0;
                // for every partial of every note: angle and size of left against right
                let mut angles = Vec::new();
                let mut sizes = Vec::new();
                for (i, n) in notes.iter().enumerate() {
                    for k in 1..=8 {
                        let (a, b) = (partial(&l[at(i)], n.0 * f64::from(k)), partial(&r[at(i)], n.0 * f64::from(k)));
                        angles.push(a.against(b).angle());
                        sizes.push(db(a.norm() / b.norm()));
                    }
                }
                let (c, sn) = angles.iter().fold((0.0, 0.0), |(c, s), a| (c + a.cos(), s + a.sin()));
                text += &format!("\nscale: loudness spread {:.1} dB, step {:.1} dB; between the ears: size {:.1} dB, angles together {:.2}", spread(&level), step, spread(&sizes), c.hypot(sn) / angles.len() as f64);
                // one note held for twelve seconds without a tremble
                let l = ear(&play(&Tune::compile(Clock::Pal, &[Line::new(0, plain, 10, &[(D.open, 1000, 9)])], &[(0, 14)], 700), [Some(D), None, None], Body::Few(body), [1.0, 0.0, 0.0], 13_000), 0);
                let move_: Vec<f64> = (1..=12).map(|k| spread(&l[48_000..].as_chunks::<4_800>().0.iter().map(|w| db(partial(w, D.open * f64::from(k)).norm())).collect::<Vec<_>>())).collect();
                text += &format!("\nheld: partials move {:.1} dB rms", move_.iter().sum::<f64>() / 12.0);
                println!("{text}");
            });
        }
    });
}
