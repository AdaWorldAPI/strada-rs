//! Music that is heard and not read: from a recording, or from somebody who hums, to chords above a
//! home, and from there to what they say, see [`crate::resonance`].
//!
//! Three looks a second are enough to see which tones there are. What a chord would sound like with its
//! overtones is compared with them, and the path through chords and homes is the likeliest one over the whole
//! of it, so that what comes later explains what was before.

use crate::resonance::{AROUSAL, CHORDS, Chord, NONE, Resonance64, Side, step, unbuild};
use core::f64::consts::{PI, TAU};
use ndarray::hpc::fft::fft_f64;

const RATE: f64 = 12_000.0;
const SIZE: usize = 4096;
const HOP: usize = 1200;
/// Looks that are put together, 0.4 s.
const TOGETHER: usize = 4;
/// Seconds from one chord to the next place where there may be another.
pub const EVERY: f64 = (HOP * TOGETHER) as f64 / RATE;

// What it costs to hear something that is unusual, to be far from home by its tones, to go to another chord and, for
// every step on the way, to have another bass, to have another home, and not to end at home. Found with songs whose
// chords were known, and measured with others, see `examples/ears.rs`.
const STRANGE: f64 = 0.5;
const ABROAD: f64 = 0.2;
const CHANGE: f64 = 0.10;
const FAR: f64 = 0.05;
const BASS: f64 = 0.25;
const MOVING: f64 = 10.0;
const ENDS: f64 = 3.0;
/// Up to here it is one line, and its chords are only guessed.
pub const ALONE: f64 = -0.09;
/// Places to either side that say where home is, 16 s.
const WIDE: usize = 40;

/// What was heard.
#[derive(Clone, Debug, Default)]
pub struct Hearing {
    /// For every 0.4 s the chord and the home it is above, in semitones above C, if there was a sound.
    pub chords: Vec<Option<(Chord, usize)>>,
    /// Tones that begin in a second, over the same times.
    pub begins: Vec<f64>,
    /// How much better chords go with it than single tones do. Below [`ALONE`] it is one line.
    pub chordal: f64,
}

/// How much one is used to a chord, as a price for hearing it. Without this one would be at home everywhere.
fn strange(c: Chord) -> f64 {
    match c.name {
        "I" | "i" => 0.0,
        "V" => 0.05,
        "IV" | "iv" => 0.10,
        "vi" | "ii" | "♭VI" | "♭VII" | "♭III" => 0.20,
        "v" | "iii" | "vii°" | "ii°" | "Vsus" | "Isus" | "IVsus" => 0.28,
        _ => 0.40,
    }
}

/// How well twelve tones go with a key, after Temperley.
fn key(tones: &[f64; 12], home: usize, minor: bool) -> f64 {
    const MAJOR: [f64; 12] = [5.0, 2.0, 3.5, 2.0, 4.5, 4.0, 2.0, 4.5, 2.0, 3.5, 1.5, 4.0];
    const MINOR: [f64; 12] = [5.0, 2.0, 3.5, 4.5, 2.0, 4.0, 2.0, 4.5, 3.5, 2.0, 1.5, 4.0];
    let p = if minor { MINOR } else { MAJOR };
    alike(tones, &core::array::from_fn(|t| p[(t + 12 - home) % 12]))
}

/// Correlation.
fn alike(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let (ma, mb) = (a.iter().sum::<f64>() / 12.0, b.iter().sum::<f64>() / 12.0);
    let (mut ab, mut aa, mut bb) = (0.0, 1e-12, 1e-12);
    for (a, b) in a.iter().zip(b) {
        (ab, aa, bb) = (ab + (a - ma) * (b - mb), aa + (a - ma).powi(2), bb + (b - mb).powi(2));
    }
    ab / (aa * bb).sqrt()
}

/// The strongest partials of a look: key with its fraction, and strength.
fn partials(x: &[f64], buf: &mut [f64]) -> Vec<(f64, f64)> {
    for (i, b) in buf.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let w = 0.5 - 0.5 * (TAU * (i as f64 + 0.5) / SIZE as f64).cos();
        (b[0], b[1]) = (x.get(i).copied().unwrap_or(0.0) * w, 0.0);
    }
    fft_f64(buf, SIZE);
    let a: Vec<f64> = buf.as_chunks::<2>().0.iter().take(SIZE / 2).map(|b| b[0].hypot(b[1])).collect();
    let bin = |hz: f64| (hz * SIZE as f64 / RATE) as usize;
    let top = a.iter().copied().fold(0.0, f64::max);
    (bin(60.0)..bin(2200.0))
        .filter(|k| a[*k] > 0.01 * top && a[*k] > a[k - 1] && a[*k] >= a[k + 1])
        .map(|k| {
            let (l, m, r) = (a[k - 1].max(1e-12).ln(), a[k].max(1e-12).ln(), a[k + 1].max(1e-12).ln());
            let at = k as f64 + 0.5 * (l - r) / (l - 2.0 * m + r).min(-1e-9);
            // what is loud counts more, but not as much more as it is
            (69.0 + 12.0 * (at * RATE / SIZE as f64 / 440.0).log2(), a[k].sqrt())
        })
        .collect()
}

/// Seconds at which a tone begins. Where there is more than there was 60 ms before, half a tone to either side
/// included, so that a vibrato does not count.
fn beginnings(x: &[f64]) -> Vec<f64> {
    const SHORT: usize = 1024;
    const STEP: usize = 240;
    const BACK: usize = 3;
    let mut buf = vec![0.0; 2 * SHORT];
    let usual = (x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64).sqrt().max(1e-9);
    // 100 to 3000 Hz
    let (low, high) = (8, 256);
    let mut looks: Vec<Vec<f64>> = vec![];
    for w in x.windows(SHORT).step_by(STEP) {
        for (i, b) in buf.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            (b[0], b[1]) = (w[i] * (0.5 - 0.5 * (TAU * (i as f64 + 0.5) / SHORT as f64).cos()), 0.0);
        }
        fft_f64(&mut buf, SHORT);
        let to = 300.0 / (usual * SHORT as f64);
        looks.push(buf.as_chunks::<2>().0.iter().take(high + 2).map(|b| (1.0 + to * b[0].hypot(b[1])).ln()).collect());
    }
    let more: Vec<f64> = (0..looks.len())
        .map(|i| {
            let Some(before) = i.checked_sub(BACK).map(|b| &looks[b]) else { return 0.0 };
            let mut all: Vec<f64> = (low..high)
                .map(|k| {
                    let was = before[k - 2..=k + 2].iter().copied().fold(0.0, f64::max);
                    (looks[i][k] - was).max(0.0)
                })
                .collect();
            // a tone is a few places and not all of them
            all.sort_by(|a, b| b.total_cmp(a));
            all[..12].iter().sum::<f64>() / 12.0
        })
        .collect();
    let mut out: Vec<f64> = vec![];
    for (i, m) in more.iter().enumerate() {
        let near = &more[i.saturating_sub(4)..(i + 5).min(more.len())];
        let wide = &more[i.saturating_sub(40)..(i + 41).min(more.len())];
        let mean = wide.iter().sum::<f64>() / wide.len() as f64;
        let t = (i * STEP + SHORT / 2) as f64 / RATE;
        if near.iter().all(|n| n <= m) && *m > 0.2 + 1.2 * mean && out.last().is_none_or(|l| t - l > 0.09) {
            out.push(t);
        }
    }
    out
}

/// Hear one channel at `rate`.
pub fn hear(pcm: &[i16], rate: u32) -> Hearing {
    let x = crate::voice::at(pcm, rate, RATE as u32);
    let looks = x.len() / HOP;
    let mut buf = vec![0.0; 2 * SIZE];
    let half = SIZE / 2;
    let around: Vec<f64> = core::iter::repeat_n(0.0, half).chain(x.iter().copied()).collect();
    let all: Vec<Vec<(f64, f64)>> = (0..looks).map(|i| partials(&around[i * HOP + HOP / 2..], &mut buf)).collect();
    let loud: Vec<f64> =
        x.chunks(HOP).take(looks).map(|c| (c.iter().map(|v| v * v).sum::<f64>() / HOP as f64).sqrt()).collect();
    let usual = (loud.iter().map(|l| l * l).sum::<f64>() / looks.max(1) as f64).sqrt();
    // not everybody is tuned to 440 Hz, and who hums is tuned to nothing
    let (s, c) = all.iter().flatten().fold((0.0, 0.0), |(s, c), (k, a)| {
        let (sin, cos) = (TAU * k).sin_cos();
        (s + a * sin, c + a * cos)
    });
    let off = f64::atan2(s, c) / TAU;
    let places = looks / TOGETHER;
    let mut tones = vec![[0.0f64; 12]; places];
    let mut deep = vec![[0.0f64; 12]; places];
    let mut begins = vec![0.0; places];
    for t in beginnings(&x) {
        if let Some(b) = begins.get_mut((t / EVERY) as usize) {
            *b += 1.0 / EVERY;
        }
    }
    for (i, look) in all.iter().enumerate().take(places * TOGETHER) {
        let p = i / TOGETHER;
        for (k, a) in look {
            let near = (k - off).round();
            // beside a tone is no tone
            let sure = (1.0 - 2.0 * (k - off - near).abs()).max(0.0);
            let pc = near.rem_euclid(12.0) as usize;
            tones[p][pc] += a * sure;
            if *k < 52.0 {
                deep[p][pc] += a * sure;
            }
        }
    }
    let quiet = |p: usize| loud[p * TOGETHER..(p + 1) * TOGETHER].iter().all(|l| *l < 0.05 * usual) || usual < 1e-5;
    // what is to either side says where home is
    let wide: Vec<[f64; 12]> = (0..places)
        .map(|p| {
            let mut all = [0.0; 12];
            for (q, t) in tones.iter().enumerate().take((p + WIDE).min(places)).skip(p.saturating_sub(WIDE - 1)) {
                let whole = t.iter().sum::<f64>().max(1e-9);
                let w = 0.5 + 0.5 * (PI * (q as f64 - p as f64) / WIDE as f64).cos();
                all.iter_mut().zip(t).for_each(|(a, t)| *a += w * t / whole);
            }
            all
        })
        .collect();
    // a tone brings its fifth and its third with it
    let sounds = |root: usize, c: Chord| -> [f64; 12] {
        let mut out = [0.0; 12];
        for (t, w) in c.shape.iter().zip([1.0, 0.95, 0.8]) {
            let pc = (root as i32 + t) as usize % 12;
            for (up, much) in [(0, 1.0), (7, 0.22), (4, 0.10)] {
                out[(pc + up) % 12] += w * much;
            }
        }
        out
    };
    // where it ends is home, more than anywhere else
    let ends: Vec<usize> = (0..places).rev().filter(|p| !quiet(*p)).take(4).collect();
    let states = 12 * CHORDS.len();
    let mut costs: Vec<Vec<f64>> = Vec::with_capacity(places);
    let mut from: Vec<Vec<usize>> = Vec::with_capacity(places);
    let go: Vec<Vec<f64>> = CHORDS
        .iter()
        .map(|a| CHORDS.iter().map(|b| if a == b { 0.0 } else { CHANGE + FAR * step(*a, *b) }).collect())
        .collect();
    for p in 0..places {
        let fits: Vec<f64> = (0..states)
            .map(|s| {
                let (home, c) = (s / CHORDS.len(), CHORDS[s % CHORDS.len()]);
                if quiet(p) {
                    return 0.0;
                }
                let root = (home as i32 + c.root) as usize % 12;
                let low = deep[p].iter().sum::<f64>();
                let bass = if low > 0.0 { deep[p][root] / low } else { 0.0 };
                let at_home = key(&wide[p], home, false).max(key(&wide[p], home, true));
                1.0 - alike(&tones[p], &sounds(root, c)) - BASS * bass - ABROAD * at_home
                    + STRANGE * strange(c)
                    + if ends.contains(&p) && !matches!(c.name, "I" | "i") { ENDS } else { 0.0 }
            })
            .collect();
        let (cost, back) = match costs.last() {
            None => (fits, vec![0; states]),
            Some(before) => {
                // the best of each home once, as another home is far from everywhere
                let best = (0..states).min_by(|a, b| before[*a].total_cmp(&before[*b])).unwrap_or(0);
                let mut cost = vec![0.0; states];
                let mut back = vec![0; states];
                for s in 0..states {
                    let (home, c) = (s / CHORDS.len(), s % CHORDS.len());
                    let (mut b, mut w) = (best, before[best] + MOVING);
                    for a in 0..CHORDS.len() {
                        let way = before[home * CHORDS.len() + a] + go[a][c];
                        if way < w {
                            (b, w) = (home * CHORDS.len() + a, way);
                        }
                    }
                    (cost[s], back[s]) = (fits[s] + w, b);
                }
                (cost, back)
            }
        };
        costs.push(cost);
        from.push(back);
    }
    let mut chords = vec![None; places];
    let last = costs.last().and_then(|c| (0..states).min_by(|a, b| c[*a].total_cmp(&c[*b]))).unwrap_or(0);
    (0..places).rev().fold(last, |s, p| {
        chords[p] = (!quiet(p)).then(|| (CHORDS[s % CHORDS.len()], s / CHORDS.len()));
        from[p][s]
    });
    // one tone alone goes with a chord, too, but better with itself
    let lone = |t: &[f64; 12]| {
        (0..12)
            .map(|k| {
                alike(
                    t,
                    &core::array::from_fn(|i| {
                        [1.0, 0.0, 0.0, 0.0, 0.1, 0.0, 0.0, 0.22, 0.0, 0.0, 0.0, 0.0][(i + 12 - k) % 12]
                    }),
                )
            })
            .fold(-1.0, f64::max)
    };
    let gains: Vec<f64> = (0..places)
        .filter_map(|p| {
            chords[p].map(|(c, home): (Chord, usize)| {
                alike(&tones[p], &sounds((home as i32 + c.root) as usize % 12, c)) - lone(&tones[p])
            })
        })
        .collect();
    let chordal = gains.iter().sum::<f64>() / gains.len().max(1) as f64;
    Hearing { chords, begins, chordal }
}

impl Hearing {
    /// What it says, in its three parts. What that does to who hears it is theirs. One line alone goes with many
    /// chords, and then only how awake it is can be said.
    pub fn says(&self) -> Resonance64 {
        let on: Vec<(Chord, f64)> =
            self.chords.iter().zip(&self.begins).filter_map(|(c, b)| c.map(|c| (c.0, *b))).collect();
        if on.is_empty() {
            return Resonance64::default();
        }
        let n = on.len();
        let part = |p: usize| {
            let mine = &on[p * n / 3..((p + 1) * n / 3).max(p * n / 3 + 1).min(n)];
            let each = mine.iter().map(|m| m.1).sum::<f64>() / mine.len().max(1) as f64;
            3.5 * (each.max(0.05) / 2.0).log2()
        };
        let mut chords: Vec<Chord> = on.iter().map(|c| c.0).collect();
        // the last place is home and says nothing, and here nobody has said that it is
        chords.push(chords[n - 1]);
        let all = unbuild(&chords, Side::ALL.map(|s| part(s as usize)));
        if self.chordal > ALONE {
            return all;
        }
        let only = |s: Side| core::array::from_fn(|a| if a == AROUSAL { all.side(s)[a] } else { NONE });
        Resonance64::new(only(Side::It), only(Side::I), only(Side::Thou))
    }
    /// Home at the end, in semitones above C, if there was a sound.
    pub fn home(&self) -> Option<usize> {
        self.chords.iter().rev().find_map(|c| c.map(|c| c.1))
    }

    /// The chords, each once as long as it lasts, for those that last at least 0.8 s.
    pub fn path(&self) -> Vec<(Chord, usize)> {
        let on: Vec<(Chord, usize)> = self.chords.iter().flatten().copied().collect();
        let mut out: Vec<(Chord, usize)> = on.chunk_by(|a, b| a == b).filter(|c| c.len() > 1).map(|c| c[0]).collect();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tones with four partials each, as MIDI keys, for 1.2 s.
    fn sound(keys: &[&[f64]], rate: f64) -> Vec<i16> {
        let long = (1.2 * rate) as usize;
        keys.iter()
            .flat_map(|k| {
                (0..long).map(move |i| {
                    let t = i as f64 / rate;
                    let env = (t / 0.01).min(1.0) * ((1.2 - t) / 0.05).min(1.0);
                    let all = k.iter().flat_map(|k| (1..5).map(move |h| (k, f64::from(h)))).map(|(k, h)| {
                        let hz = 440.0 * ((k - 69.0) / 12.0).exp2() * h;
                        (TAU * hz * t + h * k).sin() / h
                    });
                    (env * 3000.0 * all.sum::<f64>()) as i16
                })
            })
            .collect()
    }

    fn names(h: &Hearing) -> Vec<&'static str> {
        h.path().iter().map(|c| c.0.name).collect()
    }

    #[test]
    fn a_progression_is_heard_in_any_key_and_any_tuning() {
        for (up, rate) in [(0.0, 24_000), (3.0, 48_000), (-4.3, 44_100), (6.2, 24_000)] {
            let k = |keys: [f64; 4]| keys.map(|k| k + up);
            let (i, iv, v) = (k([48.0, 60.0, 64.0, 67.0]), k([53.0, 60.0, 65.0, 69.0]), k([43.0, 59.0, 62.0, 67.0]));
            let (m, mv) = (k([48.0, 60.0, 63.0, 67.0]), k([53.0, 60.0, 65.0, 68.0]));
            let glad = hear(&sound(&[&i, &iv, &v, &i], f64::from(rate)), rate);
            let sad = hear(&sound(&[&m, &mv, &v, &m], f64::from(rate)), rate);
            assert_eq!((names(&glad), names(&sad)), (vec!["I", "IV", "V", "I"], vec!["i", "iv", "V", "i"]), "{up}");
            let home = f64::round(up).rem_euclid(12.0) as usize;
            assert_eq!((glad.home(), sad.home()), (Some(home), Some(home)));
            assert!(glad.says().whole()[0] > sad.says().whole()[0] + 3, "{:?} {:?}", glad.says(), sad.says());
        }
    }

    #[test]
    fn one_line_says_how_awake_it_is_and_no_more_and_silence_says_nothing() {
        let line: Vec<[f64; 1]> = [60.0, 62.0, 64.0, 60.0, 67.0, 65.0].map(|k| [k]).to_vec();
        let keys: Vec<&[f64]> = line.iter().map(|k| k.as_slice()).collect();
        let h = hear(&sound(&keys, 24_000.0), 24_000);
        let said = h.says().whole();
        assert!(said[AROUSAL] != NONE && said.iter().filter(|v| **v == NONE).count() == 4, "{said:?} {}", h.chordal);
        for quiet in [vec![], vec![0; 9], vec![0; 48_000]] {
            let h = hear(&quiet, 24_000);
            assert!(h.home().is_none() && h.says().whole() == crate::resonance::NOBODY, "{h:?}");
        }
    }

    #[test]
    fn what_goes_faster_is_heard_as_more_awake() {
        let chord = [48.0, 60.0, 64.0, 67.0];
        let slow = sound(&[&chord[..]; 5], 24_000.0);
        // the same begins four times as often
        let fast: Vec<i16> = slow.chunks(28_800).flat_map(|c| c[..7200].repeat(4)).collect();
        let [a, b] = [slow, fast].map(|s| hear(&s, 24_000).says().whole()[AROUSAL]);
        assert!(b > a + 4, "{a} {b}");
    }
}
