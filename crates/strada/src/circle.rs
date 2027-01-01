//! Twelve pure fifths, seven octaves, and what is left over.

/// The Pythagorean comma, `3^12 / 2^19`.
pub const COMMA: f64 = 531_441.0 / 524_288.0;

/// How the circle is walked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fifths {
    /// 3:2, which does not return.
    Pure,
    /// 2^(7/12), which does.
    Tempered,
}

impl Fifths {
    /// The size of one fifth.
    pub fn ratio(self) -> f64 {
        match self {
            Fifths::Pure => 1.5,
            Fifths::Tempered => 2f64.powf(7.0 / 12.0),
        }
    }

    /// Ratio to the start after `n` fifths, folded down by whole octaves into the
    /// octave where `n` tempered fifths would be.
    pub fn folded(self, n: i32) -> f64 {
        self.ratio().powi(n) / 2f64.powi((7 * n).div_euclid(12))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_circle_closes_only_when_tempered() {
        assert_eq!(COMMA, 1.5f64.powi(12) / 128.0);
        assert!((220.0 * Fifths::Pure.folded(12) - 223.001_518).abs() < 1e-6);
        assert!((220.0 * COMMA - 220.0 - 3.001_518).abs() < 1e-6);
        assert!((1200.0 * COMMA.log2() - 23.46).abs() < 0.001);
        assert!((Fifths::Tempered.folded(12) - 1.0).abs() < 1e-12);
        for n in 0..12 {
            for f in [Fifths::Pure, Fifths::Tempered] {
                assert!((1.0..2.0).contains(&f.folded(n)), "{n}");
            }
        }
    }
}
