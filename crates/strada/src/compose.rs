//! A small piece out of a musical state: its progression, its motions, its tone that
//! is not let go.
//!
//! Sixteen bars in four phrases. The first says the state's motion, the second says it
//! again higher, the third stays on the tone the state holds, the fourth comes home or
//! does not. The bass has the roots, the middle the tone that tells the chord's shape.
//!
//! Every tone is a pure ratio to the tonic. Most chords then stand without a beat. A
//! few do not: in Dorian the second step and the sixth are a comma short of a fifth,
//! and that comma stays in the sound.
//!
//! The tempo is the archive's own rule, `60 + 70 * arousal`. So is the choice of strokes.

use crate::motion::Rng;
use crate::qualia::{Axis, Shape, State};
use crate::sid::Clock;
use crate::tune::{Instrument, Line, SAW, Tune};

/// Ratios of the twelve steps to the tonic.
pub const PURE: [f64; 12] = [
    1.0,
    16.0 / 15.0,
    9.0 / 8.0,
    6.0 / 5.0,
    5.0 / 4.0,
    4.0 / 3.0,
    45.0 / 32.0,
    3.0 / 2.0,
    8.0 / 5.0,
    5.0 / 3.0,
    9.0 / 5.0,
    15.0 / 8.0,
];
/// The tonic: D4, an open string.
pub const TONIC: f64 = 293.66;

/// A step above the tonic as a frequency.
pub fn pure(step: i32) -> f64 {
    TONIC * 2f64.powi(step.div_euclid(12)) * PURE[step.rem_euclid(12) as usize]
}

fn inside(shape: Shape) -> [i32; 2] {
    match shape {
        Shape::Minor => [3, 7],
        Shape::Major => [4, 7],
        Shape::Held => [5, 7],
        Shape::Open => [7, 12],
    }
}

/// The steps of the melody with their lengths in quarter bars, and a slur for each.
fn melody(s: &State, rng: &mut Rng) -> Vec<(i32, i32, bool)> {
    let mut out: Vec<(i32, i32, bool)> = Vec::new();
    let quick = s.stands(Axis::Arousal) > 0.8;
    for phrase in 0..4 {
        let mut left = 16;
        if phrase == 2 && !s.held.is_empty() {
            // the tone it does not let go, with one look away from it
            let held = s.held[(rng.uniform() * s.held.len() as f64) as usize % s.held.len()];
            out.extend([(held, 8, false), (raised(s, held, 1), 1, true), (held, 7, true)]);
            continue;
        }
        let mut turn = 0;
        while left > 0 && !s.motions.is_empty() {
            let m = s.motions[((rng.uniform() * s.motions.len() as f64) as usize + turn) % s.motions.len()];
            // higher the second time, as far as the mode allows
            let up = if phrase == 1 { lifted(s, m, turn) } else { m.to_vec() };
            for (i, t) in up.iter().enumerate() {
                let last = i + 1 == up.len();
                let long = match (quick, last) {
                    (true, false) => 1,
                    (true, true) => 2,
                    (false, false) => 2,
                    (false, true) => 4,
                };
                let n = long.min(left);
                if n > 0 {
                    out.push((*t, n, i > 0 && !quick));
                }
                left -= n;
            }
            turn += 1;
        }
        if s.motions.is_empty() {
            out.push((if phrase % 2 == 0 { 7 } else { 12 }, 16, false));
        }
        if phrase == 3 {
            // the end: home, or the tone it holds, or the fifth
            let to = if s.closes { 0 } else { s.held.first().copied().unwrap_or(7) };
            let mut take = 8;
            while take > 0 {
                let Some((t, n, l)) = out.pop() else { break };
                if n > take {
                    out.push((t, n - take, l));
                }
                take -= n.min(take);
            }
            out.push((to, 8, false));
        }
    }
    out
}

/// A tone so many steps of the mode higher.
fn raised(s: &State, t: i32, by: usize) -> i32 {
    let at = s.mode.iter().rposition(|x| *x <= t.rem_euclid(12)).unwrap_or(0) + by;
    12 * (t.div_euclid(12) + (at / s.mode.len()) as i32) + s.mode[at % s.mode.len()]
}

/// A motion some steps of the mode higher.
fn lifted(s: &State, m: &[i32], turn: usize) -> Vec<i32> {
    let by = [2, 3, 4][turn % 3];
    m.iter().map(|t| raised(s, *t, by)).collect()
}

/// The piece. The seed chooses among the motions; the harmony stays.
pub fn compose(s: &State, seed: u64) -> Tune {
    let mut rng = Rng::new(seed ^ 0xC0);
    let clock = Clock::Pal;
    let rate = clock.hz() / clock.frame() as f64;
    // four quarters to a bar
    let quarter = (60.0 / (60.0 + 70.0 * s.axis(Axis::Arousal)) * rate).round() as i32;
    let loud = (9.0 + 1.5 * s.stands(Axis::Arousal)).round().clamp(5.0, 13.0) as u8;
    let depth = 15.0 + 5.0 * s.stands(Axis::Desire);
    // the archive's strokes: detached where much tension meets arousal, else bound
    let driven = s.axis(Axis::Arousal) > 0.6 && s.axis(Axis::Tension) > 0.6;
    let high: Vec<(f64, i32, u8)> = melody(s, &mut rng)
        .iter()
        .map(|&(t, n, slur)| (pure(t + 12), if slur && !driven { -n * quarter } else { n * quarter }, loud))
        .collect();
    let bars = |f: &dyn Fn(usize, i32, Shape) -> Vec<(f64, i32, u8)>| -> Vec<(f64, i32, u8)> {
        (0..16)
            .flat_map(|b| {
                let (root, shape) = s.chords[b % s.chords.len()];
                f(b, root, shape)
            })
            .collect()
    };
    let soft = loud.saturating_sub(2);
    let middle = bars(&|_, root, shape| {
        let [tell, fifth] = inside(shape);
        vec![(pure(root + tell), 2 * quarter, soft), (pure(root + fifth), -2 * quarter, soft)]
    });
    // roots on the G string where they lie there, else an octave higher
    let low = bars(&|_, root, _| {
        let f = pure(root - 12);
        vec![(if f < 196.0 { 2.0 * f } else { f }, 4 * quarter, soft)]
    });
    let sound = Instrument { ad: if driven { 0x19 } else { 0x4A }, vibrato: [depth, 5.6, 0.25], ..SAW };
    let under = Instrument { ad: 0x5A, vibrato: [0.0; 3], ..SAW };
    let frames = 10 + 64 * quarter as u32 + 60;
    Tune::compile(
        clock,
        &[Line::new(0, sound, 10, &high), Line::new(1, under, 10, &middle), Line::new(2, under, 10, &low)],
        &[(0, 13)],
        frames,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qualia::STATES;
    use crate::sid::Registers;

    /// The steps above the tonic each voice has at the middle of every quarter.
    fn read(s: &State, seed: u64) -> Vec<[i32; 3]> {
        let t = compose(s, seed);
        let quarter = (t.frames - 70) / 64;
        let mut regs = Registers::default();
        let mut next = t.writes.iter().peekable();
        (0..64)
            .map(|q| {
                let at = u64::from(10 + q * quarter + 5) * t.clock.frame();
                while let Some(w) = next.next_if(|w| w.cycle < at) {
                    regs.store(w.reg, w.value);
                }
                [0, 1, 2].map(|v| (12.0 * (t.clock.pitch(regs.word(v)) / TONIC).log2()).round() as i32)
            })
            .collect()
    }

    #[test]
    fn every_state_plays_its_progression_in_its_mode() {
        for s in &STATES {
            let all = read(s, 7);
            for (q, [high, _, low]) in all.iter().enumerate() {
                let (root, _) = s.chords[q / 4 % s.chords.len()];
                assert_eq!((low - root).rem_euclid(12), 0, "{} quarter {q}", s.id);
                let friction = s.motions.iter().any(|m| m.iter().any(|t| (t - high).rem_euclid(12) == 0));
                assert!(s.mode.contains(&high.rem_euclid(12)) || friction, "{} quarter {q}: {high}", s.id);
            }
            // the last tone is home only where the state may close
            assert_eq!(all[63][0].rem_euclid(12) == 0, s.closes || s.held.first() == Some(&0), "{}", s.id);
        }
    }

    #[test]
    fn the_comma_stands_in_the_second_chord_of_dorian() {
        // e to b: 40/27 and not 3/2
        let fifth = pure(9) / pure(2);
        let comma = 1200.0 * (1.5 / fifth).log2();
        assert!((comma - 21.506).abs() < 0.01, "{comma}");
        // while the home chord and the fourth stand pure
        assert!((pure(7) / pure(0) - 1.5).abs() < 1e-12 && (pure(12) / pure(5) - 1.5).abs() < 1e-12);
    }

    #[test]
    fn a_seed_changes_the_line_and_not_the_harmony() {
        let s = &STATES[2];
        let (a, b) = (read(s, 1), read(s, 2));
        assert!(a.iter().zip(&b).all(|(x, y)| x[1..] == y[1..]));
        assert!(a.iter().zip(&b).any(|(x, y)| x[0] != y[0]));
    }
}
