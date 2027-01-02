//! Every way a guitarist has with a string, one after another, and a solo:
//! `guitar out-prefix [seed [daring]]`.
use strada::guitar::{Guitars, Way};
use strada::{FRAME, band::Band, company::Voice, motion::Rng};

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("where to");
    let seed = args.next().map_or(1, |s| s.parse().expect("a number"));
    let daring = args.next().map_or(0.8, |s| s.parse().expect("0 to 1"));
    let save = |name: &str, x: &[f32]| {
        let rms = (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
        let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        println!("{name}: {:.1} dB, peak {peak:.2}", 20.0 * rms.log10());
        std::fs::write(format!("{out}{name}.f32"), x.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
    };
    for way in Way::ALL {
        let (mut g, mut rng, mut x) = (Guitars::new(), Rng::new(3), Vec::new());
        // a plain note first, as some of them need one
        for (key, way, ms) in [(57.0, Way::Pick, 500), (64.0, way, 2_000), (64.0, way, 300)] {
            for age in 0..ms {
                let (open, mut b) = (ms != 300, [[0.0; FRAME]; 2]);
                let v = Voice {
                    key,
                    open,
                    age: f64::from(age) + if open { 0.0 } else { 2e3 },
                    share: [1.0; 2],
                    way,
                    ..Voice::default()
                };
                g.play(&[v], [1.0; 2], &mut rng, &mut b);
                x.extend((0..FRAME).flat_map(|i| [b[0][i], b[1][i]]));
            }
        }
        save(&format!("{way:?}"), &x);
    }
    let begun = std::time::Instant::now();
    let (mut band, mut o, mut x) = (Band::new(seed), [[0.0f32; 2]; FRAME], Vec::new());
    band.solo(seed, daring);
    for _ in 0..34_000 {
        band.render(&mut o);
        x.extend(o.iter().flatten());
    }
    println!("{:.1} times real time", 34.0 / begun.elapsed().as_secs_f64());
    save("solo", &x);
}
