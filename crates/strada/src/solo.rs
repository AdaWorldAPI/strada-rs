//! A guitar solo nobody wrote.
//!
//! First come the places where it lands, a tone of the chord on the first beat of every bar, from
//! the last bar backwards. Then the way from one to the next is chosen: a long tone or a hundred
//! quick ones, as daring as it may be there. However wild a bar is, its last notes walk to
//! where the next one begins. Two other guitars keep time below.

use crate::band::{HOLD, empty};
use crate::guitar::Way;
use crate::impromptu::way_home;
use crate::motion::Rng;
use crate::score::Score;

const BARS: usize = 12;
const SPLIT: usize = 4;
const BAR: usize = 4 * SPLIT;
const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];

/// A score, and what is done for its notes: step, line, way. `daring` from 0 to 1.
pub fn compose(seed: u64, daring: f64) -> (Score, Vec<(usize, usize, Way)>) {
    let mut rng = Rng::new(seed ^ 0x6_0174);
    (0..8).for_each(|_| _ = rng.uniform());
    let daring = daring.clamp(0.0, 1.0);
    let home = 40 + 5 * (2.0 * rng.uniform()) as i32;
    let chords = way_home::<BARS>(&mut rng);
    // steps of the scale above the lead's home, and the key of one, in a bar
    let key = |d: i32, bar: usize| {
        let (o, s) = (d.div_euclid(7), d.rem_euclid(7));
        // the leading tone, where it leads
        home + 24 + 12 * o + MINOR[s as usize] + i32::from(s == 6 && chords[bar] == 4)
    };
    let fits = |d: i32, bar: usize| [0, 2, 4].contains(&(d - chords[bar] as i32).rem_euclid(7));
    // where each bar lands, from the last one back; the summit is two bars before the end
    let arch = |b: usize| 2.0 + 10.0 * (b as f64 / (BARS - 3) as f64).min(1.0) * (0.5 + 0.5 * daring);
    let mut lands = [7i32; BARS];
    for b in (0..BARS - 1).rev() {
        let want = (arch(b) + 3.0 * (rng.uniform() - 0.5)).round() as i32;
        let want = want.clamp(lands[b + 1] - 6, lands[b + 1] + 6);
        lands[b] = (0..4).flat_map(|k| [want + k, want - k]).find(|d| fits(*d, b)).unwrap_or(want);
    }
    let mut page = empty();
    let mut ways = Vec::new();
    let mut put = |line: usize, at: usize, long: usize, key: i32, way: Way| {
        page[line][at] = key.clamp(28, 91) as u8;
        page[line][at + 1..at + long].fill(HOLD);
        ways.push((at, line, way));
    };
    for b in 0..BARS {
        let (at, here) = (b * BAR, lands[b]);
        if b == BARS - 1 {
            // pushed up into it, and then it may stand
            put(0, at, BAR, key(here, b), Way::Bend);
            continue;
        }
        let to = lands[b + 1];
        let heat = daring * (0.35 + 0.65 * (b as f64 / (BARS - 3) as f64).min(1.0)) + 0.25 * (rng.uniform() - 0.5);
        // the walk into the next bar: three quavers that end beside where it lands
        let side = if here >= to { 1 } else { -1 };
        let mut walk = |from: usize, first: Way| {
            for (i, d) in [3, 2, 1].into_iter().enumerate() {
                let way = if i == 0 { first } else { Way::Hammer };
                put(0, at + from + 2 * i, 2, key(to + side * d, b), way);
            }
        };
        let long = BAR - 6;
        match (heat * 6.0).clamp(0.0, 5.0) as usize {
            0 => {
                walk(long, Way::Pick);
                put(0, at, long, key(here, b), if b % 2 == 0 { Way::Swell } else { Way::Bend });
            }
            1 => {
                walk(long, Way::Slide);
                put(0, at, 6, key(here, b), Way::Bend);
                put(0, at + 6, 4, key(here + 2, b), Way::Harmonic);
            }
            2 => {
                walk(long, Way::Pick);
                // up the scale and back, two with the pick and two without
                for i in 0..long {
                    let d = [0, 1, 2, 3, 4, 3, 2, 1, 2, 1][i % 10];
                    put(0, at + i, 1, key(here + d, b), if i % 4 < 2 { Way::Pick } else { Way::Hammer });
                }
            }
            3 => {
                walk(long, Way::Pinch);
                put(0, at, 6, key(here, b), Way::Pinch);
                put(0, at + 6, 4, key(here, b), Way::Tremolo);
            }
            4 => {
                walk(long, Way::Pick);
                // both hands on the neck: the chord, far apart
                for i in 0..long {
                    let d = if i == 0 { here } else { chords[b] as i32 + [0, 4, 9, 4, 2, 7][i % 6] };
                    put(0, at + i, 1, key(d, b), Way::Hammer);
                }
            }
            _ => {
                // over the edge, and back in time
                walk(long, Way::Tremolo);
                put(0, at, 5, key(here, b), Way::Pinch);
                put(0, at + 5, 3, key(here, b), Way::Dive);
                put(0, at + 8, 2, home, Way::Scrape);
            }
        }
    }
    // the others: root and fifth, short under the hand, open where the chord is new
    for (b, chord) in chords.iter().enumerate() {
        let root = home + [0, 2, 3, 5, 7, 8, 10][*chord] - if *chord > 4 { 12 } else { 0 };
        for (line, key) in [(1, root + 7), (2, root)] {
            if b == BARS - 1 {
                put(line, b * BAR, BAR, key, Way::Pick);
                continue;
            }
            put(line, b * BAR, 4, key, Way::Pick);
            for i in (4..BAR).step_by(2) {
                put(line, b * BAR + i, 2, key, if i == 14 { Way::Pick } else { Way::Mute });
            }
        }
    }
    let tempo = 84.0 + 28.0 * daring;
    (Score { page, steps: BARS * BAR, split: SPLIT, tempo }, ways)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FRAME;
    use crate::band::Band;

    #[test]
    fn however_daring_it_lands() {
        let mut calm = [0usize; 2];
        let mut seen = std::collections::HashSet::new();
        for seed in 0..60 {
            for (i, daring) in [0.0, 1.0].into_iter().enumerate() {
                let (s, ways) = compose(seed, daring);
                let keys: Vec<u8> = s.page[0][..s.steps].iter().copied().filter(|k| *k > HOLD).collect();
                let root = s.page[2][(BARS - 1) * BAR];
                // home is the root of the last chord, and it is reached from beside
                let [.., before, last] = keys[..] else { panic!() };
                assert!(
                    (last - root).is_multiple_of(12) && last.abs_diff(before) <= 2,
                    "{seed} {daring} {before} {last}"
                );
                // so is every bar
                for b in 1..BARS {
                    let walk = s.page[0][b * BAR - 2];
                    assert!(walk.abs_diff(s.page[0][b * BAR]) <= 3, "{seed} {daring} bar {b}");
                }
                // every note has its way, and every way a note
                let heads = (0..3).map(|l| s.page[l][..s.steps].iter().filter(|k| **k > HOLD).count()).sum::<usize>();
                assert_eq!(heads, ways.len());
                assert!(ways.iter().all(|w| s.page[w.1][w.0] > HOLD));
                calm[i] += keys.len();
                seen.insert(keys);
            }
        }
        assert!(calm[1] * 2 > calm[0] * 3 && seen.len() > 110, "{calm:?} {}", seen.len());
    }

    #[test]
    fn what_is_written_is_done() {
        let play = |way| {
            let mut b = Band::new(1);
            b.solo(4, 1.0);
            b.way(way);
            let (mut out, mut all) = ([[0.0f32; 2]; FRAME], Vec::new());
            for _ in 0..6_000 {
                b.render(&mut out);
                all.extend(out.iter().map(|o| f64::from(o[0])));
            }
            all
        };
        let (own, plain) = (play(None), play(Some(Way::Pick)));
        let rms = crate::observe::rms;
        assert!(own == play(None) && rms(&own) > 0.02);
        let d: Vec<f64> = own.iter().zip(&plain).map(|(a, b)| a - b).collect();
        assert!(rms(&d) > 0.5 * rms(&own), "{} {}", rms(&d), rms(&own));
    }
}
