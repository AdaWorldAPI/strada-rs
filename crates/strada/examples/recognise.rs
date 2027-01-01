//! Can the state be told from the sound alone? Every state's piece is played by the chip
//! with some seeds and by the bows with others. A cochlea hears it, nothing else is
//! known but where home is. What it heard of the chip is the memory; the bows are asked.
//! `recognise seed [out-prefix]`
use strada::compose::{TONIC, compose};
use strada::ear::{Cochlea, PLACES, rates};
use strada::observe::Complex;
use strada::qualia::{STATES, State};
use strada::stage::{Mix, Stage};

/// Time in quarters of a bar's fourth, tones of the octave.
type Heard = Vec<[f64; 12]>;

fn play(s: &State, seed: u64, bow: bool) -> Vec<f32> {
    let tune = compose(s, seed);
    let mut stage = Stage::with_tune(&tune, seed);
    let on = [1.0, 0.75, 0.8];
    let (chip, bow) = if bow { ([0.0; 3], on) } else { (on, [0.0; 3]) };
    stage.target = Mix { chip, bow, room: 0.0, ..Mix::CHIP };
    let mut out = [[0.0; 2]; 48];
    (0..(tune.seconds() * 1000.0) as usize)
        .flat_map(|_| {
            stage.render(&mut out);
            out.map(|x| 0.5 * (x[0] + x[1]))
        })
        .collect()
}

/// The frequency at which each place turns, weighed by how strongly, over the octave.
fn hear(x: &[f32]) -> Heard {
    const STEP: usize = 24;
    let (mut ear, speed) = (Cochlea::default(), rates());
    let mut before = [Complex { re: 1.0, im: 0.0 }; PLACES];
    let slices = 16;
    let mut out = vec![[0.0; 12]; slices];
    // within the phrase, so that the progression is seen and not only its sum
    let bar = x.len() as f64 / 16.05;
    for (n, block) in x.as_chunks::<STEP>().0.iter().enumerate() {
        for s in block {
            ear.hear(f64::from(*s), speed);
        }
        let slice = ((n * STEP) as f64 / bar * 4.0) as usize % slices;
        for (i, b) in before.iter_mut().enumerate() {
            let z = ear.place(i);
            let turn = z.against(*b).angle().rem_euclid(core::f64::consts::TAU) / core::f64::consts::TAU;
            *b = z;
            let around = strada::ear::centre(i);
            let lap = 48_000.0 / STEP as f64;
            // the turn is known but for whole laps; the place tells which
            let hz = lap * (turn + (around / lap - turn).round());
            if hz > 120.0 && hz < 1400.0 {
                let step = 12.0 * (hz / TONIC).log2();
                let near = step.round();
                let weight = z.norm().sqrt() * (1.0 - 2.0 * (step - near).abs()).max(0.0);
                out[slice][(near as i32).rem_euclid(12) as usize] += weight;
            }
        }
    }
    for h in &mut out {
        let size = h.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
        h.iter_mut().for_each(|v| *v /= size);
    }
    out
}

fn alike(a: &Heard, b: &Heard) -> f64 {
    a.iter().zip(b).map(|(x, y)| x.iter().zip(y).map(|(p, q)| p * q).sum::<f64>()).sum::<f64>() / a.len() as f64
}

fn main() {
    let seed: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(7);
    let prefix = std::env::args().nth(2);
    let all: Vec<(Vec<Heard>, Vec<Heard>)> = std::thread::scope(|scope| {
        let jobs: Vec<_> = STATES
            .iter()
            .map(|s| {
                let prefix = prefix.clone();
                scope.spawn(move || {
                    let memory = [seed + 100].map(|seed| hear(&play(s, seed, false))).to_vec();
                    let asked = [seed]
                        .map(|seed| {
                            let x = play(s, seed, true);
                            if let Some(p) = &prefix {
                                let pcm: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
                                std::fs::write(format!("{p}-{}.f32", s.id), pcm).unwrap();
                            }
                            hear(&x)
                        })
                        .to_vec();
                    (memory, asked)
                })
            })
            .collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    if let Some(p) = &prefix {
        // what was heard, chip and bows, for comparing the two without names
        let flat = |h: &[Heard]| h[0].iter().flatten().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let both =
            all.iter().flat_map(|(m, _)| flat(m)).chain(all.iter().flat_map(|(_, a)| flat(a))).collect::<Vec<u8>>();
        std::fs::write(format!("{p}-heard-{seed}.f64"), both).unwrap();
    }
    let (mut right, mut mode, mut n) = (0, 0, 0);
    for (i, (_, asked)) in all.iter().enumerate() {
        let said: Vec<usize> = asked
            .iter()
            .map(|a| {
                let like = |k: usize| all[k].0.iter().map(|m| alike(a, m)).sum::<f64>();
                (0..STATES.len()).max_by(|x, y| like(*x).total_cmp(&like(*y))).unwrap()
            })
            .collect();
        for k in &said {
            n += 1;
            right += usize::from(*k == i);
            mode += usize::from(STATES[*k].mode == STATES[i].mode);
        }
        println!("{:28} heard as {}", STATES[i].id, said.iter().map(|k| STATES[*k].id).collect::<Vec<_>>().join(", "));
    }
    println!("state {right} of {n}, by chance {:.0}; mode {mode} of {n}", n as f64 / STATES.len() as f64);
}
