//! A piece for the choir that nobody wrote: a number and a mood in, a score out, or the sound
//! with what the lips of the first singer do.
//!
//! It is composed from its end. The last two chords are a cadence, and every chord before them is one
//! from which the next can be reached, so the whole piece is on its way home from the
//! first bar. Three voices hold the chords and move as little as they can; the first is free over
//! them and begins its second half with what it sang in the first.

use crate::band::{Band, LINES};
use crate::motion::Rng;
use crate::score::{Note, Score, deal};
use crate::{FRAME, RATE};

/// What somebody's face says, or anybody else: both from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    /// Glad rather than sad: major, and wider.
    pub glad: f64,
    /// Awake rather than calm: faster, higher and louder.
    pub awake: f64,
}

/// Bars of a piece, steps in a beat.
const BARS: usize = 8;
const SPLIT: usize = 4;

/// Chords from which each step of the scale can be reached, the likeliest first.
const BEFORE: [&[usize]; 7] = [&[4, 3, 6], &[5, 3, 0], &[5, 0], &[0, 5, 2], &[1, 3, 5, 0], &[4, 2, 0], &[3, 0]];

/// A chord for every bar, as steps of the scale, found from the end to the beginning.
pub(crate) fn way_home(rng: &mut Rng, bars: usize) -> Vec<usize> {
    let mut chords = vec![0usize; bars];
    chords[bars - 2] = 4;
    for b in (1..bars.saturating_sub(2)).rev() {
        let from = BEFORE[chords[b + 1]];
        // the first is the likeliest, and nobody stays where they are
        let pick = (rng.uniform().powf(1.4) * from.len() as f64) as usize;
        chords[b] = from[pick.min(from.len() - 1)];
    }
    chords
}

/// A score from a number and a mood.
pub fn compose(seed: u64, mood: Mood) -> Score {
    let mut rng = Rng::new(seed ^ 0x51_46);
    // the first draws of near seeds are near
    (0..8).for_each(|_| _ = rng.uniform());
    let (glad, awake) = (mood.glad.clamp(0.0, 1.0), mood.awake.clamp(0.0, 1.0));
    let minor = glad < 0.45;
    let scale = if minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] };
    let home = 53 + (4.0 * awake) as i32 + (3.0 * rng.uniform()) as i32;
    let tone = |d: i32| home + 12 * d.div_euclid(7) + scale[d.rem_euclid(7) as usize];
    let chords = way_home(&mut rng, BARS);
    let tones = |b: usize| -> [i32; 3] {
        core::array::from_fn(|k| {
            let t = tone((chords[b] + 2 * k) as i32).rem_euclid(12);
            // the leading tone is raised in minor, or the cadence would not want to go home
            if minor && chords[b] == 4 && k == 1 { (t + 1) % 12 } else { t }
        })
    };
    let mut notes = Vec::new();
    let mut put = |from: usize, long: usize, key: i32| notes.push(Note { from, long, key: key.clamp(36, 84) as u8 });
    let bar = 4 * SPLIT;
    let (mut alto, mut tenor, mut bass, mut first) = (home + 7, home, home - 12, home + 12);
    let mut motif: Vec<(usize, usize, i32)> = Vec::new();
    for b in 0..BARS {
        let c = tones(b);
        let (at, last) = (b * bar, b == BARS - 1);
        let long = if last { bar } else { bar - usize::from(b == BARS / 2 - 1) * SPLIT };
        let near = |was: i32, low: i32, high: i32, not: &[i32], of: &[i32]| -> i32 {
            (low..=high)
                .filter(|k| of.contains(&k.rem_euclid(12)))
                .min_by_key(|k| ((k - was).abs() + 24 * i32::from(not.contains(&k.rem_euclid(12))), *k))
                .unwrap_or(was)
        };
        // third and fifth are shared between the two in the middle: without a third nobody could say
        // whether it is glad
        bass = near(bass, 38, 55, &[], &c[..1]);
        tenor = near(tenor, (bass + 4).max(47), 64, &[c[0]], &c);
        alto = near(alto, tenor + 2, 72, &[c[0], tenor.rem_euclid(12)], &c);
        put(at, long, bass);
        put(at, long, tenor);
        put(at, long, alto);
        if last {
            put(at, long, near(first - 1, alto + 2, 81, &[c[2]], &c[..1]));
            continue;
        }
        // lengths in beats; who is awake moves more
        const WAYS: [&[usize]; 6] = [&[3, 1], &[2, 2], &[2, 1, 1], &[1, 1, 2], &[1, 1, 1, 1], &[1, 2, 1]];
        let second = b >= BARS / 2;
        let again = second && b < BARS / 2 + 2;
        let way: Vec<(usize, usize)> = if again {
            motif.iter().filter(|m| m.0 == b - BARS / 2).map(|m| (m.1, m.1)).collect()
        } else {
            let pick = ((0.55 * rng.uniform() + 0.45 * awake) * WAYS.len() as f64) as usize;
            WAYS[pick.min(WAYS.len() - 1)].iter().map(|l| (*l, *l)).collect()
        };
        let moves: Vec<i32> = motif.iter().filter(|m| m.0 + BARS / 2 == b).map(|m| m.2).collect();
        // up to a summit two bars before the end, and down from there
        let arch = [0, 2, 4, 2, 2, 5, 3, 0][b] + (5.0 * awake) as i32;
        let (mut beat, count) = (0, way.len());
        for (i, (l, _)) in way.into_iter().enumerate() {
            let strong = beat % 2 == 0;
            let of: Vec<i32> = if strong { c.to_vec() } else { (0..7).map(|d| tone(d).rem_euclid(12)).collect() };
            let to = match moves.get(i) {
                Some(m) => first + m,
                None => first + ((home + 12 + arch - first).signum() * (1 + (2.0 * rng.uniform()) as i32)),
            };
            let was = first;
            first = near(to, (alto + 2).max(home + 5), (home + 24).min(81), &[], &of);
            if first == was && i > 0 {
                first = near(was - 2, (alto + 2).max(home + 5), (home + 24).min(81), &[was.rem_euclid(12)], &of);
            }
            if !second {
                motif.push((b, l, first - was));
            }
            // everybody breathes in the middle
            let breath = usize::from(b == BARS / 2 - 1 && i + 1 == count) * (SPLIT / 2);
            put(at + beat * SPLIT, (l * SPLIT - breath).max(1), first);
            beat += l;
        }
    }
    deal(notes, SPLIT, 58.0 + 34.0 * awake)
}

/// A piece as it sounds.
#[derive(Clone, Debug)]
pub struct Sung {
    /// Samples a second.
    pub rate: u32,
    /// One channel.
    pub sound: Vec<i16>,
    /// For the lips of the first singer: from which millisecond on, and how far the jaw is open, the
    /// lips pursed and drawn wide, each 0 to 1. There is a new entry when one changes by 0.02.
    pub lips: Vec<[f32; 4]>,
}

/// Compose and sing a piece. The same number and mood are the same piece, sample for sample.
pub fn sing(seed: u64, mood: Mood) -> Sung {
    const LESS: usize = 2;
    let mut band = Band::new(seed);
    band.impromptu(seed, mood);
    let ([from, to, _], [tempo, _]) = (band.round(), band.pace());
    let notes = (to - from) as f64 * 60.0 / (tempo * band.split() as f64);
    let all = ((notes * 1.08 + 3.2) * 1000.0) as usize;
    let mut out = [[0.0f32; 2]; FRAME];
    let (mut sound, mut lips) = (Vec::with_capacity(all * FRAME / LESS), vec![[0.0f32; 4]]);
    // half the samples are enough for a voice; the ones left out are smoothed away first
    let mut past = [0.0f32; 7];
    const SOFT: [f32; 7] = [-0.032, 0.0, 0.282, 0.5, 0.282, 0.0, -0.032];
    for ms in 0..all {
        band.render(&mut out);
        for (i, o) in out.iter().enumerate() {
            past.rotate_left(1);
            past[6] = 0.5 * (o[0] + o[1]);
            if i % LESS == 1 {
                let y: f32 = past.iter().zip(SOFT).map(|(x, g)| x * g).sum();
                // the end is faded, in case the room is not silent yet
                let fade = ((all - ms) as f32 / 400.0).min(1.0);
                sound.push((y * fade * 1.25 * 32_767.0).clamp(-32_767.0, 32_767.0) as i16);
            }
        }
        if ms % 10 == 0 {
            let (m, _) = band.sings();
            let now = [m.jaw, m.pursed, m.wide].map(|v| (v * 1000.0).round() as f32 / 1000.0);
            let was = lips.last().copied().unwrap_or_default();
            if now.iter().zip(&was[1..]).any(|(a, b)| (a - b).abs() > 0.02) {
                lips.push([ms as f32, now[0], now[1], now[2]]);
            }
        }
    }
    lips.push([(all - 1) as f32, 0.0, 0.0, 0.0]);
    Sung { rate: RATE as u32 / LESS as u32, sound, lips }
}

const _: () = assert!(LINES >= 4);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::band::HOLD;
    use crate::reason::think;

    const GLAD: Mood = Mood { glad: 0.9, awake: 0.6 };
    const SAD: Mood = Mood { glad: 0.1, awake: 0.2 };

    #[test]
    fn every_piece_comes_home_and_no_two_are_alike() {
        let mut seen = std::collections::HashSet::new();
        for seed in 0..60 {
            for mood in [GLAD, SAD] {
                let s = compose(seed, mood);
                assert_eq!(s.steps, BARS * 4 * SPLIT);
                let r = think(&s);
                // on the first beat of each bar the melody has a tone of the chord, later it may pass through
                let (end, before) = (r.beats.last().unwrap(), r.beats[r.beats.len() - 8]);
                let (c, d) = (end.chord.unwrap(), before.chord.unwrap());
                // V, or the chord on its leading tone, which wants the same
                assert!([7, 11].contains(&((d.root + 12 - c.root) % 12)), "seed {seed} {mood:?}");
                assert_eq!(c.dark(), mood == SAD, "seed {seed}");
                // four voices, the first above and the last below all others
                for step in (0..s.steps).step_by(4 * SPLIT) {
                    let keys: Vec<u8> = (0..LINES).map(|l| s.page[l][step]).filter(|k| *k > HOLD).collect();
                    let inner = keys.get(1..3).unwrap_or_default();
                    assert!(
                        keys.len() == 4 && inner.iter().all(|k| *k < keys[0] && *k > keys[3]),
                        "seed {seed} step {step} {keys:?}"
                    );
                }
                seen.insert(s.page[0][..s.steps].to_vec());
            }
        }
        assert!(seen.len() > 110, "{}", seen.len());
    }

    #[test]
    fn a_face_can_sing_along() {
        let a = sing(7, GLAD);
        let b = sing(7, GLAD);
        assert!(a.sound == b.sound && a.lips == b.lips && a.rate == 24_000);
        let loud = |from: f32, to: f32| {
            let x = &a.sound[(from * 24.0) as usize..(to * 24.0) as usize];
            (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
        };
        assert!(a.lips.is_sorted_by(|a, b| a[0] < b[0]) && a.lips.len() > 60);
        assert!(a.lips.iter().all(|l| l[1..].iter().all(|v| (0.0..=1.0).contains(v))));
        // not cut off anywhere, loud enough, and silent at the end with the mouth closed
        assert!(a.sound.iter().all(|v| v.unsigned_abs() < 32_000));
        let all = a.sound.len() as f32 / 24.0;
        assert!(loud(2_000.0, all - 6_000.0) > 1_200.0, "{}", loud(2_000.0, all - 6_000.0));
        assert!(loud(all - 60.0, all) < 60.0 && a.lips.last().unwrap()[1..] == [0.0; 3]);
    }
}
