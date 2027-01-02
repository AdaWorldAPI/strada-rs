//! Somebody speaks, and it is sung: the same voice with the same words, on a melody that
//! did not exist before.
//!
//! A voice is taken apart into what the folds do, a pitch, and what the mouth does, a smooth curve of
//! levels over the frequencies, and how much of it is breath. Then one
//! curve leads the folds over the whole sentence, slower than it was spoken, and the mouth goes on as it did. The curve is found as in CheapTrick (Morise 2015): a
//! window of three periods, smoothed by two thirds of the pitch, so that nothing of the old pitch is
//! left in it. Every period is put back together as in WORLD (Morise et al. 2016): a pulse through the
//! mouth, and breath through the same.

use crate::company::{Choir, Voice};
use crate::impromptu::{Mood, Sung};
use crate::motion::Rng;
use crate::mouths::{self, SOUNDS};
use crate::resonance::{AROUSAL, CHORDS, Chord, Felt, NONE, Resonance64, Side, WARMTH, longing, speaks, unbuild};
use core::f64::consts::{PI, TAU};
use std::sync::LazyLock;

/// Samples a second of everything in here.
pub const RATE: u32 = 24_000;
/// Samples from one look at the voice to the next, 5 ms.
const HOP: usize = 120;
const SIZE: usize = 2048;
const BINS: usize = SIZE / 2 + 1;
/// Borders of the bands in which breath is told from tone, in Hz.
const BANDS: [f64; 8] = [0.0, 1000.0, 2000.0, 3000.0, 4500.0, 6000.0, 8000.0, 12_000.0];
/// Pitches a voice may have.
const LOW: f64 = 65.0;
const HIGH: f64 = 480.0;
/// Where there is no pitch the curve is as fine as for this one.
const FINE: f64 = 500.0;

/// A voice taken apart, 200 times a second.
pub struct Speech {
    /// Pitch in Hz, or 0.
    pub pitch: Vec<f64>,
    /// Logarithm of the power the mouth lets through.
    tone: Vec<[f32; BINS]>,
    /// Share of the power that is breath, in each of the bands.
    breath: Vec<[f32; BANDS.len() - 1]>,
}

/// A turn in as many parts as the spectrum has: the one table all of this runs on.
static TURN: LazyLock<Box<[[f64; 2]; SIZE]>> = LazyLock::new(|| {
    let all: Vec<[f64; 2]> =
        (0..SIZE).map(|k| (-TAU * k as f64 / SIZE as f64).sin_cos()).map(|(s, c)| [c, s]).collect();
    all.into_boxed_slice().try_into().expect("as many as asked for")
});

/// The spectrum of `x`, real and imaginary parts in turn.
fn there(x: &mut [f64]) {
    let turn = &**TURN;
    let (x, _) = x.as_chunks_mut::<2>();
    let x = &mut x[..SIZE];
    for i in 0..SIZE {
        let j = i.reverse_bits() >> (usize::BITS - SIZE.trailing_zeros());
        if i < j {
            x.swap(i, j);
        }
    }
    let mut half = 1;
    while half < SIZE {
        let step = SIZE / 2 / half;
        for part in x.chunks_exact_mut(2 * half) {
            let (low, high) = part.split_at_mut(half);
            for (k, (a, b)) in low.iter_mut().zip(high).enumerate() {
                let [c, s] = turn[k * step];
                let t = [c * b[0] - s * b[1], c * b[1] + s * b[0]];
                *b = [a[0] - t[0], a[1] - t[1]];
                *a = [a[0] + t[0], a[1] + t[1]];
            }
        }
        half *= 2;
    }
}

/// And back.
fn back(x: &mut [f64]) {
    x.as_chunks_mut::<2>().0.iter_mut().for_each(|v| v[1] = -v[1]);
    there(x);
    let g = 1.0 / SIZE as f64;
    x.as_chunks_mut::<2>().0.iter_mut().for_each(|v| *v = [g * v[0], -g * v[1]]);
}

fn bin(hz: f64) -> f64 {
    hz * SIZE as f64 / f64::from(RATE)
}

/// A window of `half` samples to either side of `at`, which may lie between two samples; no
/// constant part, energy one.
fn window(x: &[f64], at: f64, half: f64, out: &mut [f64]) {
    out.fill(0.0);
    let n = half.floor() as i64;
    let (mid, part) = (at.floor() as i64, at.fract());
    let (mut w2, mut w1, mut sum) = (0.0, 0.0, 0.0);
    for k in -n..=n {
        let w = 0.5 + 0.5 * (PI * (k as f64 - part) / half).cos();
        let v = usize::try_from(mid + k).ok().and_then(|i| x.get(i)).copied().unwrap_or(0.0);
        out[2 * (k + n) as usize] = v * w;
        (w2, w1, sum) = (w2 + w * w, w1 + w, sum + v * w);
    }
    let g = 1.0 / w2.sqrt();
    for k in -n..=n {
        let w = 0.5 + 0.5 * (PI * (k as f64 - part) / half).cos();
        let o = &mut out[2 * (k + n) as usize];
        *o = (*o - w * sum / w1) * g;
    }
}

impl Speech {
    /// Take a voice apart. `pcm` is one channel at [`RATE`].
    pub fn of(pcm: &[f64]) -> Self {
        let looks = pcm.len() / HOP + 1;
        let pitch = pitches(pcm, looks);
        let mut out = Speech { pitch, tone: Vec::with_capacity(looks), breath: Vec::with_capacity(looks) };
        let mut buf = vec![0.0; 2 * SIZE];
        for (i, hz) in out.pitch.iter().enumerate() {
            let at = (i * HOP) as f64;
            out.tone.push(mouth(pcm, at, if *hz > 0.0 { *hz } else { FINE }, &mut buf));
            out.breath.push(if *hz > 0.0 { breath(pcm, at, *hz, &mut buf) } else { [1.0; BANDS.len() - 1] });
        }
        out
    }

    /// Mean share of breath in each band while there is a pitch.
    pub fn breaths(&self) -> Vec<f64> {
        let on: Vec<_> = self.breath.iter().zip(&self.pitch).filter(|(_, p)| **p > 0.0).collect();
        (0..BANDS.len() - 1)
            .map(|b| on.iter().map(|(s, _)| f64::from(s[b])).sum::<f64>() / on.len().max(1) as f64)
            .collect()
    }

    /// Looks there are.
    pub fn len(&self) -> usize {
        self.pitch.len()
    }

    /// Whether there is nothing.
    pub fn is_empty(&self) -> bool {
        self.pitch.is_empty()
    }

    /// The pitch in the middle of all there are, as a MIDI key.
    pub fn key(&self) -> Option<f64> {
        let mut all: Vec<f64> = self.pitch.iter().copied().filter(|p| *p > 0.0).collect();
        all.sort_by(f64::total_cmp);
        all.get(all.len() / 2).map(|hz| 69.0 + 12.0 * (hz / 440.0).log2())
    }

    /// How loud a vowel is at every look, in dB below the loudest: what lies between 300 and 2800 Hz,
    /// where vowels are strong and hissing is not. Silence and hiss are low.
    fn loud(&self) -> Vec<f64> {
        let (a, b) = (bin(300.0) as usize, bin(2800.0) as usize);
        let raw: Vec<f64> = (self.tone.iter().zip(&self.pitch))
            .map(|(t, p)| {
                let e = t[a..b].iter().map(|v| f64::from(*v).exp()).sum::<f64>() / (b - a) as f64;
                10.0 * e.max(1e-12).log10() - if *p > 0.0 { 0.0 } else { 15.0 }
            })
            .collect();
        let top = raw.iter().copied().fold(-120.0, f64::max);
        // over some 50 ms, or every period would be a hill
        let w = [1.0, 2.0, 3.0, 4.0, 5.0, 5.0, 5.0, 4.0, 3.0, 2.0, 1.0];
        (0..raw.len())
            .map(|i| {
                let (mut s, mut n) = (0.0, 0.0);
                for (k, w) in w.iter().enumerate() {
                    if let Some(v) = (i + k).checked_sub(5).and_then(|j| raw.get(j)) {
                        (s, n) = (s + w * (v - top).max(-50.0), n + w);
                    }
                }
                s / n
            })
            .collect()
    }

    /// What lies at a place between two looks.
    fn at(&self, place: f64, tone: &mut [f64; BINS], breath: &mut [f64; BANDS.len() - 1]) {
        let last = self.len() - 1;
        let i = (place.max(0.0) as usize).min(last);
        let (j, u) = ((i + 1).min(last), (place - i as f64).clamp(0.0, 1.0));
        for (k, t) in tone.iter_mut().enumerate() {
            *t = f64::from(self.tone[i][k]) * (1.0 - u) + f64::from(self.tone[j][k]) * u;
        }
        for (k, b) in breath.iter_mut().enumerate() {
            *b = f64::from(self.breath[i][k]) * (1.0 - u) + f64::from(self.breath[j][k]) * u;
        }
    }

    /// Put it together again. For every look of the new one, `way` says which place of the old
    /// one the mouth is at and what pitch the folds have, 0 for none.
    pub fn say(&self, way: &[(f64, f64)], seed: u64) -> Vec<f64> {
        let mut beam = Beam::new(seed);
        let mut out = vec![0.0; way.len() * HOP];
        for o in out.as_chunks_mut::<HOP>().0 {
            beam.render(self, |look| between(way, look), o);
        }
        out
    }
}

/// Place and pitch between two looks; who has a pitch keeps it until the other begins.
fn between(way: &[(f64, f64)], look: f64) -> (f64, f64) {
    let Some(last) = way.len().checked_sub(1) else { return (0.0, 0.0) };
    let i = (look as usize).min(last);
    let (a, b, u) = (way[i], way[(i + 1).min(last)], look.fract());
    let hz = if a.1 > 0.0 && b.1 > 0.0 { a.1 + u * (b.1 - a.1) } else { a.1 };
    (a.0 + u * (b.0 - a.0), hz)
}

/// Reads a [`Speech`] as the beam of a screen reads its page: where it is told to, as fast as it
/// is told to, and at any pitch. All it needs is allocated once.
pub struct Beam {
    ring: Box<[f64; 2 * SIZE]>,
    work: Box<[[f64; 2 * SIZE]; 3]>,
    tone: Box<[f64; BINS]>,
    /// Sample of the next pulse, and samples that are out.
    at: f64,
    done: usize,
    rng: Rng,
    /// How softly, 0 to 1: folds that close gently give more air and fewer high partials.
    pub soft: f64,
}

impl Beam {
    /// A beam at the beginning; the seed is for the breath.
    pub fn new(seed: u64) -> Self {
        Beam {
            ring: Box::new([0.0; 2 * SIZE]),
            work: Box::new([[0.0; 2 * SIZE]; 3]),
            tone: Box::new([0.0; BINS]),
            at: 0.0,
            done: 0,
            rng: Rng::new(seed),
            soft: 0.0,
        }
    }

    /// The next 5 ms. `way` gives place and pitch at a time, both counted in looks.
    pub fn render(&mut self, page: &Speech, way: impl Fn(f64) -> (f64, f64), out: &mut [f64; HOP]) {
        let end = self.done + HOP;
        while !page.is_empty() && self.at < end as f64 {
            let (place, pitch) = way(self.at / HOP as f64);
            let voiced = pitch > 0.0;
            let hz = if voiced { pitch.clamp(40.0, 1200.0) } else { FINE };
            let [a, b, n] = &mut *self.work;
            let (tone, breath) = (&mut *self.tone, &mut [0.0; BANDS.len() - 1]);
            let period = f64::from(RATE) / hz;
            page.at(place, tone, breath);
            let soft = if voiced { self.soft } else { 0.5 * self.soft };
            if soft > 0.0 {
                for (k, t) in tone.iter_mut().enumerate() {
                    // five dB an octave less above 600 Hz
                    *t -= soft * 1.15 * (k as f64 / bin(600.0)).max(1.0).log2();
                }
                for (b, air) in breath.iter_mut().enumerate().skip(1) {
                    *air += soft * 0.12 * (b as f64).min(3.0) * (1.0 - *air);
                }
            }
            let share = |k: usize| {
                if !voiced {
                    return 1.0;
                }
                // straight from the middle of one band to that of the next
                let f = k as f64 * f64::from(RATE) / SIZE as f64;
                let mid = |b: usize| 0.5 * (BANDS[b] + BANDS[b + 1]);
                let b = (0..BANDS.len() - 2).rfind(|b| f >= mid(*b)).unwrap_or(0);
                let u = ((f - mid(b)) / (mid(b + 1) - mid(b))).clamp(0.0, 1.0);
                breath[b] + u * (breath[b + 1] - breath[b])
            };
            // breath: as many samples of it as the period is long
            n.fill(0.0);
            let count = (period.round() as usize).clamp(1, SIZE / 2);
            let mut mean = 0.0;
            for s in n.as_chunks_mut::<2>().0.iter_mut().take(count) {
                s[0] = (-2.0 * self.rng.uniform().max(1e-12).ln()).sqrt() * (TAU * self.rng.uniform()).cos();
                mean += s[0] / count as f64;
            }
            n.as_chunks_mut::<2>().0.iter_mut().take(count).for_each(|s| s[0] -= mean);
            there(n);
            least(b, |k| tone[k] + share(k).max(1e-9).ln());
            turn(b, n, 1.0);
            if voiced {
                // the folds: one pulse, where it falls between two samples
                least(a, |k| tone[k] + (1.0 - share(k)).max(1e-9).ln());
                let part = self.at.fract();
                for k in 0..BINS {
                    let (c, s) = (TAU * k as f64 * part / SIZE as f64).sin_cos();
                    let (re, im) = (a[2 * k], a[2 * k + 1]);
                    let g = period.sqrt();
                    a[2 * k] = g * (re * s + im * c);
                    a[2 * k + 1] = g * (im * s - re * c);
                }
                // nothing below the pitch: it would only push the cone
                (a[0], a[1]) = (0.0, 0.0);
                for k in 0..BINS {
                    b[2 * k] += a[2 * k];
                    b[2 * k + 1] += a[2 * k + 1];
                }
            }
            mirror(b);
            back(b);
            let from = self.at as usize;
            for (i, s) in b.as_chunks::<2>().0.iter().enumerate() {
                self.ring[(from + i) % self.ring.len()] += s[0];
            }
            self.at += period;
        }
        for (i, o) in out.iter_mut().enumerate() {
            let at = (self.done + i) % self.ring.len();
            *o = core::mem::take(&mut self.ring[at]);
        }
        self.done = end;
    }
}

/// The upper half of a spectrum whose signal is real.
fn mirror(x: &mut [f64]) {
    x[1] = 0.0;
    x[SIZE + 1] = 0.0;
    for k in 1..SIZE / 2 {
        x[2 * (SIZE - k)] = x[2 * k];
        x[2 * (SIZE - k) + 1] = -x[2 * k + 1];
    }
}

fn turn(x: &mut [f64], y: &[f64], g: f64) {
    for (x, y) in x.as_chunks_mut::<2>().0.iter_mut().zip(y.as_chunks::<2>().0.iter()).take(BINS) {
        (x[0], x[1]) = (g * (x[0] * y[0] - x[1] * y[1]), g * (x[0] * y[1] + x[1] * y[0]));
    }
}

/// The spectrum with this logarithm of its power that has all its energy as early as can be.
fn least(x: &mut [f64], log: impl Fn(usize) -> f64) {
    for k in 0..BINS {
        (x[2 * k], x[2 * k + 1]) = (0.5 * log(k), 0.0);
    }
    mirror(x);
    back(x);
    for (i, s) in x.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let g = match i {
            0 => 1.0,
            _ if i < SIZE / 2 => 2.0,
            _ if i == SIZE / 2 => 1.0,
            _ => 0.0,
        };
        (s[0], s[1]) = (g * s[0], 0.0);
    }
    there(x);
    for s in x.as_chunks_mut::<2>().0.iter_mut().take(BINS) {
        let (sin, cos) = s[1].sin_cos();
        let r = s[0].exp();
        (s[0], s[1]) = (r * cos, r * sin);
    }
}

/// What the mouth lets through around `at`.
fn mouth(x: &[f64], at: f64, hz: f64, buf: &mut [f64]) -> [f32; BINS] {
    window(x, at, 1.5 * f64::from(RATE) / hz, buf);
    there(buf);
    let mut p: Vec<f64> = buf.as_chunks::<2>().0.iter().take(BINS).map(|s| s[0] * s[0] + s[1] * s[1]).collect();
    // below the pitch there is nothing to see; what is above it is seen from the other side
    let f = bin(hz);
    let get = |p: &[f64], k: f64| {
        let k = k.abs().min((BINS - 1) as f64);
        let i = (k as usize).min(BINS - 2);
        p[i] + (k - i as f64) * (p[i + 1] - p[i])
    };
    let low: Vec<f64> = (0..=f as usize).map(|k| p[k] + get(&p, f - k as f64)).collect();
    p[..low.len()].copy_from_slice(&low);
    // the mean over two thirds of the pitch, from the sum up to each place
    let edge = f as usize + 2;
    let mut sum = vec![0.0; BINS + 2 * edge + 1];
    for i in 0..BINS + 2 * edge {
        let k = i as i64 - edge as i64;
        let k = if k < 0 {
            -k
        } else if k as usize >= BINS {
            2 * (BINS as i64 - 1) - k
        } else {
            k
        };
        sum[i + 1] = sum[i] + p[k as usize];
    }
    let up = |k: f64| {
        let k = k + edge as f64 + 0.5;
        sum[k as usize] + k.fract() * (sum[k as usize + 1] - sum[k as usize])
    };
    let wide = 2.0 * f / 3.0;
    for k in 0..BINS {
        let m = (up(k as f64 + 0.5 * wide) - up(k as f64 - 0.5 * wide)) / wide;
        (buf[2 * k], buf[2 * k + 1]) = ((m + 1e-12).ln(), 0.0);
    }
    mirror(buf);
    // and what still goes up and down with the pitch is taken out of the logarithm
    back(buf);
    for i in 0..SIZE {
        let q = hz * i.min(SIZE - i) as f64 / f64::from(RATE);
        let smooth = if i == 0 { 1.0 } else { (PI * q).sin() / (PI * q) };
        let back = 1.18 - 0.18 * (TAU * q).cos();
        buf[2 * i] *= smooth * back;
        buf[2 * i + 1] = 0.0;
    }
    there(buf);
    let mut out = [0.0f32; BINS];
    out.iter_mut().zip(buf.as_chunks::<2>().0.iter()).for_each(|(o, s)| *o = s[0] as f32);
    out
}

/// How much of it does not come again one period later.
fn breath(x: &[f64], at: f64, hz: f64, buf: &mut [f64]) -> [f32; BANDS.len() - 1] {
    let period = f64::from(RATE) / hz;
    let mut looks = [-0.5, 0.5].map(|side| {
        // from the same place within a sample, so that only the period lies between them
        window(x, at + side * period, 1.5 * period, buf);
        there(buf);
        buf[..2 * BINS].to_vec()
    });
    // both windows begin at whole samples; what is missing to a whole period is a turn
    let start = |side: f64| (at + side * period).floor() - (1.5 * period).floor();
    let off = start(0.5) - start(-0.5) - period;
    for k in 0..BINS {
        let (s, c) = (TAU * k as f64 * off / SIZE as f64).sin_cos();
        let (re, im) = (looks[1][2 * k], looks[1][2 * k + 1]);
        looks[1][2 * k] = re * c + im * s;
        looks[1][2 * k + 1] = im * c - re * s;
    }
    core::array::from_fn(|b| {
        let (from, to) = (bin(BANDS[b]).max(bin(0.6 * hz)) as usize, (bin(BANDS[b + 1]) as usize).min(BINS));
        // a pitch that moves is no breath: the later look may lie a little beside where the period says,
        // and it may be louder or softer
        let best = (-10..=10)
            .map(|d| {
                let turn = TAU * f64::from(d) * 0.006 * period / SIZE as f64;
                let (mut same, mut one, mut two) = (0.0, 1e-20, 1e-20);
                for k in from..to {
                    let (s, c) = (turn * k as f64).sin_cos();
                    let (p, q) = ([looks[0][2 * k], looks[0][2 * k + 1]], [looks[1][2 * k], looks[1][2 * k + 1]]);
                    same += p[0] * (q[0] * c - q[1] * s) + p[1] * (q[1] * c + q[0] * s);
                    one += p[0] * p[0] + p[1] * p[1];
                    two += q[0] * q[0] + q[1] * q[1];
                }
                same / (one * two).sqrt()
            })
            .fold(0.0, f64::max);
        // and so that it is as hoarse as WORLD finds the same voice, which was liked
        (1.0 - best).clamp(0.0, 1.0).powf(1.4) as f32
    })
}

/// The pitch at every look, as the cheapest way through all that is possible at each.
fn pitches(x: &[f64], looks: usize) -> Vec<f64> {
    // below 1 kHz at a quarter of the rate is enough to find it, and then it is looked at closely
    const LESS: usize = 4;
    let rate = f64::from(RATE) / LESS as f64;
    let mut low = [0.0f64; 4];
    let g = 1.0 - (-TAU * 900.0 / f64::from(RATE)).exp();
    let small: Vec<f64> = x
        .iter()
        .map(|v| {
            low.iter_mut().fold(*v, |v, s| {
                *s += g * (v - *s);
                *s
            })
        })
        .step_by(LESS)
        .collect();
    let (short, long) = ((rate / HIGH) as usize, (rate / LOW) as usize);
    let half = long as i64;
    let top = small.iter().fold(1e-9f64, |m, v| m.max(v.abs()));
    let get = |i: i64| usize::try_from(i).ok().and_then(|i| small.get(i)).copied().unwrap_or(0.0);
    // up to six for each look: period, and how badly it fits; the first is "none"
    let mut ways: Vec<Vec<(f64, f64)>> = Vec::with_capacity(looks);
    for look in 0..looks {
        let mid = (look * HOP / LESS) as i64;
        let fits: Vec<f64> = (short - 1..=long + 1)
            .map(|lag| {
                let (l, mut ab, mut aa, mut bb) = (lag as i64, 0.0, 0.0, 0.0);
                for k in -half / 2 - l / 2..half / 2 + l / 2 {
                    let (a, b) = (get(mid + k - l / 2), get(mid + k - l / 2 + l));
                    (ab, aa, bb) = (ab + a * b, aa + a * a, bb + b * b);
                }
                let n = (half + l) as f64;
                // what is quiet fits nothing
                ab / ((aa * bb).sqrt() + n * (0.001 * top).powi(2))
            })
            .collect();
        let mut here = vec![(0.0, 0.80)];
        let mut peaks: Vec<(f64, f64)> = (1..fits.len() - 1)
            .filter(|i| fits[*i] > 0.2 && fits[*i] >= fits[*i - 1] && fits[*i] > fits[*i + 1])
            .map(|i| {
                let (a, b, c) = (fits[i - 1], fits[i], fits[i + 1]);
                let u = 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-12);
                let lag = (short - 1 + i) as f64 + u.clamp(-0.5, 0.5);
                // twice the period fits as well, and is not meant
                (rate / lag, 1.0 - b + 0.05 * (lag / short as f64).log2() * 0.5)
            })
            .collect();
        peaks.sort_by(|a, b| a.1.total_cmp(&b.1));
        here.extend(peaks.into_iter().take(5));
        ways.push(here);
    }
    // once for its middle, and once more knowing that: nobody leaps an octave away for a moment
    let mut out = cheapest(&ways, None);
    let mut all: Vec<f64> = out.iter().copied().filter(|p| *p > 0.0).collect();
    all.sort_by(f64::total_cmp);
    if let Some(middle) = all.get(all.len() / 2) {
        out = cheapest(&ways, Some(*middle));
    }
    out
}

/// The cheapest way: a pitch for every look, or 0.
fn cheapest(all: &[Vec<(f64, f64)>], middle: Option<f64>) -> Vec<f64> {
    // the cost up to here, and from where
    let mut sums: Vec<Vec<(f64, usize)>> = Vec::with_capacity(all.len());
    for (look, here) in all.iter().enumerate() {
        let before = look.checked_sub(1).map(|l| (&all[l], &sums[l]));
        let sum = here.iter().map(|(hz, cost)| {
            let far = middle.filter(|_| *hz > 0.0).map_or(0.0, |m| 0.25 * (hz / m).log2().powi(2));
            let (from, way) = before.map_or((0, 0.0), |(b, sums)| {
                let steps = b.iter().zip(sums).map(|(b, s)| {
                    s.0 + match (b.0 > 0.0, *hz > 0.0) {
                        (true, true) => 2.5 * (hz / b.0).log2().abs(),
                        (false, false) => 0.0,
                        _ => 0.40,
                    }
                });
                steps.enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0))
            });
            (cost + far + way, from)
        });
        sums.push(sum.collect());
    }
    let last = sums.last().map_or(0, |s| (0..s.len()).min_by(|a, b| s[*a].0.total_cmp(&s[*b].0)).unwrap_or(0));
    let mut out = vec![0.0; all.len()];
    (0..all.len()).rev().fold(last, |i, look| {
        out[look] = all[look][i].0;
        sums[look][i].1
    });
    out
}

/// How a voice is led: one curve over all that is said. It knows no words, but it has heard when the
/// mouth opens, and it knows what the tones mean to each other.
#[derive(Clone, Debug)]
pub struct Curve {
    /// Where it lands: seconds, and MIDI key. Keys are pure against the chord they stand in, so
    /// a third is not that of a piano.
    pub lands: Vec<(f64, f64)>,
    /// What is hummed from each of these places on, from the lowest up.
    pub parts: Vec<[f64; PARTS]>,
    /// How much slower than spoken.
    pub slow: f64,
    /// How much of its own ups and downs the voice keeps, 0 to 1.
    pub own: f64,
    /// How well it listens to itself: at 1 a tone that stands is in place after some 150 ms.
    pub ear: f64,
    /// How loud the humming is against the voice, 0 for none.
    pub hum: f64,
    /// How softly it is sung, 0 to 1: with more air, less edge, and not so loud.
    pub soft: f64,
    /// Seconds by which the tone that is held over before home is let down later than the voice moves on.
    pub clings: f64,
}

/// What a song may have besides what is felt.
#[derive(Clone, Copy, Debug, Default)]
pub struct How {
    /// How loud others hum below it, see [`Curve::hum`].
    pub hum: f64,
    /// How softly; if it is not said, who is near and calm sings softly.
    pub soft: Option<f64>,
    /// How much it longs to be home, 0 to 1, see [`longing`].
    pub longs: f64,
}

/// A place in the harmony: the chord, above which home, and whether that is a minor one.
#[derive(Clone, Copy)]
struct Place {
    chord: Chord,
    minor: bool,
    home: i32,
}

impl Place {
    /// Semitones above the root.
    fn above(self, key: i32) -> i32 {
        (key - self.home - self.chord.root).rem_euclid(12)
    }

    fn fits(self, key: i32) -> bool {
        self.chord.shape.contains(&self.above(key))
    }

    /// Whether a tone may be passed here: it is in the scale, and the chord has not put another beside it.
    fn passes(self, key: i32) -> bool {
        let scale = if self.minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] };
        let tone = (key - self.home).rem_euclid(12);
        // five in a row by semitones are no scale: what the chord changes is changed
        let twice = self.chord.tones().iter().any(|t| {
            let d = (t - tone).rem_euclid(12);
            (d == 1 || d == 11) && !scale.contains(t)
        });
        self.fits(key) || (scale.contains(&tone) && !twice)
    }

    /// The same key as the ear wants it above this root: thirds and fifths without beats.
    fn pure(self, key: i32) -> f64 {
        let cents = match self.above(key) {
            3 => 15.6,
            4 => -13.7,
            5 => -2.0,
            7 => 2.0,
            _ => 0.0,
        };
        f64::from(key) + if self.fits(key) { cents / 100.0 } else { 0.0 }
    }

    /// Whether this tone wants up by a semitone, home.
    fn leads(self, key: i32) -> bool {
        self.fits(key) && (key - self.home).rem_euclid(12) == 11
    }

    fn third(self, key: i32) -> bool {
        self.chord.shape[1] != 5 && self.above(key) == self.chord.shape[1]
    }
}

/// What a single word is sung on: a tone of the chord at home, and one beside it or in it before.
fn word(rng: &mut Rng, minor: bool, home: i32) -> Vec<(Place, i32)> {
    let here = Place { chord: CHORDS[usize::from(minor)], minor, home };
    let mut draw = |of: &[i32]| of[((of.len() as f64 * rng.uniform()) as usize).min(of.len() - 1)];
    let third = here.chord.shape[1];
    let last = home + draw(&[0, third, third, 7]);
    let near: Vec<i32> = (last - 4..=last + 5).filter(|k| *k != last && here.passes(*k)).collect();
    vec![(here, draw(&near)), (here, last)]
}

/// For every place a tone for the voice. There are two places to a chord, and one for the last. On the first
/// of them the voice is in the chord; on the second it may be beside it, if it then goes one step into the next.
fn tones(rng: &mut Rng, chords: &[Chord], home: i32, arch: impl Fn(usize) -> f64) -> Vec<(Place, i32)> {
    let n = 2 * chords.len() - 1;
    let minor = chords[chords.len() - 1].shape[1] == 3;
    let place = |i: usize| Place { chord: chords[i / 2], minor, home };
    let mut keys = vec![home; n];
    for i in (0..n - 1).rev() {
        let (here, to) = (place(i), keys[i + 1]);
        let want = f64::from(home) + arch(i) + 4.0 * (rng.uniform() - 0.5);
        // what one likes today
        let taste: [f64; 15] = core::array::from_fn(|_| if n > 3 { 2.6 } else { 9.0 } * rng.uniform());
        let bad = |k: &i32| {
            // who leads goes home, or waits for that
            let stuck = here.leads(*k) && to - k != 1 && to != *k && i % 2 == 1;
            (f64::from(*k) - want).abs()
                + taste[(k - to + 7) as usize]
                + if *k == to { 2.2 } else { 0.0 }
                + if stuck { 15.0 } else { 0.0 }
                // home is reached on foot
                + if i + 2 == n { 1.2 } else { 0.3 } * f64::from(((k - to).abs() - 2).max(0))
        };
        keys[i] = (to - 7..=to + 7)
            .filter(|k| (home - 5..=home + 12).contains(k))
            .filter(|k| here.fits(*k) || (i % 2 == 1 && here.passes(*k) && [1, 2].contains(&(k - to).abs())))
            .min_by(|a, b| bad(a).total_cmp(&bad(b)))
            .unwrap_or(to);
    }
    keys.into_iter().enumerate().map(|(i, k)| (place(i), k)).collect()
}

/// Voices that hum.
const PARTS: usize = 4;

/// Four voices to hum under these tones. They move as little as they can, no two run along in fifths or
/// octaves, somebody always says whether it is glad, and a tone that leads goes where it leads.
fn below(tones: &[(Place, i32)]) -> Vec<[f64; PARTS]> {
    let mut out: Vec<[i32; PARTS]> = Vec::with_capacity(tones.len());
    for i in (0..tones.len()).step_by(2) {
        let here = tones[i].0;
        let was = out.last().copied();
        let before = i.checked_sub(1).map(|b| tones[b].0);
        let sings = &tones[i..(i + 2).min(tones.len())];
        let bad = |now: &[i32; PARTS]| -> f64 {
            // every chord says what it is: its second tone once, its last at least once
            let seconds = now.iter().filter(|k| here.above(**k) == here.chord.shape[1]).count();
            let lasts = now.iter().filter(|k| here.above(**k) == here.chord.shape[2]).count();
            let mut bad = if seconds == 1 { 0.0 } else { 12.0 };
            // who leads is heard once in all
            bad += if here.leads(sings[0].1) { 3.0 } else { 0.0 };
            bad += if lasts == 0 { if here.chord.shape[2] == 7 { 2.0 } else { 12.0 } } else { 0.0 };
            // above the voice is the voice's own place
            bad += sings.iter().map(|t| f64::from((now[3] + 1 - t.1).max(0)) * 0.5).sum::<f64>();
            let Some(was) = was else {
                return bad
                    + now.iter().zip([43, 50, 55, 58]).map(|(k, w)| 0.4 * f64::from((k - w).abs())).sum::<f64>();
            };
            for k in 0..PARTS {
                bad += f64::from((now[k] - was[k]).abs()) * if k == 0 { 0.4 } else { 1.0 };
                let leads =
                    k > 0 && before.is_some_and(|b| b.chord != here.chord && here.chord.root == 0 && b.leads(was[k]));
                bad += if leads && ![0, 1].contains(&(now[k] - was[k])) { 8.0 } else { 0.0 };
                for l in 0..k {
                    let (a, b) = ((was[k] - was[l]).rem_euclid(12), (now[k] - now[l]).rem_euclid(12));
                    bad += if a == b && [0, 7].contains(&a) && now[k] != was[k] { 5.0 } else { 0.0 };
                }
            }
            bad
        };
        let root = here.home + here.chord.root;
        let bass = (36..=50).filter(|b| (b - root).rem_euclid(12) == 0);
        let fits = |from: i32, to: i32| (from..=to).filter(move |k| here.fits(*k));
        let now = bass
            .flat_map(|b| fits(b + 5, 57).map(move |t| (b, t)))
            .flat_map(|(b, t)| fits(t + 3, t + 12).map(move |a| (b, t, a)))
            .flat_map(|(b, t, a)| fits(a + 3, (a + 12).min(67)).map(move |h| [b, t, a, h]))
            .min_by(|a, b| bad(a).total_cmp(&bad(b)))
            .unwrap_or([root - 12, root - 5, root, root + here.chord.shape[1]]);
        out.extend(sings.iter().map(|_| now));
    }
    // before home the one who leads comes late: a tone of home is held over, and only then gives way
    if let Some(i) = tones.len().checked_sub(3) {
        let here = tones[i].0;
        let who = (1..PARTS).find(|k| here.leads(out[i][*k]) && here.third(out[i][*k]));
        let near = |key: i32| [0, 1, 11].contains(&(key - here.home).rem_euclid(12));
        if let Some(k) = who.filter(|_| here.chord.root == 7 && !near(tones[i].1)) {
            out[i][k] += 1;
        }
    }
    out.iter().zip(tones).map(|(keys, t)| keys.map(|k| t.0.pure(k))).collect()
}

impl Curve {
    /// Its chords, one for two places, read from what is hummed.
    pub fn chords(&self) -> Vec<Chord> {
        let Some(home) = self.parts.last().map(|p| p[0].round() as i32) else { return Vec::new() };
        let bars = if self.lands.len() > 2 { self.lands.len().div_ceil(2) } else { 1 };
        (0..bars)
            .map(|b| {
                // what is held over has been let down on the second place
                let at = (2 * b + 1).min(self.parts.len() - 1);
                let tones = self.parts[at].map(|k| (k.round() as i32 - home).rem_euclid(12));
                let fits = |c: &&Chord| tones.iter().filter(|t| c.tones().contains(t)).count();
                *CHORDS.iter().rev().max_by_key(|c| (fits(c), c.root == tones[0])).unwrap_or(&CHORDS[0])
            })
            .collect()
    }

    /// What is heard in this song, read from its tones and from nothing else, see [`unbuild`].
    pub fn read(&self) -> Resonance64 {
        let chords = self.chords();
        if chords.is_empty() {
            return Resonance64::default();
        }
        let bars = chords.len();
        let awake = Side::ALL.map(|s| {
            let mine: Vec<usize> = (0..self.lands.len() - 1).filter(|i| bars < 3 || speaks(i / 2, bars) == s).collect();
            let n = mine.len().max(1) as f64;
            let gap = mine.iter().map(|i| self.lands[i + 1].0 - self.lands[*i].0).sum::<f64>() / n;
            14.0 * (0.85 - gap) / 0.25 - 7.0
        });
        unbuild(&chords, awake)
    }

    /// The key at every look, `looks` of them: it rests where it lands and swings from there to the next.
    fn keys(&self, looks: usize) -> Vec<f64> {
        let mut keys = Vec::with_capacity(looks);
        let mut at = 0;
        for i in 0..looks {
            // the way there lies in the consonant, and the vowel opens on the tone
            let t = i as f64 * LOOK + 0.03;
            while self.lands.get(at + 1).is_some_and(|l| l.0 <= t) {
                at += 1;
            }
            keys.push(self.lands.get(at).map_or(0.0, |l| l.1));
        }
        smooth(&mut keys, 9.0);
        keys
    }
}

/// Seconds from one look to the next.
const LOOK: f64 = HOP as f64 / RATE as f64;

/// Nothing faster than `hz` is left, and nothing comes earlier or later than it was.
fn smooth(x: &mut [f64], hz: f64) {
    let g = 1.0 - (-LOOK * TAU * hz).exp();
    let (Some(first), Some(last)) = (x.first().copied(), x.last().copied()) else { return };
    let step = |s: f64, k: &mut f64| {
        *k = s + g * (*k - s);
        *k
    };
    for _ in 0..2 {
        x.iter_mut().fold(first, step);
        x.iter_mut().rev().fold(last, step);
    }
}

impl Speech {
    /// What the voice does around its own middle, in semitones, also where it has no pitch.
    fn sways(&self) -> Vec<f64> {
        let middle = self.key().unwrap_or(0.0);
        let mut out = vec![f64::NAN; self.len()];
        for (o, p) in out.iter_mut().zip(&self.pitch) {
            if *p > 0.0 {
                *o = 69.0 + 12.0 * (p / 440.0).log2() - middle;
            }
        }
        // straight over the gaps
        let mut last: Option<usize> = None;
        for i in 0..out.len() {
            if out[i].is_nan() {
                continue;
            }
            let from = last.map_or(0, |l| l + 1);
            let a = last.map_or(out[i], |l| out[l]);
            for j in from..i {
                let u = (j + 1 - from) as f64 / (i + 1 - from) as f64;
                out[j] = a + u * (out[i] - a);
            }
            last = Some(i);
        }
        let end = last.map_or(0.0, |l| out[l]);
        out[last.map_or(0, |l| l + 1)..].fill(end);
        // the slow part is the melody of speaking, and there is another melody now
        let mut slow = out.clone();
        smooth(&mut slow, 1.2);
        out.iter_mut().zip(&slow).for_each(|(o, s)| *o -= s);
        smooth(&mut out, 12.0);
        out
    }

    /// Where the mouth opens and a vowel begins, in looks.
    fn opens(&self) -> Vec<usize> {
        /// Looks over which it gets louder, and by how many dB.
        const OVER: usize = 12;
        const BY: f64 = 4.0;
        let l = self.loud();
        let rise =
            |i: usize| if i >= OVER / 2 && i + OVER / 2 < l.len() { l[i + OVER / 2] - l[i - OVER / 2] } else { 0.0 };
        (0..l.len())
            .filter(|i| {
                let r = rise(*i);
                let near = i.saturating_sub(OVER)..(i + OVER).min(l.len());
                r > BY
                    && near.clone().all(|k| rise(k) < r || (rise(k) == r && k >= *i))
                    && self.pitch[(i + OVER / 2).min(l.len() - 1)] > 0.0
                    && l[(i + OVER).min(l.len() - 1)] > -24.0
            })
            .collect()
    }

    /// A curve from a mood alone: how tense, near and plain it is is drawn by the seed.
    pub fn curve(&self, seed: u64, mood: Mood) -> Curve {
        let mut rng = Rng::new(seed ^ 0x3A_17);
        (0..8).for_each(|_| _ = rng.uniform());
        let scale = |v: f64| (14.0 * v.clamp(0.0, 1.0) - 7.0).round() as i8;
        let sad = mood.glad < 0.45;
        let mut side = || -> Felt {
            let mut any = |wide: f64| (wide * (2.0 * rng.uniform() - 1.0)).round() as i8;
            let glad = (scale(mood.glad) + any(3.0)).clamp(-7, 7);
            [if sad { glad.min(-1) } else { glad.max(0) }, scale(mood.awake), any(5.0), any(5.0), any(5.0)]
        };
        let felt = Resonance64::new(side(), side(), side());
        Curve { soft: 0.0, ..self.felt(seed, felt) }
    }

    /// A curve for what is felt, found from its end: the chords say it, each side in its part, see
    /// [`crate::resonance::progression`]. The pulse is even, but each tone waits
    /// for the mouth to open or comes a little early with it, and the chords go with the voice. It runs from
    /// where the voice begins to where it ends, as who comes home in a silence is not heard coming home.
    pub fn felt(&self, seed: u64, felt: Resonance64) -> Curve {
        self.longing(seed, felt, 0.0)
    }

    /// The same for who longs to be home, 0 to 1: home comes later, and what leads there is held.
    pub fn longing(&self, seed: u64, felt: Resonance64, longs: f64) -> Curve {
        let longs = longs.clamp(0.0, 1.0);
        let mut rng = Rng::new(seed ^ 0x50_46);
        (0..8).for_each(|_| _ = rng.uniform());
        let given = |v: i8| if v == NONE { 0.0 } else { f64::from(v) };
        let awake = Side::ALL.iter().map(|s| given(felt.sung(*s)[AROUSAL]) + 7.0).sum::<f64>() / 42.0;
        let awake = awake.clamp(0.0, 1.0);
        let slow = 2.2 - 0.5 * awake;
        let sounds = |p: &f64| *p > 0.0;
        let time = |look: usize| look as f64 * LOOK * slow;
        let from = time(self.pitch.iter().position(sounds).unwrap_or(0));
        let to = time(self.pitch.iter().rposition(sounds).unwrap_or(self.len()));
        // some three quarters of a second from one place to the next, two places to a chord, and the last
        // one stands twice as long
        let pulse = 0.85 - 0.25 * awake;
        // who says but a word has two tones, a short one and one that stands
        let bars = (((to - from) / pulse - 2.0) / 2.0).round().max(0.0) as usize + 1;
        let n = if bars > 1 { 2 * bars - 1 } else { 2 };
        let loud = self.loud();
        let opens: Vec<f64> = self.opens().into_iter().map(time).collect();
        let mut at = vec![from; n];
        let mut end = to;
        // home stands for two, and for less the longer it was waited for; the time goes to what leads there
        let lasts = |i: usize| match n - i {
            1 => 2.0 - 0.9 * longs,
            2 | 3 => 1.0 + 0.45 * longs,
            _ => 1.0,
        };
        for i in (1..n).rev() {
            let left = (end - from) / (0..=i).map(lasts).sum::<f64>();
            let want = end - left * lasts(i);
            let far = |t: &f64| (t - want).abs();
            at[i] = (opens.iter().copied())
                .filter(|t| far(t) < 0.42 * left && *t > from + 0.3 * left)
                .min_by(|a, b| far(a).total_cmp(&far(b)))
                // where no mouth opens, there where the voice is weakest
                .or_else(|| {
                    let look = |t: f64| ((t / (LOOK * slow)) as usize).min(loud.len() - 1);
                    let (a, b) = (look(want - 0.2 * left), look(want + 0.2 * left));
                    (a..=b).min_by(|a, b| loud[*a].total_cmp(&loud[*b])).map(|i| time(i) + 0.03)
                })
                .unwrap_or(want);
            end = at[i];
        }
        if bars == 1 {
            at[1] = from + 0.3 * (to - from);
        }
        let home = (self.key().unwrap_or(57.0) + 0.5 + 2.0 * awake + rng.uniform()).round() as i32;
        // up, and down again before the end; where it is highest, and how high, is never the same
        let (when, high) = (0.7 + 1.1 * rng.uniform(), 1.5 + 2.5 * awake + 2.0 * rng.uniform());
        let arch = |i: usize| {
            // who is awake goes higher in that part
            let more = 1.0 + given(felt.sung(speaks(i / 2, bars))[AROUSAL]) / 16.0;
            1.7 * high * more * (PI * (i as f64 / (n - 1) as f64).powf(when)).sin()
        };
        let chords = longing(felt, longs, bars, &mut rng);
        let tones = if bars == 1 {
            word(&mut rng, chords[0].shape[1] == 3, home)
        } else {
            tones(&mut rng, &chords, home, arch)
        };
        let me = felt.side(Side::I);
        let soft = (given(me[WARMTH]) - given(me[AROUSAL])) / 14.0;
        let lands: Vec<(f64, f64)> =
            at.into_iter().zip(&tones).map(|(at, (place, key))| (at, place.pure(*key))).collect();
        // who clings holds on into the next tone of the voice, unless the two would rub
        let clings = match n.checked_sub(3) {
            Some(i) if ![1, 11].contains(&(tones[i + 1].1 - home).rem_euclid(12)) => {
                0.7 * longs * (lands[i + 2].0 - lands[i + 1].0)
            }
            _ => 0.0,
        };
        Curve { lands, parts: below(&tones), slow, own: 0.25, ear: 1.0, hum: 0.0, soft: soft.clamp(0.0, 1.0), clings }
    }

    /// Lead the voice along the curve.
    pub fn sing(&self, curve: &Curve) -> Sung {
        if self.is_empty() || curve.lands.is_empty() {
            return Sung { rate: RATE, sound: Vec::new(), lips: vec![[0.0; 4]] };
        }
        let looks = (self.len() as f64 * curve.slow) as usize;
        let keys = curve.keys(looks + 1);
        let own = self.sways();
        let (mut beam, mut ear) = (Beam::new(1), Ear::default());
        beam.soft = curve.soft.clamp(0.0, 1.0);
        let mut sound = vec![0.0; looks * HOP];
        let (mut way, mut land, mut turn) = (Vec::with_capacity(looks), 0, 0.0f64);
        // what it meant to sing while that was sounding which it hears now
        let mut meant = [keys[0]; Ear::LATE];
        for (i, out) in sound.as_chunks_mut::<HOP>().0.iter_mut().enumerate() {
            let t = i as f64 * LOOK;
            while curve.lands.get(land + 1).is_some_and(|l| l.0 <= t) {
                land += 1;
                ear.begins();
            }
            // a tone that stands begins to sway, a short one does not
            let stood = t - curve.lands[land].0;
            let swell = ((stood - 0.25) / 0.45).clamp(0.0, 1.0);
            turn += LOOK * 5.3;
            let sway = 0.25 * swell * (TAU * turn).sin();
            let place = (i as f64 / curve.slow).min((self.len() - 1) as f64);
            let near = place as usize;
            let hz = if self.pitch[near] == 0.0 {
                0.0
            } else {
                let key = keys[i] + sway + curve.own * own[near] + ear.mends;
                440.0 * 2f64.powf((key - 69.0) / 12.0)
            };
            way.push((place, hz));
            let step = 1.0 / curve.slow;
            beam.render(self, |look| (place + (look - i as f64) * step, hz), out);
            // what it hears goes into what it does next
            let then = meant[0];
            meant.rotate_left(1);
            meant[Ear::LATE - 1] = keys[i] + sway;
            if let Some(key) = ear.hear(out, if hz > 0.0 { then } else { 0.0 }) {
                // on the way to a tone it may scoop, and only then it has to be right
                let care = curve.ear * ((stood - 0.03) / 0.10).clamp(0.0, 1.0);
                ear.mends = (ear.mends - care * (LOOK / 0.07) * (key - then)).clamp(-1.5, 1.5);
            }
        }
        if curve.hum > 0.0 {
            hum(curve, &mut sound);
        }
        let top = sound.iter().fold(1e-9f64, |m, v| m.max(v.abs()));
        let loud = 0.8 * (1.0 - 0.45 * curve.soft.clamp(0.0, 1.0));
        let sound = sound.iter().map(|v| (v / top * loud * 32_767.0) as i16).collect();
        Sung { rate: RATE, sound, lips: self.lips(&way) }
    }
}

/// An ear for one voice: it hears how high the last 40 ms were.
struct Ear {
    past: [f64; Ear::LONG],
    /// What the voice has to add to be where it wants to be, in semitones.
    mends: f64,
}

impl Default for Ear {
    fn default() -> Self {
        Ear { past: [0.0; Ear::LONG], mends: 0.0 }
    }
}

impl Ear {
    const LONG: usize = 8 * HOP;
    /// Looks from what it sings to where its ear hears it: half of what it listens to.
    const LATE: usize = 4;

    /// Another tone begins, and what was right for the last one is only half right for this.
    fn begins(&mut self) {
        self.mends *= 0.5;
    }

    /// The key that sounds, if one does, near the one that is meant.
    fn hear(&mut self, new: &[f64; HOP], meant: f64) -> Option<f64> {
        self.past.copy_within(HOP.., 0);
        self.past[Self::LONG - HOP..].copy_from_slice(new);
        if meant <= 0.0 {
            return None;
        }
        let period = f64::from(RATE) / (440.0 * 2f64.powf((meant - 69.0) / 12.0));
        let (short, long) = ((period * 0.86) as usize - 1, (period * 1.16) as usize + 2);
        let fit = |lag: usize| {
            let (a, b) = (&self.past[..Self::LONG - lag], &self.past[lag..]);
            let (mut ab, mut aa, mut bb) = (0.0, 1e-9, 1e-9);
            for (x, y) in a.iter().zip(b) {
                (ab, aa, bb) = (ab + x * y, aa + x * x, bb + y * y);
            }
            ab / (aa * bb).sqrt()
        };
        let fits: Vec<f64> = (short..long.min(Self::LONG / 2)).map(fit).collect();
        let at = (1..fits.len().checked_sub(1)?).max_by(|a, b| fits[*a].total_cmp(&fits[*b]))?;
        let (a, b, c) = (fits[at - 1], fits[at], fits[at + 1]);
        if b < 0.75 || b < a || b < c {
            return None;
        }
        let lag = (short + at) as f64 + 0.5 * (a - c) / (a - 2.0 * b + c).min(-1e-12);
        Some(69.0 + 12.0 * (f64::from(RATE) / lag / 440.0).log2())
    }
}

/// Hum below a voice. The choir hears how loud it is and stays under it, breathes in before the voice
/// begins, if there is time, and lets the last chord go after it.
fn hum(curve: &Curve, sound: &mut Vec<f64>) {
    const AFTER: f64 = 1.1;
    let loud = |x: &[f64]| (x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64).sqrt();
    // as loud as the voice is where it sounds
    let whole = loud(sound);
    let mut blocks: Vec<f64> =
        sound.as_chunks::<HOP>().0.iter().map(|b| loud(b)).filter(|l| *l > 0.3 * whole).collect();
    blocks.sort_by(f64::total_cmp);
    let voice = blocks.get(blocks.len() / 2).copied().unwrap_or(0.0);
    let (first, last) = (curve.lands[0].0, curve.lands[curve.lands.len() - 1].0);
    // the voice is over where nothing of it is left
    let over = sound.iter().rposition(|v| v.abs() > 0.1 * voice).map_or(last, |i| i as f64 / f64::from(RATE)).max(last);
    let end = over + AFTER;
    sound.resize(((end + 0.1) * f64::from(RATE)) as usize / HOP * HOP, 0.0);
    let mut rng = Rng::new(7);
    let mut choir = Choir::new(&mut rng);
    let mut under = Vec::with_capacity(sound.len());
    let (mut past, mut land, mut age) = ([0.0f64; 7], 0, [0.0f64; PARTS]);
    // the place where what was held over is let down
    let down = curve.lands.len().saturating_sub(2);
    const SOFT: [f64; 7] = [-0.032, 0.0, 0.282, 0.5, 0.282, 0.0, -0.032];
    for ms in 0..sound.len() / (crate::FRAME / 2) {
        let t = ms as f64 / 1000.0;
        // everybody moves with the voice; what stays the same is not begun again
        let late = if land + 1 == down { curve.clings } else { 0.0 };
        if curve.lands.get(land + 1).is_some_and(|l| l.0 + late <= t) {
            for (k, age) in age.iter_mut().enumerate() {
                if (curve.parts[land + 1][k] - curve.parts[land][k]).abs() > 0.5 {
                    *age = 0.0;
                }
            }
            land += 1;
        }
        let open = t >= first - 0.35 && t < over + 0.35;
        let voices: [Voice; PARTS] = core::array::from_fn(|k| Voice {
            key: curve.parts[land][PARTS - 1 - k],
            open,
            age: age[PARTS - 1 - k],
            share: [1.0; 2],
            ..Voice::default()
        });
        age.iter_mut().filter(|_| open).for_each(|a| *a += 1.0);
        let mut block = [[0.0f32; crate::FRAME]; 2];
        choir.sing(&voices, None, 0.0, [1.0; 2], &mut block);
        let rise = ((t - first + 0.35) / 0.9).clamp(0.0, 1.0) * ((end - t) / AFTER).clamp(0.0, 1.0);
        for i in 0..crate::FRAME {
            past.rotate_left(1);
            past[6] = f64::from(block[0][i] + block[1][i]);
            if i % 2 == 1 {
                under.push(rise * past.iter().zip(SOFT).map(|(x, g)| x * g).sum::<f64>());
            }
        }
    }
    let gain = 0.25 * curve.hum * voice / loud(&under).max(1e-9);
    sound.iter_mut().zip(&under).for_each(|(s, u)| *s += gain * u);
}

/// Sing what was said, on a melody nobody wrote. The same words, number and mood are the same song.
/// `pcm` is one channel at any `rate`.
pub fn sing(pcm: &[i16], rate: u32, seed: u64, mood: Mood) -> Sung {
    sing_hummed(pcm, rate, seed, mood, 0.0)
}

/// The same with four voices that hum below it: 1 is softly under the voice, 0 is none. The song is
/// then about a second longer, as the last chord is let go after the voice.
pub fn sing_hummed(pcm: &[i16], rate: u32, seed: u64, mood: Mood, hum: f64) -> Sung {
    let speech = Speech::of(&at_rate(pcm, rate));
    speech.sing(&Curve { hum: hum.clamp(0.0, 4.0), ..speech.curve(seed, mood) })
}

/// Sing what was said as it is felt, see [`Resonance64`]: what is there, who sings, and who is sung to, in this
/// order. How softly, 0 to 1, may be said; if it is not, who is near and calm sings softly.
pub fn sing_felt(pcm: &[i16], rate: u32, seed: u64, felt: Resonance64, hum: f64, soft: Option<f64>) -> Sung {
    sing_as(pcm, rate, seed, felt, How { hum, soft, longs: 0.0 })
}

/// Sing what was said as it is felt, in this way.
pub fn sing_as(pcm: &[i16], rate: u32, seed: u64, felt: Resonance64, how: How) -> Sung {
    let speech = Speech::of(&at_rate(pcm, rate));
    let curve = speech.longing(seed, felt, how.longs);
    speech.sing(&Curve { hum: how.hum.clamp(0.0, 4.0), soft: how.soft.unwrap_or(curve.soft), ..curve })
}

/// One channel at [`RATE`], from any other rate.
pub fn at_rate(pcm: &[i16], rate: u32) -> Vec<f64> {
    at(pcm, rate, RATE)
}

/// One channel at the rate `to`.
pub(crate) fn at(pcm: &[i16], rate: u32, to: u32) -> Vec<f64> {
    let x: Vec<f64> = pcm.iter().map(|v| f64::from(*v) / 32_768.0).collect();
    if rate == to || rate == 0 {
        return x;
    }
    let step = f64::from(rate) / f64::from(to);
    // a window of sines, as wide as the lower of both rates needs
    let wide = step.max(1.0);
    let half = (16.0 * wide) as i64;
    (0..(x.len() as f64 / step) as usize)
        .map(|i| {
            let at = i as f64 * step;
            let mid = at as i64;
            (mid - half + 1..=mid + half)
                .filter_map(|k| {
                    let v = x.get(usize::try_from(k).ok()?)?;
                    let d = (k as f64 - at) / wide;
                    let s = if d.abs() < 1e-9 { 1.0 } else { (PI * 0.94 * d).sin() / (PI * 0.94 * d) };
                    Some(0.94 * v * s * (0.5 + 0.5 * (PI * d / 16.0).cos()) / wide)
                })
                .sum()
        })
        .collect()
}

impl Speech {
    /// What the lips do on this way: the sounds whose levels are nearest to those of the mouth.
    fn lips(&self, way: &[(f64, f64)]) -> Vec<[f32; 4]> {
        let mut out = vec![[0.0f32; 4]];
        let (mut tone, mut breath) = ([0.0; BINS], [0.0; BANDS.len() - 1]);
        let loud = self.loud();
        let mut now = [0.0f32; 3];
        const AT: [f32; 12] =
            [300.0, 400.0, 500.0, 600.0, 800.0, 1000.0, 1200.0, 1700.0, 2000.0, 2300.0, 2600.0, 3000.0];
        for (i, (place, _)) in way.iter().enumerate() {
            self.at(*place, &mut tone, &mut breath);
            let mine = AT.map(|hz| 4.343 * tone[bin(f64::from(hz)) as usize] as f32);
            let mut share = [0.0f32; SOUNDS.len()];
            for (s, share) in share.iter_mut().enumerate() {
                // the shape only: how loud it is says the other number
                let d: [f32; AT.len()] = core::array::from_fn(|k| mine[k] - mouths::level(0, s, AT[k]));
                let mean = d.iter().sum::<f32>() / AT.len() as f32;
                let off = d.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / AT.len() as f32;
                *share = (-off / 7.0).exp().max(1e-12);
            }
            let sum: f32 = share.iter().sum();
            share.iter_mut().for_each(|s| *s /= sum);
            let l = loud[(place.round() as usize).min(loud.len() - 1)];
            let want = mouths::lips(&share, ((l + 30.0) / 30.0).clamp(0.0, 1.0) as f32);
            // lips need some 40 ms
            now.iter_mut().zip(want).for_each(|(n, w)| *n += 0.18 * (w - *n));
            let was = out[out.len() - 1];
            if now.iter().zip(&was[1..]).any(|(a, b)| (a - b).abs() > 0.02) {
                out.push([i as f32 * 5.0, now[0], now[1], now[2]]);
            }
        }
        out.push([way.len() as f32 * 5.0, 0.0, 0.0, 0.0]);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAD: Mood = Mood { glad: 0.2, awake: 0.4 };

    /// Somebody who does not exist says "a", hisses, and says "i", from 190 down to 150 Hz.
    fn spoken(rate: u32) -> Vec<i16> {
        let n = (1.8 * f64::from(rate)) as usize;
        let (mut turn, mut rng) = (0.0, Rng::new(9));
        (0..n)
            .map(|i| {
                let t = i as f64 / f64::from(rate);
                let hz = 190.0 - 40.0 * t / 1.8;
                turn += hz / f64::from(rate);
                let open = |from: f64, to: f64| ((t - from) / 0.05).min((to - t) / 0.05).clamp(0.0, 1.0);
                let sound = if t < 0.9 { 0 } else { 2 };
                let vowel: f64 = (1..40)
                    .map(|h| {
                        let level = f64::from(mouths::level(0, sound, (h as f64 * hz) as f32));
                        10f64.powf(level / 20.0) * (TAU * turn * f64::from(h)).sin()
                    })
                    .sum();
                let hiss = (rng.uniform() - 0.5) * open(0.84, 0.99);
                ((0.15 * vowel * (open(0.1, 0.85) + open(0.98, 1.7)) + 0.03 * hiss) * 32_000.0) as i16
            })
            .collect()
    }

    fn cents(a: f64, b: f64) -> f64 {
        1200.0 * (a / b).log2()
    }

    #[test]
    fn a_voice_is_taken_apart_and_is_the_same_put_together() {
        let pcm = at_rate(&spoken(RATE), RATE);
        let s = Speech::of(&pcm);
        let want = |i: usize| 190.0 - 40.0 * (i * HOP) as f64 / f64::from(RATE) / 1.8;
        for i in (30..160).chain(205..330) {
            assert!(s.pitch[i] > 0.0 && cents(s.pitch[i], want(i)).abs() < 25.0, "{i} {} {}", s.pitch[i], want(i));
        }
        assert!(s.pitch[184..188].iter().all(|p| *p == 0.0) && s.pitch[..10].iter().all(|p| *p == 0.0));
        let way: Vec<(f64, f64)> = s.pitch.iter().enumerate().map(|(i, p)| (i as f64, *p)).collect();
        let again = Speech::of(&s.say(&way, 1));
        for i in [60, 100, 140, 230, 280] {
            for hz in [200.0, 400.0, 700.0, 1100.0, 2000.0, 2700.0] {
                let level = |s: &Speech| 4.343 * f64::from(s.tone[i][bin(hz) as usize]);
                assert!((level(&s) - level(&again)).abs() < 3.0, "{i} {hz} {} {}", level(&s), level(&again));
            }
        }
        // these folds close cleanly
        assert!(s.breath[100][0] < 0.05 && s.breath[186][0] == 1.0, "{:?}", s.breath[100]);
    }

    #[test]
    fn the_curve_leads_and_the_mouth_goes_on() {
        let s = Speech::of(&at_rate(&spoken(RATE), RATE));
        let curve = Curve {
            lands: vec![(0.0, 57.0), (1.8, 64.0)],
            parts: vec![[45.0, 52.0, 57.0, 61.0]; 2],
            slow: 2.0,
            own: 0.0,
            ear: 1.0,
            hum: 0.0,
            soft: 0.0,
            clings: 0.0,
        };
        let sung = s.sing(&curve);
        let x: Vec<f64> = sung.sound.iter().map(|v| f64::from(*v)).collect();
        assert!(x.len().abs_diff(3 * 24_000 + 14_400) < 2 * HOP * 2, "{}", x.len());
        let again = Speech::of(&x.iter().map(|v| v / 32_768.0).collect::<Vec<_>>());
        let middle = |from: usize, to: usize| {
            let mut all: Vec<f64> = again.pitch[from..to].iter().copied().filter(|p| *p > 0.0).collect();
            all.sort_by(f64::total_cmp);
            all[all.len() / 2]
        };
        assert!(cents(middle(60, 300), 220.0).abs() < 15.0 && cents(middle(430, 650), 329.63).abs() < 15.0);
        // the vowels are where they were: "a" is open at 700 Hz, "i" is not
        let level = |look: usize, hz: f64| 4.343 * f64::from(again.tone[look][bin(hz) as usize]);
        let tilt = |look: usize| level(look, 700.0) - level(look, 300.0);
        assert!(tilt(200) > tilt(500) + 8.0, "{} {}", tilt(200), tilt(500));
        // lips: open for the one, hardly for the other, shut in the end
        let jaw = |ms: f32| sung.lips.iter().rfind(|l| l[0] <= ms).unwrap()[1];
        assert!(jaw(900.0) > jaw(2700.0) + 0.1 && jaw(1e9) == 0.0, "{} {}", jaw(900.0), jaw(2700.0));
        // and what it did by itself is heard only if it may be
        let own = s.sing(&Curve { own: 1.0, ..curve });
        assert!(own.sound != sung.sound && own.sound.len() == sung.sound.len());
    }

    #[test]
    fn home_is_heard_however_long_the_silence() {
        let mut pcm = vec![0i16; 12_000];
        pcm.extend(spoken(RATE));
        pcm.extend([0i16; 36_000]);
        let s = Speech::of(&at_rate(&pcm, RATE));
        let curve = s.curve(3, SAD);
        let home = curve.lands.last().unwrap().0;
        // the voice is there from 0.6 to 2.2 s
        assert!(home < 2.2 * curve.slow - 0.5 && curve.lands[1].0 > 0.6 * curve.slow, "{:?}", curve.lands);
    }

    #[test]
    fn every_tension_is_resolved() {
        let mut seen = std::collections::HashSet::new();
        let mut held = 0;
        for seed in 0..120 {
            for (minor, bars) in [(false, 2), (true, 3), (false, 5), (true, 8)] {
                let mut rng = Rng::new(seed);
                (0..8).for_each(|_| _ = rng.uniform());
                let mut any = || (15.0 * rng.uniform()).floor() as i8 - 7;
                let mut side = || [if minor { -3 } else { 3 }, any(), any(), any(), any()];
                let felt = Resonance64::new(side(), side(), side());
                let chords = longing(felt, [0.0, 0.5, 1.0][seed as usize % 3], bars, &mut rng);
                let t = tones(&mut rng, &chords, 57, |i| (i as f64 * 0.7).sin() * 7.0);
                let parts = below(&t);
                let what = format!(
                    "{seed} {minor} {:?} {:?} {parts:.1?}",
                    chords.iter().map(|c| c.name).collect::<Vec<_>>(),
                    t.iter().map(|t| t.1).collect::<Vec<_>>()
                );
                assert!(t.len() == 2 * bars - 1 && parts.len() == t.len());
                let (last, first) = (t[t.len() - 1], parts.last().unwrap());
                assert!(last.1 == 57 && last.0.chord.root == 0, "{what}");
                for (i, (here, key)) in t.iter().enumerate() {
                    // a tone that is not in its chord goes one step, and into a chord it is in
                    if !here.fits(*key) {
                        let next = t[i + 1];
                        assert!(i % 2 == 1 && next.0.fits(next.1) && (next.1 - key).abs() <= 2, "{i} {what}");
                    }
                    let keys = parts[i].map(|k| k.round() as i32);
                    assert!(keys.is_sorted() && (36..=50).contains(&keys[0]) && keys[3] <= 68, "{i} {what}");
                    // what is held over is in its place one later, a semitone down
                    if !keys.iter().all(|k| here.fits(*k)) {
                        let then = parts[i + 1].map(|k| k.round() as i32);
                        let moved: Vec<i32> = (0..PARTS).map(|k| then[k] - keys[k]).filter(|d| *d != 0).collect();
                        assert!(i + 3 == t.len() && moved == [-1], "{i} {what}");
                        held += 1;
                    }
                    // nobody rubs against the voice where it stands
                    if i % 2 == 0 {
                        assert!(keys.iter().all(|k| ![1, 11].contains(&(k - key).rem_euclid(12))), "{i} {what}");
                    }
                }
                // and the end says what it was
                let third = if minor { 3.156 } else { 3.863 };
                assert!(first.iter().any(|k| ((k - 57.0).rem_euclid(12.0) - third).abs() < 0.01), "{what}");
                seen.insert(what);
            }
        }
        assert!(seen.len() > 400 && held > 10, "{} {held}", seen.len());
    }

    #[test]
    fn who_longs_comes_home_later_and_has_to_set_out_twice() {
        use crate::resonance::NOBODY;
        // the same words three times, so that there is room for a detour
        let said: Vec<i16> = (0..3).flat_map(|_| spoken(RATE)).collect();
        let s = Speech::of(&at_rate(&said, RATE));
        let (mut waits, mut clung) = ([0.0; 2], 0);
        for seed in 0..30 {
            let felt = Resonance64::new(NOBODY, [if seed % 2 == 0 { 4 } else { -4 }, 0, 0, 3, 3], NOBODY);
            let all = [s.longing(seed, felt, 0.0), s.longing(seed, felt, 1.0)];
            for (w, c) in waits.iter_mut().zip(&all) {
                let n = c.lands.len();
                *w += (c.lands[n - 1].0 - c.lands[n - 3].0) / 30.0;
                assert!(c.lands.is_sorted_by(|a, b| a.0 < b.0), "{:?}", c.lands);
            }
            let names: Vec<&str> = all[1].chords().iter().map(|c| c.name).collect();
            let n = names.len();
            assert!(n > 4 && names[n - 4] == "V" && ["vi", "♭VI"].contains(&names[n - 3]), "{names:?}");
            assert!(["V", "Vsus", "vii°"].contains(&names[n - 2]) && ["I", "i"].contains(&names[n - 1]), "{names:?}");
            clung += usize::from(all[1].clings > 0.2);
            assert_eq!(all[0].clings, 0.0);
        }
        assert!(waits[1] > 1.2 * waits[0] && clung > 10, "{waits:?} {clung}");
        // and home is still heard
        let c = s.longing(3, Resonance64::default(), 1.0);
        let over = s.pitch.iter().rposition(|p| *p > 0.0).unwrap() as f64 * LOOK * c.slow;
        assert!(over - c.lands.last().unwrap().0 > 0.4, "{over} {:?}", c.lands.last());
    }

    #[test]
    fn what_is_felt_is_sung_and_softly_if_it_is_tender() {
        use crate::resonance::NOBODY;
        let s = Speech::of(&at_rate(&spoken(RATE), RATE));
        let alone = |f: Felt| Resonance64::new(NOBODY, f, NOBODY);
        let (tender, loud) = (s.felt(1, alone([3, -5, -4, 7, 3])), s.felt(1, alone([3, 5, -4, -3, 3])));
        assert!(tender.soft > 0.7 && loud.soft == 0.0 && tender.slow > loud.slow + 0.2);
        // the same song without the softness has more above 2 kHz, and is louder
        let high = |c: &Curve| -> (f64, i16) {
            let sung = s.sing(c);
            let heard = Speech::of(&sung.sound.iter().map(|v| f64::from(*v) / 32_768.0).collect::<Vec<_>>());
            let on = (0..heard.len()).filter(|i| heard.pitch[*i] > 0.0);
            let tilt: Vec<f64> = on
                .map(|i| 4.343 * f64::from(heard.tone[i][bin(2500.0) as usize] - heard.tone[i][bin(400.0) as usize]))
                .collect();
            (tilt.iter().sum::<f64>() / tilt.len() as f64, sung.sound.iter().map(|v| v.abs()).max().unwrap())
        };
        let (soft, hard) = (high(&tender), high(&Curve { soft: 0.0, ..tender.clone() }));
        assert!(soft.0 < hard.0 - 4.0 && soft.1 < hard.1, "{soft:?} {hard:?}");
        // and what was felt is read from the tones again: who is glad from who is sad, every time
        for seed in 0..20 {
            let heard = |v: i8| s.felt(seed, alone([v, 0, -3, 4, 4])).read().side(Side::I)[0];
            assert!(heard(6) > heard(-6) + 3, "{seed} {} {}", heard(6), heard(-6));
        }
    }

    #[test]
    fn nothing_is_sung_the_same_way_every_time() {
        let long = Speech::of(&at_rate(&spoken(RATE), RATE));
        let word = Speech::of(&at_rate(&spoken(RATE)[..(0.5 * f64::from(RATE)) as usize], RATE));
        for (s, tones, many) in [(&word, 2, 25), (&long, 3, 20)] {
            for mood in [SAD, Mood { glad: 0.9, awake: 0.7 }] {
                let mut seen = std::collections::HashMap::new();
                for seed in 0..200 {
                    let c = s.curve(seed, mood);
                    assert!(c.lands.len() >= tones && c.parts.len() == c.lands.len(), "{:?}", c.lands);
                    *seen.entry(format!("{:.2?}", c.lands)).or_insert(0) += 1;
                }
                let most = seen.values().max().unwrap();
                // neighbours are no more alike than any two
                let song = |n: u64| format!("{:.2?}", s.curve(n, mood).lands);
                let twins = (0..200).filter(|n| song(*n) == song(n + 1)).count() as f64 / 200.0;
                let any: f64 = seen.values().map(|v| (f64::from(*v) / 200.0).powi(2)).sum();
                assert!(twins < any + 0.05, "{tones} {twins} {any}");
                assert!(seen.len() >= many && *most < 30, "{tones} {} {most}", seen.len());
            }
        }
    }

    #[test]
    fn a_tone_waits_for_the_mouth_and_the_ear_mends_it() {
        let s = Speech::of(&at_rate(&spoken(RATE), RATE));
        // the mouth opens at 0.1 and at 0.98 s
        let opens: Vec<f64> = s.opens().iter().map(|i| *i as f64 * LOOK).collect();
        assert!(opens.len() == 2 && (opens[0] - 0.13).abs() < 0.05 && (opens[1] - 1.0).abs() < 0.05, "{opens:?}");
        for seed in 0..20 {
            let c = s.curve(seed, SAD);
            assert!(c.lands.iter().any(|l| (l.0 / c.slow - opens[1]).abs() < 0.02), "{:?}", c.lands);
        }
        // somebody who wanders by himself: with an ear he is nearer to the tone
        let off = |ear: f64| {
            let parts = vec![[45.0; PARTS]; 2];
            let sung = s.sing(&Curve {
                lands: vec![(0.0, 57.0), (1.96, 57.0)],
                parts,
                slow: 2.0,
                own: 1.0,
                ear,
                hum: 0.0,
                soft: 0.0,
                clings: 0.0,
            });
            let again = Speech::of(&sung.sound.iter().map(|v| f64::from(*v) / 32_768.0).collect::<Vec<_>>());
            let all: Vec<f64> = (70..320).chain(440..660).map(|i| again.pitch[i]).filter(|p| *p > 0.0).collect();
            all.iter().map(|p| cents(*p, 220.0).powi(2)).sum::<f64>().sqrt() / (all.len() as f64).sqrt()
        };
        let (deaf, hears) = (off(0.0), off(1.0));
        assert!(hears < 0.75 * deaf, "{deaf} {hears}");
    }

    #[test]
    fn the_humming_stays_below_and_ends_after_the_voice() {
        let pcm = spoken(RATE);
        let (alone, hummed) = (sing(&pcm, RATE, 3, SAD), sing_hummed(&pcm, RATE, 3, SAD, 1.0));
        assert_eq!(alone.sound, sing_hummed(&pcm, RATE, 3, SAD, 0.0).sound);
        let more = (hummed.sound.len() as f64 - alone.sound.len() as f64) / f64::from(RATE);
        assert!((0.3..1.4).contains(&more), "{more}");
        let loud = |x: &[i16]| (x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / x.len() as f64).sqrt();
        // when the voice is over the chord is still there, softly, and then it is not
        let end = (1.7 * 2.0 * f64::from(RATE)) as usize;
        let after = loud(&hummed.sound[end + 6_000..end + 10_000]) / loud(&hummed.sound[30_000..36_000]);
        assert!((0.03..0.5).contains(&after), "{after}");
        assert!(loud(&hummed.sound[hummed.sound.len() - 500..]) < 60.0);
        assert!(hummed.lips == alone.lips);
    }

    #[test]
    fn any_rate_will_do_and_silence_is_no_trouble() {
        let (a, b) = (sing(&spoken(24_000), 24_000, 3, SAD), sing(&spoken(48_000), 48_000, 3, SAD));
        assert!(a.sound.len().abs_diff(b.sound.len()) < 1_000 && a.rate == RATE);
        assert_eq!(a.sound, sing(&spoken(24_000), 24_000, 3, SAD).sound);
        for silent in [vec![], vec![0i16; 10], vec![0i16; 30_000]] {
            let s = sing(&silent, 24_000, 3, SAD);
            assert!(s.sound.iter().all(|v| v.abs() < 32_767) && s.lips.iter().flatten().all(|v| v.is_finite()));
        }
    }
}
