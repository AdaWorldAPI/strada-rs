//! Movement of a limb: a goal reached through four equal lags.
//!
//! The curve is the one offered on EXO-667 (comment 3b85046a) and used inside
//! ndarray's player, which keeps it private. Here it runs live: a goal may arrive
//! at any millisecond.

/// Lag time constants in a 10-90 % rise through four equal lags.
const RISE: f64 = 6.680_78 - 1.744_77;

/// One motor channel.
#[derive(Clone, Copy, Debug)]
pub struct Limb {
    goal: f64,
    gap: [f64; 4],
    tau: f64,
}

impl Limb {
    /// A limb at rest.
    pub fn new(at: f64) -> Self {
        Limb { goal: at, gap: [0.0; 4], tau: 0.01 }
    }

    /// Head for `goal`, taking `rise` seconds from 10 to 90 % of the way.
    pub fn go(&mut self, goal: f64, rise: f64) {
        for g in &mut self.gap {
            *g += self.goal - goal;
        }
        self.goal = goal;
        self.tau = (rise / RISE).max(1e-4);
    }

    /// Where the limb is heading.
    pub fn goal(&self) -> f64 {
        self.goal
    }

    /// Advance by one millisecond and return the new place.
    pub fn step(&mut self) -> f64 {
        let a = (1e-3 / self.tau).min(60.0);
        let e = (-a).exp();
        let g = self.gap;
        self.gap = [
            g[0] * e,
            (g[1] + g[0] * a) * e,
            (g[2] + g[1] * a + g[0] * a * a / 2.0) * e,
            (g[3] + g[2] * a + g[1] * a * a / 2.0 + g[0] * a * a * a / 6.0) * e,
        ];
        self.goal + self.gap[3]
    }
}

/// Small seeded generator (splitmix64).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator that repeats itself for the same seed.
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// Uniform in 0..1.
    pub fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Roughly normal, mean 0 and spread 1.
    pub fn normal(&mut self) -> f64 {
        (0..12).map(|_| self.uniform()).sum::<f64>() - 6.0
    }
}

/// Slow unsteadiness, always pulled back to zero.
#[derive(Clone, Debug)]
pub struct Drift {
    keep: f64,
    kick: f64,
    at: f64,
}

impl Drift {
    /// Wanders by about `size`, forgetting itself after `seconds`.
    pub fn new(seconds: f64, size: f64) -> Self {
        let keep = (-1e-3 / seconds).exp();
        Drift { keep, kick: size * (1.0 - keep * keep).sqrt(), at: 0.0 }
    }

    /// Advance by one millisecond.
    pub fn step(&mut self, rng: &mut Rng) -> f64 {
        self.at = self.at * self.keep + self.kick * rng.normal();
        self.at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limb_rises_in_the_asked_time_without_overshoot() {
        let mut limb = Limb::new(0.0);
        limb.go(1.0, 0.1);
        let path: Vec<f64> = (0..400).map(|_| limb.step()).collect();
        let at = |v: f64| path.iter().position(|&x| x >= v).unwrap() as f64 * 1e-3;
        assert!((at(0.9) - at(0.1) - 0.1).abs() < 0.003);
        assert!(path.iter().all(|&x| (0.0..=1.0 + 1e-12).contains(&x)));
        // the same goal told again changes nothing
        let mut twice = Limb::new(0.0);
        twice.go(1.0, 0.1);
        for x in &path {
            twice.go(1.0, 0.1);
            assert!((twice.step() - x).abs() < 1e-12);
        }
    }
}
