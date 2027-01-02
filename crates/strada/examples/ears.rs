//! Puts songs on the stand whose chords are known, hears them, and compares:
//! `ears [folder for the recordings] [all] [room, 0 to 1] [seed]`.
use strada::FRAME;
use strada::band::{Band, PLAYERS};
use strada::hearing::{EVERY, hear};
use strada::motion::Rng;
use strada::resonance::*;
use strada::score::{Note, deal};
use strada::stage::LOOK;

const SONGS: usize = 28;
const BARS: usize = 9;

fn main() {
    let keep = std::env::args().nth(1);
    let one = |n: usize| {
        let mut rng = Rng::new(n as u64 + std::env::args().nth(4).map_or(100, |s| s.parse().unwrap()));
        let mut any = || -> Felt { core::array::from_fn(|_| (15.0 * rng.uniform()).floor() as i8 - 7) };
        let felt = Resonance64::new(any(), any(), any());
        let chords = progression(felt, BARS, &mut rng);
        let home = (12.0 * rng.uniform()) as usize;
        // as many tones in a bar as it is awake, and not all of them in the chord
        let many = [1, 2, 4, 8][(n / 7) % 4];
        let mut notes = vec![];
        for (b, c) in chords.iter().enumerate() {
            let tones: Vec<i32> = c.shape.iter().map(|t| home as i32 + c.root + t).collect();
            notes.push(Note { from: 16 * b, long: 16, key: (36 + tones[0] % 12) as u8 });
            for t in &tones[1..] {
                notes.push(Note { from: 16 * b, long: 16, key: (55 + (t - 7).rem_euclid(12)) as u8 });
            }
            for m in 0..many {
                let t =
                    tones[(3.0 * rng.uniform()) as usize % 3] + if m % 2 == 1 && rng.uniform() < 0.4 { 2 } else { 0 };
                notes.push(Note {
                    from: 16 * b + 16 / many * m,
                    long: 16 / many,
                    key: (69 + (t - 9).rem_euclid(12)) as u8,
                });
            }
        }
        let score = deal(notes, 4, 110.0);
        let awake = 3.5 * (many.max(1) as f64 / (16.0 / 4.0 * 60.0 / 110.0) / 2.0).log2();
        let read = unbuild(&chords, [awake; 3]);
        let file = keep.as_ref().map(|k| format!("{k}/song{n}"));
        let (x, at) =
            match file.as_ref().and_then(|f| Some((std::fs::read(f).ok()?, std::fs::read(format!("{f}.at")).ok()?))) {
                Some((x, at)) => (
                    x.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect::<Vec<i16>>(),
                    at.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect::<Vec<f32>>(),
                ),
                None => {
                    let mut band = Band::new(1);
                    band.stand(score);
                    if let Some(r) = std::env::args().nth(3) {
                        band.room(r.parse().unwrap());
                    }
                    (0..PLAYERS).for_each(|p| band.level(p, if p == n % PLAYERS { 0.9 } else { 0.0 }, 0));
                    let (mut x, mut at, mut o) = (vec![], vec![], [[0.0f32; 2]; FRAME]);
                    for ms in 0..19_200 {
                        band.render(&mut o);
                        x.extend(o.iter().map(|o| (0.5 * (o[0] + o[1]) * 30_000.0) as i16));
                        if ms % 400 == 200 {
                            let mut l = [0.0; LOOK];
                            band.look(&mut l);
                            at.push(l[9]);
                        }
                    }
                    if let Some(f) = file {
                        std::fs::write(&f, x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
                        std::fs::write(f + ".at", at.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
                    }
                    (x, at)
                }
            };
        let h = hear(&x, 48_000);
        let (mut all, mut right, mut homes, mut named) = (0.0, 0.0, 0.0, 0.0);
        let set = |c: &Chord, home: usize| {
            let mut t: Vec<usize> = c.tones().iter().map(|t| (*t as usize + home) % 12).collect();
            t.sort();
            t
        };
        let mut told = String::new();
        for (c, s) in h.chords.iter().zip(&at) {
            let (Some((c, hm)), true) = (c, *s >= 0.0) else { continue };
            let want = &chords[(*s as usize / 16).min(BARS - 1)];
            all += 1.0;
            right += f64::from(u8::from(set(c, *hm) == set(want, home)));
            homes += f64::from(u8::from(*hm == home));
            named += f64::from(u8::from(c == want && *hm == home));
            told += &format!(
                "{}{}/{} ",
                c.name,
                if *hm == home { String::new() } else { format!("+{}", (hm + 12 - home) % 12) },
                want.name
            );
        }
        told = format!("chordal {:.2} {told}", h.chordal);
        (n, [right, homes, named].map(|v| 100.0 * v / f64::max(all, 1.0)), h.says(), read, told)
    };
    let mut rows: Vec<_> = std::thread::scope(|s| {
        let one = &one;
        let h: Vec<_> = (0..4).map(|k| s.spawn(move || (k..SONGS).step_by(4).map(one).collect::<Vec<_>>())).collect();
        h.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    rows.sort_by_key(|r| r.0);
    if std::env::args().nth(2).is_some() {
        rows.iter().for_each(|r| println!("{} {:.0?}\n  {:?}\n  {:?}\n  {}", r.0, r.1, r.2, r.3, r.4));
    }
    let quick = |f: &dyn Fn(usize) -> bool| {
        let v: Vec<f64> = rows.iter().filter(|r| f(r.0)).map(|r| f64::from(r.2.whole()[AROUSAL])).collect();
        v.iter().sum::<f64>() / v.len() as f64
    };
    println!(
        "awake {:.1?} where it is {:.1?}; of each {:.1?}",
        [0, 1, 2, 3].map(|q| quick(&|n| n / 7 % 4 == q)),
        [0, 1, 2, 3].map(|q| rows[7 * q].3.whole()[AROUSAL]),
        [0, 1, 2, 3, 4, 5, 6].map(|w| quick(&|n| n % 7 == w))
    );
    const WHO: [&str; 7] = ["strings", "flute", "piano", "organ", "harp", "guitars", "choir"];
    for (who, name) in WHO.iter().enumerate() {
        let mine: Vec<_> = rows.iter().filter(|r| r.0 % PLAYERS == who).collect();
        println!("{:8} {:.0?}", name, [0, 1, 2].map(|k| mine.iter().map(|r| r.1[k]).sum::<f64>() / mine.len() as f64));
    }
    let far =
        |a: Resonance64, b: Resonance64| Side::ALL.iter().filter_map(|s| apart(a.side(*s), b.side(*s))).sum::<f64>();
    for odd in 0..2 {
        let mine: Vec<_> = rows.iter().filter(|r| r.0 / 7 % 2 == odd).collect();
        let n = mine.len() as f64;
        let found = mine.iter().filter(|r| mine.iter().all(|o| far(r.2, r.3) <= far(r.2, o.3))).count();
        let off: Vec<String> = (0..5)
            .map(|a| {
                let d: Vec<f64> =
                    mine.iter().flat_map(|r| Side::ALL.map(|s| f64::from(r.2.side(s)[a] - r.3.side(s)[a]))).collect();
                let m = d.iter().sum::<f64>() / d.len() as f64;
                format!(
                    "{} {m:+.1}±{:.1}",
                    AXES[a],
                    (d.iter().map(|v| (v - m).powi(2)).sum::<f64>() / d.len() as f64).sqrt()
                )
            })
            .collect();
        println!(
            "half {odd}: chord, home, both {:.0?}; itself {found} of {n}; {}",
            [0, 1, 2].map(|k| mine.iter().map(|r| r.1[k]).sum::<f64>() / n),
            off.join(", ")
        );
    }
    println!("every {EVERY} s");
}
