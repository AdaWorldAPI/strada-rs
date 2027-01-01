//! Any music, sent through the two openings: left channel left, right channel right.
//!
//! Each ear's cochlea splits its channel into places. Twelve of them become waves on
//! the water, every one as long as its tone is in air. What the channels have in
//! common stands in step and interferes; what is wide or out of phase breaks the
//! fringes. That relation is taken from the recording and never invented.

use crate::RATE;
use crate::ear::{Cochlea, centre, rates};
use crate::observe::Complex;
use core::f64::consts::TAU;

/// Waves drawn.
pub const WAVES: usize = 12;
/// Samples per look, 10 ms.
pub const HOP: usize = 480;
/// Samples between two readings of the phase: less than half a turn at any place.
const STEP: usize = 16;
/// Floats per look: `[left re, im, right re, im]` of each wave, its turns as whole and
/// rest, then the levels of the channels and how far they stand above the last second.
pub const LOOK: usize = 6 * WAVES + 3;

/// The place of wave `k`, from 108 Hz to 2.8 kHz.
pub(crate) fn place(k: usize) -> usize {
    2 + 2 * k
}

/// Two ears on a recording.
pub struct Stereo {
    ears: [Cochlea; 2],
    rates: [f64; 2],
    turns: [f64; WAVES],
    before: [Complex; WAVES],
    clock: u64,
}

impl Default for Stereo {
    fn default() -> Self {
        Stereo {
            ears: Default::default(),
            rates: rates(),
            turns: [0.0; WAVES],
            before: [Complex { re: 1.0, im: 0.0 }; WAVES],
            clock: 0,
        }
    }
}

impl Stereo {
    /// Frequency of wave `k` at rest in Hz.
    pub fn hz(k: usize) -> f64 {
        centre(place(k))
    }

    /// Hear 10 ms of music.
    pub fn hear(&mut self, pcm: &[[f32; 2]; HOP], out: &mut [f32; LOOK]) {
        for s in pcm {
            for (ear, x) in self.ears.iter_mut().zip(s) {
                ear.hear(f64::from(*x), self.rates);
            }
            self.clock += 1;
            if self.clock.is_multiple_of(STEP as u64) {
                for k in 0..WAVES {
                    let hz = Self::hz(k);
                    let both = self.ears[0].place(place(k)).plus(self.ears[1].place(place(k)));
                    // turned back by the tone at rest, what is left turns slowly
                    let rest = (hz * self.clock as f64 / RATE).fract();
                    let now = both.times(Complex::polar(1.0, -TAU * rest));
                    // when the sum vanishes its angle means nothing: run on as before
                    if now.norm() > 1e-7 {
                        self.turns[k] += now.against(self.before[k]).angle() / TAU;
                        self.before[k] = now;
                    }
                    self.turns[k] += hz * STEP as f64 / RATE;
                }
            }
        }
        // every wave against its own last second, so that bass does not drown the rest
        // and a beat stands out
        let lately = [0, 1].map(|e| self.ears[e].adapted());
        let most = lately.iter().flatten().fold(0.0f64, |a, &v| a.max(v));
        for k in 0..WAVES {
            let i = place(k);
            let g = 1.0 / (0.5 * (lately[0][i] + lately[1][i]) + 0.10 * most + 1e-4);
            // the common angle is in the turns
            let angle = TAU * self.turns[k];
            for e in 0..2 {
                let z = self.ears[e].place(i).times(Complex::polar(g, -angle));
                out[4 * k + 2 * e] = z.re as f32;
                out[4 * k + 2 * e + 1] = z.im as f32;
            }
            out[4 * WAVES + 2 * k] = self.turns[k].trunc() as f32;
            out[4 * WAVES + 2 * k + 1] = self.turns[k].fract() as f32;
        }
        let level = [0, 1].map(|e| self.ears[e].level());
        let past: f64 = lately.iter().flatten().map(|v| v * v).sum::<f64>().sqrt();
        out[6 * WAVES] = level[0] as f32;
        out[6 * WAVES + 1] = level[1] as f32;
        out[6 * WAVES + 2] = (level[0].hypot(level[1]) / (past + 1e-3)) as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half a second of `[left, right]` from a function of time; the last look.
    fn listen(f: impl Fn(f64) -> [f64; 2]) -> [f32; LOOK] {
        let (mut s, mut out) = (Stereo::default(), [0.0; LOOK]);
        for h in 0..50 {
            s.hear(&core::array::from_fn(|i| f((h * HOP + i) as f64 / RATE).map(|v| v as f32)), &mut out);
        }
        out
    }

    fn pair(l: &[f32; LOOK], k: usize) -> [Complex; 2] {
        [0, 2].map(|e| Complex { re: l[4 * k + e].into(), im: l[4 * k + e + 1].into() })
    }

    #[test]
    fn the_phase_between_the_channels_survives() {
        for (k, off) in [(2, 0.0), (4, 1.2), (7, -2.0), (9, 2.9)] {
            let hz = Stereo::hz(k) * 1.03; // not exactly on the place
            let l = listen(|t| [(TAU * hz * t).sin() * 0.3, (TAU * hz * t + off).sin() * 0.3]);
            let [a, b] = pair(&l, k);
            let d = (b.against(a).angle() - off + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
            // a real tone leaves a faint mirror image in every resonator, hence the 3 degrees
            assert!(d.abs() < 0.05, "{k}: {d}");
            // and the turns are those of the tone, not of the place
            let turns = f64::from(l[4 * WAVES + 2 * k]) + f64::from(l[4 * WAVES + 2 * k + 1]);
            assert!((turns - hz * 0.5).abs() < 1.0, "{k}: {turns} {}", hz * 0.5);
        }
    }

    #[test]
    fn one_channel_opens_one_opening() {
        let l = listen(|t| [(TAU * 440.0 * t).sin() * 0.3, 0.0]);
        let [a, b] = pair(&l, 5);
        assert!(a.norm() > 0.1 && b.norm() == 0.0);
        assert!(listen(|_| [0.0; 2]).iter().take(4 * WAVES).all(|v| *v == 0.0));
    }

    #[test]
    fn a_beat_stands_out() {
        let steady = |t: f64| [(TAU * 220.0 * t).sin() * 0.2; 2];
        let hit = |t: f64| steady(t).map(|v| if t > 0.47 { 3.0 * v } else { v });
        assert!(listen(hit)[6 * WAVES + 2] > 1.5 * listen(steady)[6 * WAVES + 2]);
    }
}
