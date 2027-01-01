//! One room for everybody: thin single reflections that fade and darken.
//!
//! Same idea as the room behind ndarray's violin (no loop, so no pitch of its own),
//! but shared. Every player heard in the same air is what makes them stand together,
//! and it costs one room instead of three.

use crate::RATE;
use crate::motion::Rng;

const LINE: usize = 1 << 16;
/// Ends of the stretches in seconds, how far each follows the sound (darkness),
/// and its reflections per second.
const SPANS: [(f32, f32, f32); 4] =
    [(0.10, 0.50, 900.0), (0.28, 0.34, 500.0), (0.65, 0.22, 240.0), (1.30, 0.13, 130.0)];

/// A hall with a soft tail of a little over a second.
#[derive(Clone)]
pub struct Room {
    line: Vec<f32>,
    at: usize,
    taps: [[Vec<(u32, f32)>; 4]; 2],
    dark: [[f32; 4]; 2],
}

impl Room {
    /// The room belonging to `seed`.
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let taps = [(); 2].map(|()| {
            let mut t = 0.019f32;
            let mut power = 0.0;
            let mut spans: [Vec<(u32, f32)>; 4] = SPANS.map(|(end, _, dense)| {
                let mut v = Vec::new();
                while t < end {
                    let swell = ((t - 0.019) / 0.03).min(1.0);
                    // fewer reflections later on, each a little stronger to make up for it
                    let g = swell * (-6.91 * t / 1.25).exp() * (900.0 / dense).sqrt();
                    let g = if rng.uniform() < 0.5 { -g } else { g };
                    v.push(((t * RATE as f32) as u32, g));
                    power += g * g;
                    t += (0.3 + 1.4 * rng.uniform() as f32) / dense;
                }
                v
            });
            for x in spans.iter_mut().flatten() {
                x.1 /= power.sqrt();
            }
            spans
        });
        Room { line: vec![0.0; LINE], at: 0, taps, dark: [[0.0; 4]; 2] }
    }

    /// One sample in, what comes back from the walls out. Unit energy gain.
    pub fn run(&mut self, x: f64) -> [f64; 2] {
        self.at = (self.at + 1) & (LINE - 1);
        self.line[self.at] = x as f32;
        let mut out = [0.0; 2];
        for (ear, o) in out.iter_mut().enumerate() {
            let mut y = 0.0;
            for (span, &(_, open, _)) in SPANS.iter().enumerate() {
                let sum: f32 = self.taps[ear][span]
                    .iter()
                    .map(|&(d, g)| g * self.line[self.at.wrapping_sub(d as usize) & (LINE - 1)])
                    .sum();
                self.dark[ear][span] += open * (sum - self.dark[ear][span]);
                y += self.dark[ear][span];
            }
            *o = f64::from(y);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tail_is_late_soft_and_over_in_time() {
        let mut room = Room::new(1);
        let y: Vec<[f64; 2]> = (0..96_000).map(|i| room.run(if i == 0 { 1.0 } else { 0.0 })).collect();
        let energy = |a: usize, b: usize| y[a..b].iter().map(|s| s[0] * s[0]).sum::<f64>();
        assert_eq!(energy(0, 900), 0.0);
        assert!(energy(900, 14_400) > 20.0 * energy(33_600, 48_000));
        assert!(energy(72_000, 96_000) < 1e-9);
        // the two ears hear different walls
        assert!(y.iter().any(|s| (s[0] - s[1]).abs() > 1e-3));
    }
}
