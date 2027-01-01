//! A line as motion and not as slices.
//!
//! What a note does is predicted from a few places on the way: where it is there and how
//! fast it moves. Between two of them runs the cubic that leaves the one and arrives at
//! the other with these speeds, as between the keyframes of an animation. The places lie
//! where the prediction would miss most, as a codec spends its bits where motion alone
//! does not explain the picture.
//!
//! On two old recordings three such places say more about the pitch of a note than six
//! means, in ten bytes instead of twelve; see the notes.

/// A line that was kept, over its own length.
#[derive(Clone, Debug, PartialEq)]
pub enum Curve {
    /// Means of equal parts.
    Steps(Vec<f64>),
    /// Places in looks, what is there, and how it moves in one look.
    Motion(Vec<[f64; 3]>),
}

impl Curve {
    /// The value at `u`, from 0 to 1, of a note that had `looks`.
    pub fn at(&self, u: f64, looks: usize) -> f64 {
        match self {
            Curve::Steps(parts) => {
                let x = (u * parts.len() as f64 - 0.5).clamp(0.0, (parts.len() - 1) as f64);
                let i = (x as usize).min(parts.len().saturating_sub(2));
                parts[i] + (x - i as f64) * (parts.get(i + 1).unwrap_or(&parts[i]) - parts[i])
            }
            Curve::Motion(nodes) => {
                let t = (u * looks as f64 - 0.5).clamp(0.0, looks.max(1) as f64 - 1.0);
                let i = nodes.iter().rposition(|n| n[0] <= t).unwrap_or(0);
                let Some(&[to, v1, d1]) = nodes.get(i + 1) else { return nodes[i][1] };
                let [from, v0, d0] = nodes[i];
                let w = shares((t - from) / (to - from), to - from);
                w[0] * v0 + w[1] * d0 + w[2] * v1 + w[3] * d1
            }
        }
    }

    /// `N` values at the middles of equal parts.
    pub fn parts<const N: usize>(&self, looks: usize) -> [f64; N] {
        core::array::from_fn(|i| self.at((i as f64 + 0.5) / N as f64, looks))
    }

    /// The motion of `line`, one value a look, with at most `nodes` places.
    pub fn motion(line: &[f64], nodes: usize) -> Curve {
        let last = line.len().saturating_sub(1);
        if last == 0 {
            return Curve::Motion(vec![[0.0, line.first().copied().unwrap_or(0.0), 0.0]]);
        }
        let mut places = vec![0, last];
        let mut best = fit(line, &places);
        while places.len() < nodes {
            let tries = places.windows(2).filter(|w| w[1] - w[0] >= 5).flat_map(|w| {
                let (a, n) = (w[0] + 2, w[1] - w[0] - 4);
                (0..=n.min(8)).map(move |k| a + k * n / n.clamp(1, 8))
            });
            let found = tries
                .map(|m| {
                    let mut p = places.clone();
                    p.insert(p.partition_point(|x| *x < m), m);
                    (fit(line, &p), p)
                })
                .min_by(|a, b| a.0.0.total_cmp(&b.0.0));
            let Some((new, p)) = found else { break };
            (best, places) = (new, p);
        }
        Curve::Motion(best.1)
    }
}

/// How much value and speed on either side count, at `u` of a way of `h` looks.
fn shares(u: f64, h: f64) -> [f64; 4] {
    let (u2, u3) = (u * u, u * u * u);
    [2.0 * u3 - 3.0 * u2 + 1.0, (u3 - 2.0 * u2 + u) * h, 3.0 * u2 - 2.0 * u3, (u3 - u2) * h]
}

/// Values and speeds at these places that come closest to the line, and by how much they
/// miss it.
fn fit(line: &[f64], places: &[usize]) -> (f64, Vec<[f64; 3]>) {
    let n = 2 * places.len();
    let mean = line.iter().sum::<f64>() / line.len() as f64;
    let (mut a, mut b) = (vec![vec![0.0; n]; n], vec![0.0; n]);
    let row = |t: usize| {
        let i = (places.partition_point(|p| *p <= t) - 1).min(places.len() - 2);
        let h = (places[i + 1] - places[i]) as f64;
        (2 * i, shares((t - places[i]) as f64 / h, h))
    };
    for (t, x) in line.iter().enumerate() {
        let (at, w) = row(t);
        for j in 0..4 {
            b[at + j] += w[j] * (x - mean);
            for k in 0..4 {
                a[at + j][at + k] += w[j] * w[k];
            }
        }
    }
    // as good as nothing, and enough for a line of two looks
    (0..n).for_each(|i| a[i][i] += 1e-6);
    for i in 0..n {
        let (above, below) = a.split_at_mut(i + 1);
        for (k, r) in below.iter_mut().enumerate() {
            let f = r[i] / above[i][i];
            (i..n).for_each(|j| r[j] -= f * above[i][j]);
            b[i + 1 + k] -= f * b[i];
        }
    }
    for i in (0..n).rev() {
        let known: f64 = (i + 1..n).map(|j| a[i][j] * b[j]).sum();
        b[i] = (b[i] - known) / a[i][i];
    }
    let miss = line.iter().enumerate().map(|(t, x)| {
        let (at, w) = row(t);
        (x - mean - (0..4).map(|j| w[j] * b[at + j]).sum::<f64>()).powi(2)
    });
    (miss.sum(), places.iter().enumerate().map(|(i, p)| [*p as f64, mean + b[2 * i], b[2 * i + 1]]).collect())
}

/// A speed as a byte: sign, four bits of exponent and three of mantissa, so that slow and
/// fast motion are both true to an eighth. `least` is the slowest that is not rest.
pub fn speed_to(x: f64, least: f64) -> u8 {
    let size = x.abs() / least;
    if size.is_nan() || size < 0.5 {
        return 0;
    }
    let steps = (8.0 * (size.max(1.0) / 2f64.powf(size.max(1.0).log2().floor())) - 8.0).round() as i32;
    let code = (8 * (size.max(1.0).log2().floor() as i32 + 1) + steps).min(127);
    code as u8 | u8::from(x < 0.0) << 7
}

/// And back.
pub fn speed_from(b: u8, least: f64) -> f64 {
    let (exponent, steps) = (i32::from(b >> 3 & 15), f64::from(b & 7));
    if exponent == 0 {
        return 0.0;
    }
    let size = least * 2f64.powi(exponent - 1) * (1.0 + steps / 8.0);
    if b >> 7 == 1 { -size } else { size }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(line: &[f64], c: &Curve) -> f64 {
        let n = line.len();
        let miss = line.iter().enumerate().map(|(t, x)| (x - c.at((t as f64 + 0.5) / n as f64, n)).powi(2));
        (miss.sum::<f64>() / n as f64).sqrt()
    }

    #[test]
    fn four_places_follow_a_glide_that_six_means_blur() {
        // a tone, a slide up of a fourth in 80 ms, and a tone
        let line: Vec<f64> = (0..60)
            .map(|t| {
                69.0 + 5.0 * {
                    let u = ((f64::from(t) - 22.0) / 8.0).clamp(0.0, 1.0);
                    u * u * (3.0 - 2.0 * u)
                }
            })
            .collect();
        let steps = Curve::Steps((0..6).map(|i| line[10 * i..10 * i + 10].iter().sum::<f64>() / 10.0).collect());
        let (a, b) = (rms(&line, &Curve::motion(&line, 4)), rms(&line, &steps));
        assert!(a < 0.3 * b && b > 0.3, "{a} {b}");
    }

    #[test]
    fn lines_of_any_length_come_back() {
        for n in 1..30 {
            let line: Vec<f64> = (0..n).map(|t| 60.0 + 0.1 * f64::from(t)).collect();
            assert!(rms(&line, &Curve::motion(&line, 3)) < 1e-3, "{n}");
        }
    }

    #[test]
    fn a_speed_is_true_to_an_eighth_and_rest_stays_rest() {
        let least = 1.0 / 1024.0;
        assert_eq!(speed_from(speed_to(0.0, least), least), 0.0);
        let mut x = 1.1 * least;
        while x < 25.0 {
            for v in [x, -x] {
                let again = speed_from(speed_to(v, least), least);
                assert!((again / v - 1.0).abs() < 0.07, "{v} {again}");
            }
            x *= 1.17;
        }
        assert!(speed_from(speed_to(1e9, least), least) > 25.0);
    }
}
