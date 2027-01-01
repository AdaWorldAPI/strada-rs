//! Listening with numbers: pitch, partials, level and beating.

use crate::RATE;
use core::f64::consts::TAU;

/// A complex amplitude.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Complex {
    /// Real part.
    pub re: f64,
    /// Imaginary part.
    pub im: f64,
}

impl Complex {
    /// `r` at angle `a`.
    pub fn polar(r: f64, a: f64) -> Self {
        let (s, c) = a.sin_cos();
        Complex { re: r * c, im: r * s }
    }

    /// Magnitude.
    pub fn norm(self) -> f64 {
        self.re.hypot(self.im)
    }

    /// Angle in radians.
    pub fn angle(self) -> f64 {
        self.im.atan2(self.re)
    }

    /// Product.
    pub fn times(self, o: Self) -> Self {
        Complex { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }

    /// Sum.
    pub fn plus(self, o: Self) -> Self {
        Complex { re: self.re + o.re, im: self.im + o.im }
    }

    /// Product with the conjugate of `o`.
    pub fn against(self, o: Self) -> Self {
        self.times(Complex { re: o.re, im: -o.im })
    }
}

/// Amplitude and phase of the partial at `hz`, under a Hann window.
pub fn partial(x: &[f64], hz: f64) -> Complex {
    let n = x.len().max(1) as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let w = 1.0 - (TAU * (i as f64 + 0.5) / n).cos();
        let (s, c) = (TAU * hz * i as f64 / RATE).sin_cos();
        re += w * v * c;
        im -= w * v * s;
    }
    Complex { re: 2.0 * re / n, im: 2.0 * im / n }
}

/// Pitch near `guess`, from how far the phase of the partial turns between the two
/// halves. Valid within about a quarter of a turn: `RATE / (2 * len)` Hz.
pub fn pitch(x: &[f64], guess: f64) -> f64 {
    let half = x.len() / 2;
    let mut hz = guess;
    for _ in 0..3 {
        let (a, b) = (partial(&x[..half], hz), partial(&x[half..2 * half], hz));
        let expected = TAU * hz * half as f64 / RATE;
        let turn = (b.angle() - a.angle() - expected + core::f64::consts::PI).rem_euclid(TAU) - core::f64::consts::PI;
        hz += turn * RATE / (TAU * half as f64);
    }
    hz
}

/// Distance between two pitches in cents.
pub fn cents(hz: f64, reference: f64) -> f64 {
    1200.0 * (hz / reference).log2()
}

/// Root mean square.
pub fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// Ratio as decibels.
pub fn db(ratio: f64) -> f64 {
    20.0 * ratio.max(1e-12).log10()
}

/// The strongest slow fluctuation of the partial at `hz`: its rate in Hz between
/// `lo` and `hi`, and its depth relative to the mean (1 is full beating).
pub fn beating(x: &[f64], hz: f64, lo: f64, hi: f64) -> (f64, f64) {
    // envelope of a band a few Hz wide around the partial, 200 values a second
    let hop = RATE as usize / 200;
    let wide = RATE as usize / 12;
    let env: Vec<f64> = (0..x.len().saturating_sub(wide) / hop)
        .map(|i| {
            let p = partial(&x[i * hop..i * hop + wide], hz).norm();
            p * p
        })
        .collect();
    let n = env.len().max(1) as f64;
    let mean = env.iter().sum::<f64>() / n;
    let (mut best, mut depth) = (0.0, 0.0);
    let mut f = lo;
    while f <= hi {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, e) in env.iter().enumerate() {
            let w = 1.0 - (TAU * (i as f64 + 0.5) / n).cos();
            let (s, c) = (TAU * f * i as f64 / 200.0).sin_cos();
            re += w * (e - mean) * c;
            im += w * (e - mean) * s;
        }
        let d = 2.0 * re.hypot(im) / (n * mean.max(1e-30));
        if d > depth {
            (best, depth) = (f, d);
        }
        f += 0.005;
    }
    (best, depth)
}

/// Partials followed live while the sound is made.
pub const PARTIALS: usize = 6;

/// Follows the first partials of one source against its own fundamental.
#[derive(Clone, Debug, Default)]
pub struct Follower {
    /// Turns of the fundamental since the start.
    pub turns: f64,
    low: [[Complex; 2]; PARTIALS],
}

impl Follower {
    /// Take in one sample while the source sings at `hz`.
    pub fn hear(&mut self, x: f64, hz: f64) {
        // two lags of 8 ms: slow enough to reject the neighbours from 200 Hz up
        const A: f64 = 1.0 / (0.008 * RATE);
        self.turns += hz / RATE;
        let step = Complex::polar(1.0, -TAU * self.turns.fract());
        let mut w = step;
        for l in &mut self.low {
            l[0].re += A * (2.0 * x * w.re - l[0].re);
            l[0].im += A * (2.0 * x * w.im - l[0].im);
            l[1].re += A * (l[0].re - l[1].re);
            l[1].im += A * (l[0].im - l[1].im);
            w = w.times(step);
        }
    }

    /// Complex amplitude of partial `k`, counted from 0.
    pub fn partial(&self, k: usize) -> Complex {
        self.low[k][1]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f64, phase: f64, n: usize) -> Vec<f64> {
        (0..n).map(|i| (TAU * hz * i as f64 / RATE + phase).cos()).collect()
    }

    #[test]
    fn pitch_and_phase_are_read_back() {
        let x = sine(221.37, 0.7, 24_000);
        assert!((pitch(&x, 220.0) - 221.37).abs() < 1e-3);
        let p = partial(&x, 221.37);
        assert!((p.norm() - 1.0).abs() < 1e-3 && (p.angle() - 0.7).abs() < 1e-2);
    }

    #[test]
    fn beating_finds_two_tones_and_not_one() {
        let a = sine(220.0, 0.0, 192_000);
        let b = sine(223.0, 1.0, 192_000);
        let both: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x + y).collect();
        let (rate, depth) = beating(&both, 221.5, 1.0, 6.0);
        assert!((rate - 3.0).abs() < 0.02 && depth > 0.8, "{rate} {depth}");
        assert!(beating(&a, 221.5, 1.0, 6.0).1 < 0.01);
    }
}
