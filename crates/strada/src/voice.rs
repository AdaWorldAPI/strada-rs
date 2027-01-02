//! Somebody speaks, and it is sung: the same voice with the same words, on a melody that
//! did not exist before.
//!
//! A voice is taken apart into what the folds do, a pitch, and what the mouth does, a smooth curve of
//! levels over the frequencies, and how much of it is breath. Then one
//! curve leads the folds over the whole sentence, slower than it was spoken, and the mouth goes on as it did. The curve is found as in CheapTrick (Morise 2015): a
//! window of three periods, smoothed by two thirds of the pitch, so that nothing of the old pitch is
//! left in it. Every period is put back together as in WORLD (Morise et al. 2016): a pulse through the
//! mouth, and breath through the same.

use crate::impromptu::{Mood, Sung, way_home};
use crate::motion::Rng;
use crate::mouths::{self, SOUNDS};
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
const NONE: f64 = 500.0;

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
            out.tone.push(mouth(pcm, at, if *hz > 0.0 { *hz } else { NONE }, &mut buf));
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
        }
    }

    /// The next 5 ms. `way` gives place and pitch at a time, both counted in looks.
    pub fn render(&mut self, page: &Speech, way: impl Fn(f64) -> (f64, f64), out: &mut [f64; HOP]) {
        let end = self.done + HOP;
        while !page.is_empty() && self.at < end as f64 {
            let (place, pitch) = way(self.at / HOP as f64);
            let voiced = pitch > 0.0;
            let hz = if voiced { pitch.clamp(40.0, 1200.0) } else { NONE };
            let [a, b, n] = &mut *self.work;
            let (tone, breath) = (&mut *self.tone, &mut [0.0; BANDS.len() - 1]);
            let period = f64::from(RATE) / hz;
            page.at(place, tone, breath);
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

/// How a voice is led: one curve over all that is said. It does not know words, it only knows where
/// it wants to be and when.
#[derive(Clone, Debug)]
pub struct Curve {
    /// Where it lands: seconds, and MIDI key.
    pub lands: Vec<(f64, f64)>,
    /// How much slower than spoken.
    pub slow: f64,
    /// How much of its own ups and downs the voice keeps, 0 to 1.
    pub own: f64,
}

impl Curve {
    /// A curve nobody drew, for a voice that speaks around `key` for `seconds`. It is found from its
    /// end: home, and before that only chords from which the next can be reached.
    pub fn of(key: f64, seconds: f64, seed: u64, mood: Mood) -> Self {
        let mut rng = Rng::new(seed ^ 0x50_46);
        (0..8).for_each(|_| _ = rng.uniform());
        let (glad, awake) = (mood.glad.clamp(0.0, 1.0), mood.awake.clamp(0.0, 1.0));
        let scale = if glad < 0.45 { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] };
        let slow = 2.2 - 0.5 * awake;
        let long = seconds * slow;
        // some three quarters of a second from one place to the next, two to a chord
        let n = ((long / (0.85 - 0.25 * awake)).round() as usize).max(4);
        let chords = way_home(&mut rng, n.div_ceil(2).max(3));
        let home = (key + 1.0 + 2.0 * awake).round();
        let tone = |d: i32| home + f64::from(12 * d.div_euclid(7) + scale[d.rem_euclid(7) as usize]);
        // up, and down again before the end
        let arch = |i: usize| (2.5 + 2.5 * awake) * (PI * (i as f64 / (n - 1) as f64).powf(1.2)).sin();
        let mut steps = vec![0i32; n];
        for i in (0..n - 1).rev() {
            let chord = chords[i / 2] as i32;
            let next = steps[i + 1];
            let want = arch(i) + 2.4 * (rng.uniform() - 0.5);
            let bad = |d: &i32| (f64::from(*d) - want).abs() + if *d == next { 1.3 } else { 0.0 };
            steps[i] = (next - 3..=next + 3)
                .filter(|d| (-3..=7).contains(d))
                .filter(|d| i % 2 == 1 || [0, 2, 4].contains(&(d - chord).rem_euclid(7)))
                .min_by(|a, b| bad(a).total_cmp(&bad(b)))
                .unwrap_or(next);
        }
        // the last one stands twice as long
        let each = long / (n + 1) as f64;
        let lands = steps.iter().enumerate().map(|(i, d)| (i as f64 * each, tone(*d))).collect();
        Curve { lands, slow, own: 0.25 }
    }

    /// The key at every look, `looks` of them: it rests where it lands and swings from there to the next.
    fn keys(&self, looks: usize) -> Vec<f64> {
        let mut keys = Vec::with_capacity(looks);
        let mut at = 0;
        for i in 0..looks {
            let t = i as f64 * LOOK;
            while self.lands.get(at + 1).is_some_and(|l| l.0 <= t) {
                at += 1;
            }
            keys.push(self.lands.get(at).map_or(0.0, |l| l.1));
        }
        smooth(&mut keys, 7.0);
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

    /// A curve nobody drew for this voice. It runs from where the voice begins to where it ends, as
    /// who comes home in a silence is not heard coming home.
    pub fn curve(&self, seed: u64, mood: Mood) -> Curve {
        let sounds = |p: &f64| *p > 0.0;
        let from = self.pitch.iter().position(sounds).unwrap_or(0);
        let to = self.pitch.iter().rposition(sounds).unwrap_or(self.len());
        let mut curve = Curve::of(self.key().unwrap_or(57.0), (to - from) as f64 * LOOK, seed, mood);
        let late = from as f64 * LOOK * curve.slow;
        curve.lands.iter_mut().skip(1).for_each(|l| l.0 += late);
        curve
    }

    /// Lead the voice along the curve.
    pub fn sing(&self, curve: &Curve) -> Sung {
        if self.is_empty() {
            return Sung { rate: RATE, sound: Vec::new(), lips: vec![[0.0; 4]] };
        }
        let looks = (self.len() as f64 * curve.slow) as usize;
        let keys = curve.keys(looks);
        let own = self.sways();
        let way: Vec<(f64, f64)> = (keys.iter().enumerate())
            .map(|(i, key)| {
                let place = (i as f64 / curve.slow).min((self.len() - 1) as f64);
                let near = place as usize;
                if self.pitch[near] == 0.0 {
                    return (place, 0.0);
                }
                let sway = 0.2 * (TAU * 5.3 * i as f64 * LOOK).sin() + curve.own * own[near];
                (place, 440.0 * 2f64.powf((key - 69.0 + sway) / 12.0))
            })
            .collect();
        let x = self.say(&way, 1);
        let top = x.iter().fold(1e-9f64, |m, v| m.max(v.abs()));
        let sound = x.iter().take(way.len() * HOP).map(|v| (v / top * 0.8 * 32_767.0) as i16).collect();
        Sung { rate: RATE, sound, lips: self.lips(&way) }
    }
}

/// Sing what was said, on a melody nobody wrote. The same words, number and mood are the same song.
/// `pcm` is one channel at any `rate`.
pub fn sing(pcm: &[i16], rate: u32, seed: u64, mood: Mood) -> Sung {
    let speech = Speech::of(&at_rate(pcm, rate));
    speech.sing(&speech.curve(seed, mood))
}

/// One channel at [`RATE`], from any other rate.
pub fn at_rate(pcm: &[i16], rate: u32) -> Vec<f64> {
    let x: Vec<f64> = pcm.iter().map(|v| f64::from(*v) / 32_768.0).collect();
    if rate == RATE || rate == 0 {
        return x;
    }
    let step = f64::from(rate) / f64::from(RATE);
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
        let curve = Curve { lands: vec![(0.0, 57.0), (1.8, 64.0)], slow: 2.0, own: 0.0 };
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
    fn every_curve_comes_home() {
        let mut seen = std::collections::HashSet::new();
        for seed in 0..60 {
            for (glad, third) in [(0.9, 4.0), (0.1, 3.0)] {
                let c = Curve::of(55.0, 4.0, seed, Mood { glad, awake: 0.5 });
                let keys: Vec<f64> = c.lands.iter().map(|l| l.1).collect();
                let home = 57.0;
                assert_eq!(keys.last(), Some(&home));
                assert!(c.lands.is_sorted_by(|a, b| a.0 < b.0) && c.lands.last().unwrap().0 < 4.0 * c.slow - 0.8);
                assert!(keys.windows(2).all(|w| (w[1] - w[0]).abs() <= 7.0), "{seed} {keys:?}");
                // the other third is never heard
                assert!(keys.iter().all(|k| (k - home).rem_euclid(12.0) != 7.0 - third), "{seed} {keys:?}");
                seen.insert(keys.iter().map(|k| *k as i32).collect::<Vec<_>>());
            }
        }
        assert!(seen.len() > 110, "{}", seen.len());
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
