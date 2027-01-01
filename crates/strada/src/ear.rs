//! A player's own ear, and what the hand does about what it hears.
//!
//! The cochlea is the causal one of lance-graph's `musical-resonance-lab`
//! (`AuditoryObserver`): 32 places from 80 Hz to 8 kHz, each a complex resonator
//! whose phase is kept, an 8 ms envelope and a slow adaptation of 1.2 s. A fixture
//! written by that observer holds this copy to it. Hearing reaches the hand three
//! blocks of 5 ms late, as there.
//!
//! What is heard is compared with what was meant. The hand knows the pitch it is
//! aiming for, vibrato included, and turns every place back by that much. Whatever
//! still turns is error. So a wanted vibrato is not corrected away.
//!
//! The lab also learns to predict the next sound. Its review found no gain from that
//! over the last value, so nothing here learns.

use crate::RATE;
use crate::observe::{Complex, cents};
use core::f64::consts::{PI, TAU};
use ndarray::simd::F64x8;

/// Places along the membrane.
pub const PLACES: usize = 32;
/// Least samples between two thoughts, 5 ms, lengthened to whole periods of the
/// intended note. A strong partial that leaks into the place of a weak neighbour goes
/// round a whole number of times in that span and cancels; over a fixed block it
/// pulled the hand two cents flat.
const BLOCK: usize = 240;
/// Blocks until hearing reaches the hand.
const LATE: usize = 3;
/// Partials whose phase is followed.
const HARMONICS: usize = 4;
type Lanes = [[f64; 8]; PLACES / 8];

/// 32 resonators with the coefficients of the lab's observer.
#[derive(Clone, Debug)]
pub struct Cochlea {
    cos: Lanes,
    sin: Lanes,
    push: Lanes,
    re: Lanes,
    im: Lanes,
    envelope: Lanes,
    adapted: Lanes,
}

/// Centre frequency of a place.
pub fn centre(i: usize) -> f64 {
    80.0 * 100f64.powf(i as f64 / (PLACES - 1) as f64)
}

impl Default for Cochlea {
    fn default() -> Self {
        let fill = |f: &dyn Fn(f64, f64) -> f64| -> Lanes {
            core::array::from_fn(|b| {
                core::array::from_fn(|k| {
                    let hz = centre(8 * b + k);
                    f((-PI * hz / (10.0 * RATE)).exp(), TAU * hz / RATE)
                })
            })
        };
        let zero = [[0.0; 8]; PLACES / 8];
        Cochlea {
            cos: fill(&|r, w| r * w.cos()),
            sin: fill(&|r, w| r * w.sin()),
            push: fill(&|r, _| 1.0 - r),
            re: zero,
            im: zero,
            envelope: zero,
            adapted: zero,
        }
    }
}

impl Cochlea {
    /// Take in one sample.
    pub fn hear(&mut self, x: f64, rates: [f64; 2]) {
        let v = F64x8::from_array;
        let [fast, slow] = rates.map(F64x8::splat);
        for b in 0..PLACES / 8 {
            let (c, s, re, im) = (v(self.cos[b]), v(self.sin[b]), v(self.re[b]), v(self.im[b]));
            let nre = c * re - s * im + v(self.push[b]) * F64x8::splat(x);
            let nim = s * re + c * im;
            self.re[b] = nre.to_array();
            self.im[b] = nim.to_array();
            let e = v(self.envelope[b]);
            let e = e + fast * ((nre * nre + nim * nim).sqrt() - e);
            self.envelope[b] = e.to_array();
            let a = v(self.adapted[b]);
            self.adapted[b] = (a + slow * (e - a)).to_array();
        }
    }

    /// State of a place before anything is rectified.
    pub fn place(&self, i: usize) -> Complex {
        Complex { re: self.re[i / 8][i % 8], im: self.im[i / 8][i % 8] }
    }

    /// How loud each place has been during the last second or so.
    pub fn adapted(&self) -> [f64; PLACES] {
        core::array::from_fn(|i| self.adapted[i / 8][i % 8])
    }

    /// Loudness of everything.
    pub fn level(&self) -> f64 {
        self.envelope.iter().flatten().map(|v| v * v).sum::<f64>().sqrt()
    }
}

/// Per-sample rates of envelope and adaptation.
pub fn rates() -> [f64; 2] {
    [0.008, 1.2].map(|t: f64| 1.0 - (-1.0 / (t * RATE)).exp())
}

/// What the hand is told.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    /// How far the string sounds above what was meant, in cents.
    pub cents: f64,
    /// Whether there was a steady tone to judge.
    pub sure: bool,
}

/// An ear that follows one string.
#[derive(Clone, Debug)]
pub struct Ear {
    cochlea: Cochlea,
    rates: [f64; 2],
    /// Turns of the intended fundamental.
    meant: f64,
    aim: f64,
    sum: [Complex; HARMONICS],
    before: [Complex; HARMONICS],
    turning: [Complex; HARMONICS],
    power: f64,
    at: usize,
    blocks: u32,
    late: [Heard; LATE],
}

impl Default for Ear {
    fn default() -> Self {
        Ear {
            cochlea: Cochlea::default(),
            rates: rates(),
            meant: 0.0,
            aim: 0.0,
            sum: Default::default(),
            before: Default::default(),
            turning: Default::default(),
            power: 0.0,
            at: 0,
            blocks: 0,
            late: Default::default(),
        }
    }
}

impl Ear {
    /// Listen to one sample of the own string while aiming for `hz`.
    pub fn hear(&mut self, x: f64, hz: f64) {
        self.cochlea.hear(x, self.rates);
        // another note: what was heard so far says nothing about it
        if self.aim <= 0.0 || cents(hz, self.aim).abs() > 80.0 {
            self.aim = hz;
            (self.blocks, self.at, self.power) = (0, 0, 0.0);
            (self.sum, self.turning) = Default::default();
        }
        let next = self.meant + hz / RATE;
        self.meant = next.fract();
        let back = Complex::polar(1.0, -TAU * self.meant);
        let mut turn = back;
        for (k, s) in self.sum.iter_mut().enumerate() {
            let place = (31.0 * ((k + 1) as f64 * self.aim / 80.0).log10() / 2.0).round().clamp(0.0, 31.0);
            *s = s.plus(self.cochlea.place(place as usize).times(turn));
            turn = turn.times(back);
        }
        self.at += 1;
        if next >= 1.0 && self.at >= BLOCK {
            self.blocks += 1;
            self.think(hz);
            self.at = 0;
        }
    }

    fn think(&mut self, hz: f64) {
        let span = self.at as f64 / RATE;
        // remember for about 60 ms
        let keep = 1.0 - span / 0.060;
        let (mut num, mut den, mut steady) = (0.0, 1e-30, 0.0);
        self.power *= keep;
        for k in 0..HARMONICS {
            let n = (k + 1) as f64;
            let z = core::mem::take(&mut self.sum[k]);
            let turn = z.against(self.before[k]);
            self.before[k] = z;
            let t = &mut self.turning[k];
            *t = Complex { re: keep * t.re + turn.re, im: keep * t.im + turn.im };
            self.power += turn.norm();
            // partial n turns n times as far as the fundamental
            let weight = t.norm();
            num += weight * n * t.angle();
            den += weight * n * n;
            steady += weight;
        }
        let off = num / den / (TAU * span);
        let now = self.cochlea.level();
        self.late.rotate_right(1);
        self.late[0] = Heard {
            cents: 1200.0 * ((hz + off) / hz).max(0.5).log2(),
            // 80 ms into a note, and its partials turn together
            sure: self.blocks > 16 && steady > 0.8 * self.power && now > 1e-4,
        };
    }

    /// What has reached the hand by now.
    pub fn heard(&self) -> Heard {
        self.late[LATE - 1]
    }
}

/// Which ear the hand is connected to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Listens {
    /// To nothing. The hand drifts.
    Deaf,
    /// To its own string.
    #[default]
    Itself,
    /// To what another player's ear says. The control: as busy, and about something else.
    Another,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cochlea_is_the_lab_s() {
        // re, im, envelope and adaptation of all places after 0.1 s, written by
        // lance-graph's AuditoryObserver at b56d03a
        let want: Vec<f64> = include_bytes!("../../../fixtures/observer.f64")
            .as_chunks::<8>()
            .0
            .iter()
            .map(|b| f64::from_le_bytes(*b))
            .collect();
        let mut c = Cochlea::default();
        for i in 0..4800 {
            let t = f64::from(i) / RATE;
            let x = (1..=6).map(|k| (TAU * 221.0 * f64::from(k) * t).sin() / f64::from(k)).sum::<f64>() * 0.1;
            c.hear(x, rates());
        }
        let got =
            [&c.re, &c.im, &c.envelope, &c.adapted].map(|l| l.iter().flatten().copied().collect::<Vec<_>>()).concat();
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(&want) {
            assert!((g - w).abs() < 1e-12, "{g} {w}");
        }
    }

    fn listen(sung: impl Fn(f64) -> f64, meant: impl Fn(f64) -> f64) -> Heard {
        let mut ear = Ear::default();
        let mut turns = 0.0;
        for i in 0..24_000 {
            let t = f64::from(i) / RATE;
            turns += sung(t) / RATE;
            let x = (1..=8).map(|k| (TAU * turns * f64::from(k)).sin() / f64::from(k)).sum::<f64>() * 0.05;
            ear.hear(x, meant(t));
        }
        ear.heard()
    }

    #[test]
    fn it_hears_how_far_off_a_note_is() {
        for hz in [200.0, 293.3, 440.0, 880.0] {
            for off in [-30.0, -4.0, 0.0, 2.0, 25.0] {
                let h = listen(|_| hz * 2f64.powf(off / 1200.0), |_| hz);
                assert!(h.sure && (h.cents - off).abs() < 0.3 + 0.06 * f64::abs(off), "{hz} {off}: {h:?}");
            }
        }
        assert!(!listen(|_| 0.0, |_| 440.0).sure);
    }

    #[test]
    fn weak_partials_beside_strong_ones_do_not_pull() {
        // a body that swallows the fundamental and the third, as at 220 Hz
        let mut ear = Ear::default();
        for i in 0..36_000 {
            let t = f64::from(i) / RATE;
            let x =
                [0.02, 1.0, 0.03, 0.9, 0.5].iter().zip(1..).map(|(a, k)| a * (TAU * 220.0 * f64::from(k) * t).sin());
            ear.hear(0.1 * x.sum::<f64>(), 220.0);
        }
        assert!(ear.heard().sure && ear.heard().cents.abs() < 0.1, "{:?}", ear.heard());
    }

    #[test]
    fn a_wanted_vibrato_is_not_an_error() {
        let wave = |t: f64| 440.0 * 2f64.powf(15.0 / 1200.0 * (TAU * 5.5 * t).sin());
        let wanted = listen(wave, wave).cents;
        assert!(wanted.abs() < 2.0, "{wanted}");
    }
}
