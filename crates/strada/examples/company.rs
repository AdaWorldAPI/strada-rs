//! The three newcomers alone, as files: `company out-prefix`.
use strada::{FRAME, company::*, guitar::Guitars, motion::Rng};

fn main() {
    let out = std::env::args().nth(1).expect("where to");
    let chords: [[f64; 8]; 4] = [
        [74.0, 69.0, 65.0, 62.0, 57.0, 53.0, 50.0, 38.0],
        [74.0, 70.0, 67.0, 62.0, 58.0, 55.0, 50.0, 43.0],
        [76.0, 73.0, 67.0, 64.0, 57.0, 55.0, 52.0, 45.0],
        [77.0, 74.0, 69.0, 65.0, 57.0, 53.0, 50.0, 38.0],
    ];
    for who in ["harp", "guitars", "choir"] {
        let mut rng = Rng::new(3);
        let (mut harp, mut guitars, mut choir) = (Harp::new(), Guitars::new(), Choir::new(&mut rng));
        harp.pedals(2, true);
        let begun = std::time::Instant::now();
        let (mut pcm, mut peak, mut sum) = (Vec::new(), 0.0f32, 0.0f64);
        for ms in 0..12_000usize {
            let (n, age) = (ms / 2500, (ms % 2500) as f64);
            let voices: [Voice; 8] = core::array::from_fn(|l| Voice {
                key: chords[n.min(3)][l],
                open: n < 4 && age < 2420.0,
                age,
                share: [1.0; 2],
                soon: (n < 3 && age > 2200.0).then_some(2500.0 - age),
                word: [n + 1, n + 2],
                ..Voice::default()
            });
            let mut b = [[0.0; FRAME]; 2];
            match who {
                "harp" => {
                    if n < 4 && age == 0.0 {
                        (0..8).for_each(|l| harp.pluck(chords[n][7 - l], 0.8, 22 * l as u32));
                    }
                    // a sweep that ends on the next chord
                    if n == 2 && (1600..2500).contains(&(age as usize)) && ms % 30 == 0 {
                        harp.brush(8 + (age as usize - 1600) / 30, 0.45);
                    }
                    harp.play([1.0; 2], |_| 1.0, &mut b);
                }
                "guitars" => guitars.play(&voices, [1.0; 2], &mut rng, &mut b),
                _ => choir.sing(&voices, None, 0.7, [1.0; 2], &mut b),
            }
            for i in 0..FRAME {
                for side in &b {
                    (peak, sum) = (peak.max(side[i].abs()), sum + f64::from(side[i]).powi(2));
                    pcm.extend(side[i].to_le_bytes());
                }
            }
        }
        let rms = (sum / (pcm.len() / 4) as f64).sqrt();
        println!(
            "{who}: {:.1} times real time, peak {peak:.2}, {:.1} dB",
            12.0 / begun.elapsed().as_secs_f64(),
            20.0 * rms.log10()
        );
        std::fs::write(format!("{out}{who}.f32"), pcm).unwrap();
    }
}
