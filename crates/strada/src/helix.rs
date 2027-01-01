//! Place and residue, as lance-graph's `helix` writes them in six bytes.
//!
//! The place is the tempered pitch. The residue is what the place does not say: how far
//! beside it the note stands, and on which side. Above and below are the two halves of
//! a sphere. This is `helix::ResidueEncoder::new(4096).encode_signed`, taken over
//! because that crate can only be built beside its own checkout of ndarray; a fixture
//! written by the original holds this copy to it.

const TOTAL: f64 = 4096.0;
const GAMMA: f64 = core::f64::consts::EULER_GAMMA;
const LN_17: f64 = 2.833_213_344_056_216;

/// Rim radius, aligned the way the original does it.
fn aligned(r: f64, share: f64) -> f64 {
    let s = r.min(1.0 - 1e-9);
    2.0 * ((1.0 + s).ln() - (1.0 - s).ln()) + GAMMA * (share - LN_17)
}

fn residue(n: f64) -> f64 {
    aligned(((n + 0.5) / TOTAL).sqrt(), n / TOTAL)
}

/// Six bytes: rim of the place, rim of the residue, version, side and lift, azimuth.
/// `beside` is -1..1, the whole way to the neighbouring place's border.
pub fn signed(place: u8, beside: f64) -> [u8; 6] {
    let n = (beside.abs() * (TOTAL - 1.0)).round().min(TOTAL - 1.0);
    code(place, n, beside >= 0.0)
}

fn code(place: u8, n: f64, above: bool) -> [u8; 6] {
    let (lo, hi) = (residue(0.0), residue((TOTAL * 0.99).floor()));
    let pad = 0.05 * (hi - lo);
    let (lo, hi) = (lo - pad, hi + pad);
    let bucket = |v: f64| ((v - lo) / (hi - lo) * 256.0).floor().clamp(0.0, 255.0) as u8;
    let start = f64::from(place % 17) / 17.0;
    let lift = ((1.0 - (n + 0.5) / TOTAL).sqrt() * 127.0).round() as u8;
    let turn = (n * core::f64::consts::GOLDEN_RATIO).rem_euclid(core::f64::consts::TAU);
    let [a, b] = ((turn / core::f64::consts::TAU * 65536.0) as u16).to_le_bytes();
    [bucket(aligned(start, start)), bucket(residue(n)), 0, if above { 128 + lift } else { 127 - lift }, a, b]
}

#[cfg(test)]
mod tests {
    #[test]
    fn six_bytes_are_those_of_the_original() {
        let all = include_bytes!("../../../fixtures/helix.bin").as_chunks::<10>().0;
        assert_eq!(all.len(), 128);
        for &[place, a, b, above, six @ ..] in all {
            let n = f64::from(u16::from_le_bytes([a, b]));
            assert_eq!(super::code(place, n, above == 1), six, "{place} {n} {above}");
        }
    }
}
