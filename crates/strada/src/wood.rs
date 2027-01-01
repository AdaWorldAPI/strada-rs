//! The wooden body on its own, so that something other than a bow can push it.
//!
//! ndarray's [`Violin`](ndarray::hpc::audio::bowed::Violin) keeps its body inside
//! the string loop and offers no way in. Its table of resonances is public, though:
//! frequency, sharpness, mobility at the bridge and radiation of each mode. This
//! bank is built from that same table and takes a force in newtons at the bridge.
//!
//! What differs from the bowed path: the bank runs at 48 kHz instead of 192 kHz,
//! and the force is given, so the body does not push back on its source.

use crate::RATE;
use core::f64::consts::{GOLDEN_RATIO as PHI, TAU};
use ndarray::hpc::audio::bowed::{Rotation, ViolinPreset};
use ndarray::simd::F64x8;

const ZERO: [f64; 8] = [0.0; 8];
/// Output samples between two turns of the resonances (4 kHz).
const SLOW: usize = 12;

#[derive(Clone)]
struct Lanes {
    b0: [f64; 8],
    a1: [f64; 8],
    a2: [f64; 8],
    s1: [f64; 8],
    s2: [f64; 8],
    y1: [f64; 8],
    y2: [f64; 8],
    rad: [f64; 8],
    quad: [f64; 8],
    depth: [f64; 8],
    cos: [f64; 8],
    sin: [f64; 8],
    dcos: [f64; 8],
    dsin: [f64; 8],
    gain: [[f64; 8]; 4],
}

/// A violin body driven by a force at the bridge.
#[derive(Clone)]
pub struct Wood {
    lanes: Vec<Lanes>,
    tick: usize,
    work: f64,
}

impl Wood {
    /// The body of `preset`, with the same resonances and the same rotation.
    pub fn new(preset: &ViolinPreset) -> Self {
        let lanes = preset
            .modes
            .chunks(8)
            .enumerate()
            .map(|(block, rows)| {
                let mut l = Lanes {
                    b0: ZERO,
                    a1: ZERO,
                    a2: ZERO,
                    s1: ZERO,
                    s2: ZERO,
                    y1: ZERO,
                    y2: ZERO,
                    rad: ZERO,
                    quad: ZERO,
                    depth: ZERO,
                    cos: [1.0; 8],
                    sin: ZERO,
                    dcos: [1.0; 8],
                    dsin: ZERO,
                    gain: [ZERO; 4],
                };
                for (k, &[f, q, y, rad]) in rows.iter().enumerate() {
                    let w = TAU * f / RATE;
                    let al = w.sin() / (2.0 * q);
                    l.b0[k] = y * al / (1.0 + al);
                    l.a1[k] = -2.0 * w.cos() / (1.0 + al);
                    l.a2[k] = (1.0 - al) / (1.0 + al);
                    l.rad[k] = rad;
                    l.quad[k] = 1.0 / (2.0 * w.sin());
                    // rates and phases of ndarray's engine, so that both paths turn together
                    let j = (block * 8 + k) as f64;
                    let d = preset.rotation_depth;
                    let (rate, phase, depth) = match preset.rotation {
                        Rotation::Still => (0.0, 0.0, 0.0),
                        Rotation::Golden => {
                            let g = (j * PHI).fract();
                            (0.25 * PHI.powf(4.5 * g), g, d)
                        }
                        Rotation::Locked => (0.25 * 2f64.powf(j % 4.0), (j % 4.0) / 4.0, d),
                    };
                    l.depth[k] = if f < 350.0 { 0.4 * depth } else { depth };
                    (l.sin[k], l.cos[k]) = (TAU * phase).sin_cos();
                    (l.dsin[k], l.dcos[k]) = (TAU * rate * SLOW as f64 / RATE).sin_cos();
                }
                l
            })
            .collect();
        Wood { lanes, tick: 0, work: 0.0 }
    }

    fn turn(&mut self) {
        let v = F64x8::from_array;
        let (es, ec) = (TAU * 0.35 / (PHI * PHI)).sin_cos();
        let (es, ec, one) = (F64x8::splat(es), F64x8::splat(ec), F64x8::splat(1.0));
        for l in &mut self.lanes {
            let (c, s, dc, ds) = (v(l.cos), v(l.sin), v(l.dcos), v(l.dsin));
            let (nc, ns) = (c * dc - s * ds, s * dc + c * ds);
            (l.cos, l.sin) = (nc.to_array(), ns.to_array());
            let (rad, dep, quad) = (v(l.rad), v(l.depth), v(l.quad));
            let (rc, rs) = (nc * ec - ns * es, ns * ec + nc * es);
            l.gain = [
                (rad * (one + dep * nc)).to_array(),
                (rad * dep * ns * quad).to_array(),
                (rad * (one + dep * rc)).to_array(),
                (rad * dep * rs * quad).to_array(),
            ];
        }
    }

    /// Push the bridge with `force` newtons for one sample. Returns what the wood
    /// radiates towards the two ears, in the units of the bowed path.
    pub fn push(&mut self, force: f64) -> [f64; 2] {
        if self.tick.is_multiple_of(SLOW) {
            self.turn();
        }
        self.tick += 1;
        let v = F64x8::from_array;
        let f = F64x8::splat(force);
        let zero = F64x8::splat(0.0);
        let (mut near, mut far, mut speed) = (zero, zero, zero);
        for l in &mut self.lanes {
            let d = v(l.b0) * f;
            let y = d + v(l.s1);
            l.s1 = (v(l.s2) - v(l.a1) * y).to_array();
            l.s2 = (zero - d - v(l.a2) * y).to_array();
            let (mid, quarter) = (v(l.y1), y - v(l.y2));
            near += v(l.gain[0]) * mid + v(l.gain[1]) * quarter;
            far += v(l.gain[2]) * mid + v(l.gain[3]) * quarter;
            speed += y;
            l.y2 = l.y1;
            l.y1 = y.to_array();
        }
        self.work += force * speed.reduce_sum() / RATE;
        [near.reduce_sum(), far.reduce_sum()]
    }

    /// Joules handed to the body since the start. A passive body can return part of
    /// what it was given, never more.
    pub fn work(&self) -> f64 {
        self.work
    }
}

/// Peak transverse force of an ideal bowed string at the bridge: a sawtooth of
/// height `impedance * speed / contact`. This is what makes a SID sawtooth and a
/// bow comparable in newtons.
pub fn helmholtz_force(impedance: f64, speed: f64, contact: f64) -> f64 {
    impedance * speed.abs() / contact
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::Rng;
    use crate::observe::{partial, rms};

    fn still() -> ViolinPreset {
        ViolinPreset { rotation: Rotation::Still, ..ViolinPreset::golden() }
    }

    #[test]
    fn the_body_never_gives_back_more_than_it_was_given() {
        let mut rng = Rng::new(3);
        for preset in [ViolinPreset::golden(), ViolinPreset::earthy()] {
            let mut wood = Wood::new(&preset);
            let mut least = f64::MAX;
            for i in 0..48_000 {
                let f = if i < 24_000 { rng.normal() } else { 0.0 };
                wood.push(f);
                least = least.min(wood.work());
            }
            assert!(least >= 0.0 && wood.work() > 0.0, "{least}");
        }
    }

    #[test]
    fn a_tap_rings_and_then_dies() {
        let mut wood = Wood::new(&still());
        let y: Vec<f64> = (0..96_000).map(|i| wood.push(if i == 0 { 1.0 } else { 0.0 })[0]).collect();
        assert!(rms(&y[..2400]) > 1e3 * rms(&y[72_000..]));
        assert!(y.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn a_strong_resonance_is_where_the_table_says() {
        // the loudest mode of the table against the two points a sixth of an octave away
        let preset = still();
        let m = preset
            .modes
            .iter()
            .filter(|m| m[0] > 200.0 && m[0] < 700.0)
            .max_by(|a, b| (a[2] * a[3]).abs().total_cmp(&(b[2] * b[3]).abs()));
        let f = m.unwrap()[0];
        let mut wood = Wood::new(&preset);
        let y: Vec<f64> = (0..48_000).map(|i| wood.push(if i == 0 { 1.0 } else { 0.0 })[0]).collect();
        let at = |f: f64| partial(&y, f).norm();
        assert!(at(f) > at(f * 1.122) && at(f) > at(f / 1.122), "{f}");
    }
}
