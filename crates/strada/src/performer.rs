//! How somebody plays, apart from what they play.
//!
//! Read from the rows of one piece and given to the rows of another: vibrato, how
//! loudness moves through short and through long notes, how far below or above a pitch
//! a stroke arrives, and how wide loudness ranges over the piece. The other piece keeps
//! its notes, their order and their lengths.
//!
//! Timing is not carried over. What a performer does with time can only be seen against
//! a score, and a recording comes without one.

use crate::graph::{Kept, kept, span, spoken};
use crate::lift::{Sung, Track};
use crate::sid::Clock;
use lance_graph_contract::canonical_node::NodeRow;

/// What is carried over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Performer {
    /// Notes this was read from, and those of them long enough to tell a vibrato.
    pub notes: [usize; 2],
    /// Share of those that had one.
    pub swings: f64,
    /// Hz and cents of their vibrato.
    pub vibrato: [f64; 2],
    /// Loudness through a short and through a long note, in dB from its mean.
    pub shape: [[f64; 12]; 2],
    /// Where a stroke arrives, in cents from the middle of the note.
    pub arrives: f64,
    /// Spread of the notes' loudness in dB.
    pub range: f64,
}

/// Looks from which a note counts as long.
const LONG: usize = 35;

fn middle(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}

fn spread(v: &[f64]) -> f64 {
    let m = mean(v);
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len().max(1) as f64).sqrt()
}

impl Kept {
    fn six(&self) -> [f64; 6] {
        self.line.parts(self.looks)
    }

    fn twelve(&self) -> [f64; 12] {
        self.level.parts(self.looks)
    }
}

fn notes(rows: &[NodeRow]) -> Vec<(usize, Kept)> {
    rows.iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, r)| Some((span(r)?, kept(r, i)?)))
        .map(|([a, b], k)| (b - a, k))
        .collect()
}

impl Performer {
    /// Listen to somebody.
    pub fn of(rows: &[NodeRow]) -> Self {
        let all = notes(rows);
        let told: Vec<[f64; 3]> = all.iter().filter_map(|(_, k)| k.vibrato).collect();
        let moved: Vec<_> = told.iter().filter(|v| v[1] > 0.0).collect();
        let shape = [false, true].map(|long| {
            let of: Vec<_> = all.iter().filter(|(n, _)| (*n >= LONG) == long).collect();
            core::array::from_fn(|i| middle(of.iter().map(|(_, k)| k.twelve()[i] - mean(&k.twelve())).collect()))
        });
        let strokes = all.iter().filter(|(n, k)| k.stroke && *n >= 18);
        // a leap inside what was taken for one note is not an arrival
        let arrivals = strokes.map(|(_, k)| 100.0 * (k.six()[0] - middle(k.six().to_vec()))).filter(|c| c.abs() < 60.0);
        Performer {
            notes: [all.len(), told.len()],
            swings: moved.len() as f64 / told.len().max(1) as f64,
            vibrato: [0, 1].map(|i| middle(moved.iter().map(|v| v[i]).collect())),
            shape,
            arrives: middle(arrivals.collect()),
            range: spread(&all.iter().map(|(_, k)| mean(&k.twelve())).collect::<Vec<_>>()),
        }
    }

    /// Play something else like that.
    pub fn play(&self, rows: &[NodeRow]) -> Vec<NodeRow> {
        let all = notes(rows);
        let level: Vec<f64> = all.iter().map(|(_, k)| mean(&k.twelve())).collect();
        let (usual, own) = (mean(&level), spread(&level));
        // high notes carry the phrase where the piece itself has no loudness to range over
        let high: Vec<f64> = all.iter().map(|(_, k)| mean(&k.six())).collect();
        let (centre, reach) = (mean(&high), spread(&high).max(1e-6));
        let mut out = vec![rows[0]];
        for (i, (row, (n, k))) in rows[1..].iter().zip(&all).enumerate() {
            let pitch = middle(k.six().to_vec());
            let mut line = [pitch; 6];
            if k.stroke {
                line[0] += self.arrives / 100.0;
            }
            let stands = if own > 1.0 { (level[i] - usual) / own } else { (high[i] - centre) / reach };
            let base = usual + self.range * stands.clamp(-2.0, 2.0);
            let shape = self.shape[usize::from(*n >= LONG)];
            let vibrato = (self.swings > 0.25).then_some(self.vibrato);
            out.push(spoken(row, line, shape.map(|s| base + s), vibrato));
        }
        out
    }
}

/// The melody of Starwake, 128 notes, as the game's own frequency words for a PAL chip.
/// Every note is as long as the others and as loud, the way the machine plays it.
pub fn starwake(looks: usize) -> Track {
    let words = include_bytes!("../../../fixtures/starwake.words").as_chunks::<2>().0;
    let note = |w: &[u8; 2]| {
        let hz = Clock::Pal.pitch(u16::from_le_bytes(*w)) as f32;
        (0..looks).map(move |t| Sung { hz, level: -6.0, bright: 0.2, clear: 1.0, stroke: t == 0 })
    };
    Track { sung: words.iter().flat_map(note).collect(), picture: Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph;
    use crate::passage::Passage;
    use crate::recall::{Feeling, recall};
    use core::f64::consts::TAU;

    /// Somebody with a vibrato of their own who swells through long notes and arrives
    /// from below.
    fn somebody(depth: f64) -> Vec<NodeRow> {
        let notes = [(69.0, 60), (71.0, 20), (72.0, 64), (76.0, 20), (74.0, 70), (69.0, 20), (67.0, 60), (65.0, 20)];
        let sung = notes.iter().enumerate().flat_map(|(i, &(m, n))| {
            (0..n).map(move |t| {
                let u = f64::from(t) / f64::from(n);
                let cents = depth * (TAU * 5.0 * f64::from(t) / 100.0).sin() - 40.0 * (-f64::from(t) / 4.0).exp();
                Sung {
                    hz: (440.0 * 2f64.powf((m + cents / 100.0 - 69.0) / 12.0)) as f32,
                    level: (-10.0 + 6.0 * (u * 0.5 * TAU).sin() - 1.5 * (i % 4) as f64) as f32,
                    bright: 0.2,
                    clear: 1.0,
                    stroke: t == 0,
                }
            })
        });
        graph::rows(&Passage::new(Track { sung: sung.collect(), picture: Vec::new() }))
    }

    #[test]
    fn a_vibrato_of_three_cents_is_kept() {
        // at 220 Hz a 16 bit float with 8 bits of precision has steps of 8 cents
        let sung = (0..100)
            .map(|t| 3.0 * (TAU * 5.0 * f64::from(t) / 100.0).sin())
            .map(|c| Sung { hz: (220.0 * 2f64.powf(c / 1200.0)) as f32, clear: 1.0, ..Sung::default() })
            .collect();
        let track = Track { sung, picture: Vec::new() };
        let (again, _) = recall(&graph::rows(&Passage::new(track.clone())), &Feeling::default()).unwrap();
        let off = |s: &Sung, t: &Sung| f64::from(1200.0 * (s.hz / t.hz).log2()).powi(2);
        let rms = (track.sung.iter().zip(&again.sung).map(|(a, b)| off(a, b)).sum::<f64>() / 100.0).sqrt();
        assert!(rms < 0.5, "{rms}");
    }

    #[test]
    fn another_piece_keeps_its_notes_and_takes_the_manner() {
        let one = Performer::of(&somebody(15.0));
        assert!((one.vibrato[0] - 5.0).abs() < 0.3 && (one.vibrato[1] - 15.0).abs() < 2.5, "{one:?}");
        assert!(one.arrives < -5.0 && one.shape[1][6] > one.shape[1][0] + 3.0, "{one:?}");
        let melody = graph::rows(&Passage::new(starwake(40)));
        let hers = one.play(&melody);
        let (a, b) = (notes(&melody), notes(&hers));
        assert_eq!((a.len(), b.len()), (128, 128));
        for (x, y) in a.iter().zip(&b) {
            assert!(
                x.0 == y.0
                    && x.1.stroke == y.1.stroke
                    && (middle(x.1.six().to_vec()) - middle(y.1.six().to_vec())).abs() < 0.02
            );
        }
        // read back from the other piece it is the same manner
        let again = Performer::of(&hers);
        assert!(
            (again.vibrato[1] - one.vibrato[1]).abs() < 1.0 && (again.arrives - one.arrives).abs() < 2.0,
            "{again:?}"
        );
        // the control: somebody who plays straight teaches no vibrato
        let straight = Performer::of(&Performer::of(&somebody(0.0)).play(&melody));
        assert_eq!((straight.swings, straight.vibrato[1]), (0.0, 0.0));
    }
}
