//! Two openings in the body, and someone walking through what they send out.
//!
//! What the instrument knows: inside ndarray's engine the air of the box gives
//! *one* signal. The near ear hears it whole. The far ear hears half of it at once
//! and half 0.19 ms later, which is the second hole 9 cm further away. The two
//! openings therefore share their source, and their separate fields are a
//! reconstruction from that one signal, not two observations.
//!
//! What is added here: each half leaves from its own place, so the listener can
//! stand anywhere, the openings can be moved apart, closed, or put out of phase.

use crate::{RATE, SOUND};
use core::f64::consts::TAU;
use ndarray::hpc::audio::bowed::ViolinPreset;

/// Distance between the two f-holes in metres.
pub const SPACING: f64 = 0.09;
const LINE: usize = 1 << 12;

/// Second-order section, transposed direct form II.
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    s: [f64; 2],
}

impl Biquad {
    fn band(f: f64, q: f64, gain: f64) -> Self {
        let w = TAU * f / RATE;
        let al = w.sin() / (2.0 * q);
        let n = 1.0 + al;
        Biquad { b: [gain * al / n, 0.0, -gain * al / n], a: [-2.0 * w.cos() / n, (1.0 - al) / n], s: [0.0; 2] }
    }

    fn low(f: f64, q: f64, gain: f64) -> Self {
        let w = TAU * f / RATE;
        let (al, c) = (w.sin() / (2.0 * q), w.cos());
        let n = 1.0 + al;
        let g = gain * (1.0 - c) / n;
        Biquad { b: [g / 2.0, g, g / 2.0], a: [-2.0 * c / n, (1.0 - al) / n], s: [0.0; 2] }
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.s[0];
        self.s[0] = self.b[1] * x - self.a[0] * y + self.s[1];
        self.s[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// The air in the box. Resonances and strengths are ndarray's, which keeps them
/// private; the test below holds this copy against the original sample by sample.
#[derive(Clone)]
pub struct Air([Biquad; 7]);

impl Default for Air {
    fn default() -> Self {
        Air::of(&ViolinPreset::golden())
    }
}

impl Air {
    /// The air in this instrument.
    pub fn of(preset: &ViolinPreset) -> Self {
        let deep = |f: f64| f / preset.size;
        Air([
            Biquad::low(deep(273.0), 6.0, -0.13 * preset.f_holes),
            Biquad::band(deep(468.0), 16.0, 0.30 * preset.f_holes),
            Biquad::band(deep(1035.0), 14.0, 1.0 * preset.f_holes),
            Biquad::band(deep(1290.0), 14.0, 0.95 * preset.f_holes),
            Biquad::band(deep(1610.0), 14.0, 0.75 * preset.f_holes),
            Biquad::band(deep(1890.0), 14.0, 0.65 * preset.f_holes),
            Biquad::band(deep(2450.0), 5.0, 0.55 * preset.f_holes),
        ])
    }

    /// What leaves through both openings together while the wood radiates `x`.
    pub fn run(&mut self, x: f64) -> f64 {
        self.0.iter_mut().map(|b| b.run(x)).sum()
    }
}

/// The four open strings answering through the bridge. Same origin and same test
/// as [`Air`].
#[derive(Clone)]
pub struct Sympathy {
    lines: [Vec<f64>; 4],
    at: [usize; 4],
    tune: [(usize, f64, f64); 4],
}

impl Default for Sympathy {
    fn default() -> Self {
        Sympathy::of(&ViolinPreset::golden())
    }
}

impl Sympathy {
    /// The open strings of this instrument.
    pub fn of(preset: &ViolinPreset) -> Self {
        let tune = preset.tuning.map(|f: f64| {
            let d = RATE / f - 0.5;
            (d as usize, d.fract(), 10f64.powf(-3.0 / (f * 1.6)))
        });
        Sympathy { lines: tune.map(|(len, ..)| vec![0.0; len + 3]), at: [0; 4], tune }
    }

    /// The strings' answer to `x`.
    pub fn run(&mut self, x: f64) -> f64 {
        let mut sum = 0.0;
        for ((line, at), &(len, frac, loss)) in self.lines.iter_mut().zip(&mut self.at).zip(&self.tune) {
            let n = line.len();
            let back = |k: usize| line[if *at >= k { *at - k } else { *at + n - k }];
            let fed = (1.0 - frac) * back(len) + back(len + 1) + frac * back(len + 2);
            let y = (1.0 - loss) * x + 0.5 * loss * fed;
            line[*at] = y;
            *at = if *at + 1 == n { 0 } else { *at + 1 };
            sum += y;
        }
        sum
    }

    /// Pluck open string `s` (0 is G, 3 is E), as a small bump of height `size`.
    pub fn pluck(&mut self, s: usize, size: f64) {
        let Some(line) = self.lines.get_mut(s) else { return };
        let n = line.len();
        for (i, v) in line.iter_mut().enumerate() {
            // plucked a fifth of the way along, which leaves every harmonic but the fifth
            let u = i as f64 / n as f64;
            let shape = if u < 0.2 { u / 0.2 } else { (1.0 - u) / 0.8 };
            *v += size * (shape - 0.5);
        }
    }
}

/// Splits a signal into two that are a quarter turn apart from 40 Hz to 20 kHz
/// (two chains of second-order allpasses, coefficients after O. Niemitalo).
#[derive(Clone, Default)]
struct Quadrature {
    a: [[f64; 4]; 4],
    b: [[f64; 4]; 4],
    late: f64,
}

impl Quadrature {
    fn run(&mut self, x: f64) -> [f64; 2] {
        fn chain(x: f64, c: [f64; 4], s: &mut [[f64; 4]; 4]) -> f64 {
            c.iter().zip(s).fold(x, |x, (c, s)| {
                let y = c * c * (x + s[3]) - s[1];
                *s = [x, s[0], y, s[2]];
                y
            })
        }
        const A: [f64; 4] = [0.692_387_8, 0.936_065_432_295_9, 0.988_229_522_686, 0.998_748_845_273_7];
        const B: [f64; 4] = [0.402_192_116_242_6, 0.856_171_088_242, 0.972_290_954_565_1, 0.995_288_479_127_8];
        let i = core::mem::replace(&mut self.late, chain(x, A, &mut self.a));
        [i, chain(x, B, &mut self.b)]
    }
}

/// Where the openings and the listener are.
///
/// Metres, the openings at `(∓spread * SPACING / 2, 0)`, the listener at `(x, z)`
/// with `z > 0` in front of the instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    /// How many times wider than on a violin the openings stand apart.
    pub spread: f64,
    /// How far each opening is open, 0..1.
    pub open: [f64; 2],
    /// Turn of the second opening against the first, in radians at every frequency.
    pub phase: f64,
    /// Listener to the right.
    pub x: f64,
    /// Listener in front.
    pub z: f64,
}

impl Default for Scene {
    fn default() -> Self {
        Scene { spread: 1.0, open: [1.0; 2], phase: 0.0, x: 0.0, z: 2.0 }
    }
}

/// Distance at which an opening is heard with its own strength.
pub const NEAR: f64 = 2.0;

impl Scene {
    /// Distances from each opening to a point.
    pub fn distances(&self, x: f64, z: f64) -> [f64; 2] {
        let half = 0.5 * SPACING * self.spread;
        [(x + half).hypot(z).max(0.25), (x - half).hypot(z).max(0.25)]
    }

    /// Intensity at a point for a unit tone of `hz` from both openings:
    /// `[|P1 + P2|², |P1|² + |P2|²]`. The second leaves out the cross term.
    pub fn intensity(&self, hz: f64, x: f64, z: f64) -> [f64; 2] {
        use crate::observe::Complex;
        let d = self.distances(x, z);
        let p = |i: usize| {
            let turn = if i == 1 { self.phase } else { 0.0 };
            Complex::polar(0.5 * self.open[i] * NEAR / d[i], turn - TAU * hz * d[i] / SOUND)
        };
        let (a, b) = (p(0), p(1));
        [a.plus(b).norm().powi(2), a.norm().powi(2) + b.norm().powi(2)]
    }

    /// The first place to the right, at distance `z`, where a tone of `hz` from both
    /// openings arrives half a period apart. `None` if the openings are too close.
    pub fn first_silence(&self, hz: f64, z: f64) -> Option<f64> {
        let half_wave = 0.5 * SOUND / hz;
        let gap = |x: f64| {
            let d = self.distances(x, z);
            d[0] - d[1]
        };
        if SPACING * self.spread <= half_wave * 1.001 {
            return None;
        }
        let (mut lo, mut hi) = (0.0, 1.0);
        while gap(hi) < half_wave {
            hi *= 2.0;
            if hi > 1e6 {
                return None;
            }
        }
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if gap(mid) < half_wave { lo = mid } else { hi = mid }
        }
        Some(0.5 * (lo + hi))
    }
}

/// Carries the sound of the two openings to the listener's two ears.
#[derive(Clone)]
pub struct Slits {
    split: Quadrature,
    lines: [Vec<f64>; 2],
    at: usize,
    now: Option<Scene>,
}

impl Default for Slits {
    fn default() -> Self {
        Slits { split: Quadrature::default(), lines: [vec![0.0; LINE], vec![0.0; LINE]], at: 0, now: None }
    }
}

impl Slits {
    /// Half the distance between the ears in metres.
    const EAR: f64 = 0.085;

    /// One sample of the common source, heard from where `to` stands. Changes of
    /// the scene are followed within about 20 ms, so walking bends the pitch a
    /// little, as it does in air.
    pub fn run(&mut self, source: f64, to: &Scene) -> [f64; 2] {
        const A: f64 = 1.0 / (0.02 * RATE);
        let mut s = self.now.unwrap_or(*to);
        let near = |v: &mut f64, t: f64| *v += A * (t - *v);
        near(&mut s.spread, to.spread);
        near(&mut s.open[0], to.open[0]);
        near(&mut s.open[1], to.open[1]);
        near(&mut s.phase, to.phase);
        near(&mut s.x, to.x);
        near(&mut s.z, to.z);
        self.now = Some(s);
        let [i, q] = self.split.run(source);
        let (sin, cos) = s.phase.sin_cos();
        self.at = (self.at + 1) & (LINE - 1);
        self.lines[0][self.at] = 0.5 * s.open[0] * i;
        self.lines[1][self.at] = 0.5 * s.open[1] * (cos * i + sin * q);
        [-Self::EAR, Self::EAR].map(|ear| {
            let d = s.distances(s.x + ear, s.z);
            (0..2)
                .map(|k| {
                    let late = (d[k] * RATE / SOUND).min((LINE - 4) as f64);
                    let n = late as usize;
                    let u = late - n as f64;
                    let g = |j: usize| self.lines[k][self.at.wrapping_sub(j) & (LINE - 1)];
                    (g(n) + u * (g(n + 1) - g(n))) * NEAR / d[k]
                })
                .sum()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FRAME;
    use crate::observe::{db, partial, rms};
    use ndarray::hpc::audio::bowed::{BowFrame, Violin};

    fn bowed(preset: &ViolinPreset) -> Vec<[f64; 2]> {
        let mut v = Violin::new(preset, 5);
        let mut out = [[0.0; 2]; FRAME];
        (0..400)
            .flat_map(|ms| {
                let e = (ms as f32 / 40.0).min(1.0);
                v.render(BowFrame { speed: 0.4 * e, force: 1.5 * e, ..BowFrame::rest(220.0) }, &mut out);
                out.map(|s| s.map(f64::from))
            })
            .collect()
    }

    #[test]
    fn the_openings_match_the_instrument_they_were_read_from() {
        let dry = ViolinPreset { f_holes: 0.0, open_strings: 0.0, room: 0.0, ..ViolinPreset::golden() };
        let whole = ViolinPreset { room: 0.0, ..ViolinPreset::golden() };
        let (x, want) = (bowed(&dry), bowed(&whole));
        let mut paths = [(); 2].map(|()| (Air::default(), Sympathy::default()));
        let mut past = [0.0; 11];
        let mut off: f64 = 0.0;
        for (x, want) in x.iter().zip(&want) {
            let got = [0, 1].map(|e| {
                let (air, strings) = &mut paths[e];
                let h = air.run(x[e]);
                let y = x[e] + h;
                let side = if e == 1 {
                    past.rotate_right(1);
                    past[0] = h;
                    0.5 * (0.88 * past[9] + 0.12 * past[10] - h)
                } else {
                    0.0
                };
                y + whole.open_strings * strings.run(y) + side
            });
            off = off.max((got[0] - want[0]).abs()).max((got[1] - want[1]).abs());
        }
        let loud = rms(&want.iter().map(|w| w[0]).collect::<Vec<_>>());
        assert!(loud > 1e-3 && off < 1e-5 * loud.max(1.0), "{off} against {loud}");
    }

    fn heard(scene: &Scene, hz: f64) -> [Vec<f64>; 2] {
        let mut s = Slits::default();
        let y: Vec<[f64; 2]> = (0..24_000).map(|i| s.run((TAU * hz * i as f64 / RATE).cos(), scene)).collect();
        [0, 1].map(|e| y[9600..].iter().map(|v| v[e]).collect())
    }

    #[test]
    fn heard_intensity_follows_the_cross_term() {
        let hz = 440.0;
        for (x, phase, open) in
            [(0.0, 0.0, [1.0, 1.0]), (0.7, 0.0, [1.0, 1.0]), (0.3, 2.0, [1.0, 0.6]), (1.5, 4.0, [1.0, 1.0])]
        {
            let scene = Scene { spread: 12.0, x, phase, open, z: 2.0 };
            let want = scene.intensity(hz, x + Slits::EAR, 2.0);
            let got = partial(&heard(&scene, hz)[1], hz).norm().powi(2);
            assert!((got - want[0]).abs() < 0.02, "{x} {phase}: {got} {want:?}");
        }
    }

    #[test]
    fn there_is_a_place_of_silence_and_closing_a_hole_removes_it() {
        let hz = 440.0;
        let mut scene = Scene { spread: 12.0, ..Scene::default() };
        // put the right ear exactly there
        scene.x = scene.first_silence(hz, scene.z).unwrap() - Slits::EAR;
        let level = |s: &Scene| partial(&heard(s, hz)[1], hz).norm();
        let both = level(&scene);
        let one = level(&Scene { open: [1.0, 0.0], ..scene });
        // the nearer opening is a little louder, so the silence is deep, not perfect
        assert!(db(both / one) < -12.0, "{}", db(both / one));
        // the octave arrives in step at the same place
        let octave = partial(&heard(&scene, 2.0 * hz)[1], 2.0 * hz).norm();
        assert!(octave > 1.7 * one);
        // on a real violin the holes are too close for that at this pitch
        assert_eq!(Scene::default().first_silence(hz, 2.0), None);
        assert!(Scene::default().first_silence(2450.0, 2.0).is_some());
    }

    #[test]
    fn the_quarter_turn_is_a_quarter_turn() {
        for hz in [110.0, 440.0, 3000.0, 9000.0] {
            let mut q = Quadrature::default();
            let y: Vec<[f64; 2]> = (0..48_000).map(|i| q.run((TAU * hz * i as f64 / RATE).cos())).collect();
            let part = |k: usize| partial(&y[24_000..].iter().map(|v| v[k]).collect::<Vec<_>>(), hz);
            let turn = part(1).against(part(0));
            assert!((turn.angle().abs() - TAU / 4.0).abs() < 0.02, "{hz} {}", turn.angle());
            assert!((turn.norm() - 1.0).abs() < 0.01);
        }
    }
}
