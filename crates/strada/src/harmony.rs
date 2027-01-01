//! The way a piece goes through its keys, found when all of it has been heard.
//!
//! [`crate::reader`] hears forwards and forgets; after a change of key it needs several
//! seconds to notice. With the whole recording at hand every second can be read from
//! what came before it and what comes after it. The path through the keys is the
//! likeliest one, where every change has its price.
//!
//! The bass is written down as steps above home. That is not the chord: a chord that
//! does not stand on its root is not recognised as such.

use crate::graph;
use crate::reader::{HOP, Heap, MODES, NEAR, Reader};
use lance_graph_contract::canonical_node::NodeRow;

/// Looks in a second.
const SECOND: usize = 100;
/// What is left of a second in the next one, to either side.
const KEEP: f64 = 0.82;
/// Price of a change of home or mode, as so much better fit over a second.
const CHANGE: f64 = 0.35;
/// What [`Reader`] keeps of a second.
const FADED: f64 = 0.904_837_418_035_959_6;

/// A stretch in one key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// First look and the one after the last.
    pub span: [usize; 2],
    /// Semitones above C.
    pub home: usize,
    /// Place in [`MODES`].
    pub mode: usize,
    /// How much better it fits than the next other pair, 0..1.
    pub sure: f64,
    /// The named states it resembles most.
    pub near: [u8; NEAR],
}

/// Somebody who listens to all of it.
#[derive(Default)]
pub struct Listener {
    reader: Reader,
    before: Heap,
    seconds: Vec<Heap>,
    bass: Vec<Option<u8>>,
}

/// What a recording does with its keys.
#[derive(Clone, Debug, Default)]
pub struct Harmony {
    /// In order, without gaps.
    pub sections: Vec<Section>,
    /// The bass of every look, a step above C, where one is heard.
    pub bass: Vec<Option<u8>>,
}

impl Listener {
    /// Looks heard so far.
    pub fn looks(&self) -> usize {
        self.bass.len()
    }

    /// Hear the next 10 ms.
    pub fn hear(&mut self, x: &[f32; HOP]) {
        self.reader.hear(x);
        self.bass.push(self.reader.bass().map(|b| b as u8));
        if self.bass.len().is_multiple_of(SECOND) {
            // what this second brought
            let mut new = self.reader.heap().clone();
            new.add(&self.before, -FADED);
            self.before = self.reader.heap().clone();
            self.seconds.push(new);
        }
    }

    /// Make sense of it.
    pub fn finish(self) -> Harmony {
        let n = self.seconds.len();
        // both sides of every second
        let mut around = self.seconds.clone();
        let (mut ahead, mut behind) = (Heap::default(), Heap::default());
        for t in 0..n {
            around[t].add(&behind, 1.0);
            behind.add(&self.seconds[t], 1.0);
            behind.fade(KEEP);
        }
        for t in (0..n).rev() {
            around[t].add(&ahead, 1.0);
            ahead.add(&self.seconds[t], 1.0);
            ahead.fade(KEEP);
        }
        let pairs = 12 * MODES.len();
        let mut best = vec![0.0f64; pairs];
        let mut from = vec![0u8; n * pairs];
        for (t, heap) in around.iter().enumerate() {
            let fit = heap.keys();
            let lead = (0..pairs).fold(0, |a, b| if best[b] > best[a] { b } else { a });
            let next: Vec<f64> = (0..pairs)
                .map(|k| {
                    let (stay, go) = (best[k], best[lead] - CHANGE);
                    from[t * pairs + k] = if stay >= go { k } else { lead } as u8;
                    stay.max(go) + fit.map_or(0.0, |f| f[k / MODES.len()][k % MODES.len()])
                })
                .collect();
            best = next;
        }
        let mut at = (0..pairs).fold(0, |a, b| if best[b] > best[a] { b } else { a });
        let mut path = vec![0; n];
        for t in (0..n).rev() {
            path[t] = at;
            at = usize::from(from[t * pairs + at]);
        }
        let mut sections = Vec::new();
        let mut first = 0;
        while first < n {
            let to = (first..n).find(|t| path[*t] != path[first]).unwrap_or(n);
            // all of it together
            let mut all = Heap::default();
            self.seconds[first..to].iter().for_each(|s| all.add(s, 1.0));
            let pair = (path[first] / MODES.len(), path[first] % MODES.len());
            if let Some(r) = all.at(Some(pair)) {
                let end = if to == n { self.bass.len() } else { to * SECOND };
                let (span, near) = ([first * SECOND, end], r.near.map(|n| n.0));
                sections.push(Section { span, home: r.home, mode: r.mode, sure: r.sure, near });
            }
            first = to;
        }
        Harmony { sections, bass: self.bass }
    }
}

impl Harmony {
    /// The bass under a stretch of looks, where one tone is there most of the time.
    pub fn under(&self, [from, to]: [usize; 2]) -> Option<u8> {
        let part = self.bass.get(from..to.min(self.bass.len()))?;
        let mut count = [0; 12];
        part.iter().flatten().for_each(|b| count[usize::from(*b)] += 1);
        let most = (0..12).max_by_key(|b| count[*b])?;
        (count[most] * 3 > part.len()).then_some(most as u8)
    }

    /// Write it into the rows of the same recording.
    pub fn write(&self, rows: &mut [NodeRow]) {
        let mut first = [0; 2]; // section and its first row
        for (i, row) in rows.iter_mut().enumerate().skip(1) {
            let Some(span) = graph::span(row) else { continue };
            let middle = usize::midpoint(span[0], span[1]);
            let Some(k) = self.sections.iter().position(|s| (s.span[0]..s.span[1]).contains(&middle)) else { continue };
            if first != [k, first[1]] || first[1] == 0 {
                first = [k, i];
            }
            graph::stands(row, &self.sections[k], self.under(span), first[1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RATE;
    use core::f64::consts::TAU;

    /// Chords of three voices above `home` in Hz, a second each.
    fn hear(piece: &[(f64, &[[i32; 3]], usize)]) -> Harmony {
        let mut l = Listener::default();
        let mut n = 0;
        for (home, chords, seconds) in piece {
            for second in 0..*seconds {
                let chord = chords[second % chords.len()];
                for _ in 0..SECOND {
                    l.hear(&core::array::from_fn(|i| {
                        let t = (n * HOP + i) as f64 / RATE;
                        let voice = |s: &i32| {
                            let hz = home * 2f64.powf(f64::from(*s) / 12.0);
                            (1..5).map(|k| (TAU * hz * f64::from(k) * t).sin() / f64::from(k)).sum::<f64>()
                        };
                        (0.1 * chord.iter().map(voice).sum::<f64>()) as f32
                    }));
                    n += 1;
                }
            }
        }
        l.finish()
    }

    const DORIAN: &[[i32; 3]] = &[[0, 15, 24], [5, 21, 24], [0, 19, 21], [10, 14, 17], [0, 15, 19]];
    const IONIAN: &[[i32; 3]] = &[[0, 16, 19], [5, 17, 21], [7, 14, 23], [0, 16, 24]];

    #[test]
    fn it_finds_where_the_key_changes() {
        // D Dorian, G Ionian a fourth higher, and back
        let h = hear(&[(146.83, DORIAN, 20), (196.0, IONIAN, 20), (146.83, DORIAN, 20)]);
        let keys: Vec<_> = h.sections.iter().map(|s| (s.home, MODES[s.mode].0)).collect();
        assert_eq!(keys, [(2, "Dorian"), (7, "Ionian"), (2, "Dorian")], "{:?}", h.sections);
        for (s, at) in h.sections[1..].iter().zip([2_000, 4_000]) {
            assert!(s.span[0].abs_diff(at) <= 300, "{:?}", s.span);
        }
        // the bass walks i IV i VII i
        let bass: Vec<_> = (0..5).map(|k| h.under([100 * k + 20, 100 * k + 95]).unwrap()).collect();
        assert_eq!(bass, [2, 7, 2, 0, 2]);
    }

    #[test]
    fn one_key_is_one_section_and_silence_is_none() {
        let h = hear(&[(174.61, IONIAN, 40)]);
        assert_eq!(h.sections.len(), 1, "{:?}", h.sections);
        assert_eq!((h.sections[0].home, h.sections[0].span), (5, [0, 4_000]));
        let mut l = Listener::default();
        (0..500).for_each(|_| l.hear(&[0.0; HOP]));
        let h = l.finish();
        assert!(h.sections.is_empty() && h.under([0, 500]).is_none());
    }

    #[test]
    fn a_line_alone_has_no_bass() {
        let h = hear(&[(293.66, &[[0, 0, 0], [4, 4, 4], [7, 7, 7]], 9)]);
        assert!(h.bass.iter().all(Option::is_none));
    }
}
