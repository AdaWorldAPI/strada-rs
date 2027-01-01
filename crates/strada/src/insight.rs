//! Playing with the music's own reasons: theory, method, feeling.
//!
//! [`crate::reason`] knows the whole score, so the hand can know what is coming, as a player
//! does who has practised. A resolution is prepared before it comes: the tempo leans in and
//! gives way. An ascent grows from its first tone. A deception drops to almost nothing. One
//! voice alone is free in time; all voices in one tone get everything there is. How far she
//! leans depends on how sure she is ([`crate::belief`]), and the state out of the 219 colours
//! it: arousal the tempo, dominance the force, brightness and sacredness the stops.
//!
//! These rules are this instrument's reading of common practice. Nobody has compared them with
//! recordings of players.

use crate::band::*;
use crate::belief::{self, Belief, NEXT};
use crate::reason::{Kind, Reason};
use lance_graph_contract::qualia_profile::named;

/// How one beat is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Factor on the tempo.
    pub pace: f32,
    /// Factor on the loudness.
    pub swell: f32,
    /// Organ stops.
    pub stops: u16,
}

impl Touch {
    /// As written.
    pub const PLAIN: Touch = Touch { pace: 1.0, swell: 1.0, stops: EIGHT | FOUR };
}

/// From one stop to nearly all of them.
const LADDER: [u16; 7] = [
    EIGHT | FOUR,
    EIGHT | FOUR | TWO,
    SIXTEEN | EIGHT | FOUR | TWELFTH | TWO,
    PLENUM,
    PLENUM | TRUMPET,
    PLENUM | TRUMPET | TROMBONE,
    PLENUM | TRUMPET | TROMBONE | CLARION | BOMBARDE,
];

/// How sure she is that what this beat wants will come, 0..1.
pub fn sure(r: &Reason, beliefs: &[Belief]) -> Vec<f32> {
    let mut out = vec![0.15; r.beats.len()];
    for (beat, row) in belief::placed(&r.beats) {
        if let Some(b) = belief::expect(beliefs, &row) {
            out[beat] = b.likely as f32;
        }
    }
    out
}

/// A touch for every beat.
pub fn touches(r: &Reason, beliefs: &[Belief]) -> Vec<Touch> {
    let n = r.beats.len();
    let sure = sure(r, beliefs);
    let (mut pace, mut level, mut add, mut only) = (vec![1.0f64; n], vec![0.0f64; n], vec![0u16; n], vec![0u16; n]);
    // the tension of the next two bars is already in the hand
    let ahead = |b: usize| {
        let w = &r.beats[b..(b + 8).min(n)];
        w.iter().map(|x| x.tension).sum::<f64>() / w.len() as f64
    };
    let calm: f64 = (0..n).map(ahead).sum::<f64>() / n.max(1) as f64;
    for (b, l) in level.iter_mut().enumerate() {
        *l = 9.0 * (ahead(b) - calm) + 2.0 * (r.beats[b].tension - ahead(b));
    }
    for m in &r.moments {
        let (from, to) = (m.span[0] / r.split, (m.span[1] / r.split).min(n));
        if from >= n || from >= to {
            continue;
        }
        let long = (to - from) as f64;
        // what the state adds to the technique, each axis against the middle of all
        let axis = |i: usize, mean: f64| named(m.state).map_or(0.0, |q| f64::from(q.pcs[i]) / 100.0 - mean);
        let (aroused, strong, bright, sacred) = (axis(1, 0.36), axis(2, 0.56), axis(4, 0.57), axis(9, 0.45));
        let before = from.saturating_sub(1);
        match m.kind {
            // the surer, the more it leans in
            Kind::Expect => {
                let lean = 2.5 * (f64::from(sure[from]) - 0.10);
                pace[to - 1] *= 1.0 - 0.07 * lean.clamp(0.0, 0.6);
                level[to - 1] += 2.0 * lean.max(0.0);
            }
            Kind::Suspend => {
                pace[from] *= 0.94;
                level[from] += 1.5;
            }
            Kind::Resolve => level[from] -= 1.0,
            Kind::Deceive => {
                // the floor is gone: a moment of time, and quiet
                pace[from] *= 0.86;
                (from..(from + 3).min(n)).for_each(|b| level[b] -= 4.0 - (b - from) as f64);
                only[from] |= CELESTE | FOUR;
            }
            Kind::Release => {
                pace[before] *= 0.86;
                pace[from] *= 0.92;
                (from..to).for_each(|b| level[b] -= 1.5 * (b - from) as f64 / long);
            }
            Kind::Ascend => {
                for b in from..to {
                    let u = (b - from + 1) as f64 / long;
                    pace[b] *= 1.0 + 0.06 * u;
                    level[b] += 5.0 * u;
                    add[b] |= if u > 0.6 { TWO | MIXTURE } else { TWO };
                }
                pace[to - 1] *= 0.88;
            }
            Kind::Depart => {
                // other ground, another colour
                (from..(from + 4).min(n)).for_each(|b| add[b] |= GALLERY);
                level[from] -= 1.0;
            }
            Kind::Reunion => {
                pace[before] *= 0.80;
                (from..(from + 8).min(n)).for_each(|b| level[b] += 5.0 - 0.5 * (b - from) as f64);
            }
            Kind::Union => {
                (from..to).for_each(|b| (only[b], level[b]) = (TUTTI, level[b] + 4.0));
                pace[from] *= 0.90;
            }
            Kind::Freedom => {
                for b in from..to {
                    // it hesitates, runs, and comes to rest
                    let u = (b - from) as f64 / long;
                    pace[b] *= 0.86 + 0.34 * (core::f64::consts::PI * u.powf(0.8)).sin();
                    level[b] -= 4.0;
                    only[b] |= if sacred > 0.1 { CELESTE | HUMMINGBIRD } else { EIGHT | HUMMINGBIRD };
                }
            }
            Kind::Stand => (from..to).for_each(|b| {
                level[b] += 4.0 * (b - from) as f64 / long;
                add[b] |= SIXTEEN | IMAGINED;
            }),
            Kind::Answer => (from..to).for_each(|b| add[b] |= GALLERY),
        }
        for b in from..to {
            pace[b] *= 1.0 + 0.05 * aroused;
            level[b] += 2.0 * strong;
            if bright > 0.15 {
                add[b] |= TWELFTH | TWO;
            }
        }
    }
    // the end
    if n > 4 {
        pace[n - 2] *= 0.88;
        pace[n - 1] *= 0.70;
        level[n - 1] += 2.0;
    }
    let mut out = Vec::with_capacity(n);
    let (mut hand, mut rung, mut since) = (level.first().copied().unwrap_or(0.0), 1usize, 0);
    for b in 0..n {
        // loudness moves quickly, stops are drawn at most once a bar
        hand += 0.6 * (level[b] - hand);
        let want = (2.0 + 0.55 * hand).round().clamp(0.0, 6.0) as usize;
        since += 1;
        if want != rung && since >= 4 {
            (rung, since) = (want, 0);
        }
        let stops = if only[b] != 0 { only[b] } else { LADDER[rung] | add[b] };
        let swell = 10f64.powf(hand.clamp(-7.0, 4.0) / 20.0);
        out.push(Touch { pace: pace[b].clamp(0.55, 1.3) as f32, swell: swell as f32, stops });
    }
    out
}

/// What is known from all concerts but number `but`, so that she has not heard the piece
/// she is asked about.
pub fn learnt(but: Option<usize>) -> Vec<Belief> {
    let pieces: Vec<_> = crate::score::CONCERTS
        .iter()
        .enumerate()
        .filter(|c| Some(c.0) != but)
        .map(|(_, c)| belief::rows(&crate::reason::think(&c.score()).beats))
        .collect();
    belief::learn(&pieces, NEXT, 3)
}

/// What [`learnt`] says for every concert left out in turn, and last for none, made by
/// `examples/belief.rs`: thinking all of them through takes too long while music plays.
static KEPT: &[u8] = include_bytes!("../scores/beliefs.bin");

/// [`learnt`] as it was kept.
pub fn known(but: Option<usize>) -> Vec<Belief> {
    let mut rest = KEPT;
    let mut nth = but.unwrap_or(crate::score::CONCERTS.len());
    while let Some((head, tail)) = rest.split_first_chunk::<2>() {
        let (these, after) = tail.split_at(usize::from(u16::from_le_bytes(*head)) * belief::BYTES);
        if nth == 0 {
            return these.as_chunks::<{ belief::BYTES }>().0.iter().map(Belief::from_bytes).collect();
        }
        (nth, rest) = (nth - 1, after);
    }
    Vec::new()
}

/// Everything there is to say about a piece, for somebody who reads along. A line each, its
/// fields parted by tabs: first how often the dominants got what they wanted, then `beat`
/// with what it is, its tension, its key and what other pieces do here, then `moment` with
/// its steps, its name, its reason and its state.
pub fn told(r: &Reason, beliefs: &[Belief]) -> String {
    use core::fmt::Write;
    let t = r.tally;
    let share = |n: usize| 100 * n / t.asked.max(1);
    let mut s = format!("tally\t{}\t{}\t{:.0}\n", t.asked, share(t.came), 100.0 * t.chance);
    let rows = belief::placed(&r.beats);
    let mut row = rows.iter().peekable();
    for (i, b) in r.beats.iter().enumerate() {
        let mut others = String::new();
        if let Some((_, x)) = row.next_if(|x| x.0 == i)
            && let Some(e) = belief::expect(beliefs, x)
        {
            // home is as bright or dark as the key
            let says = if e.says < 2 { u32::from(b.key.1) } else { e.says };
            others =
                format!("{} {}, {:.0} in 100", e.predicate(x), crate::reason::step_name(says, b.key), 100.0 * e.likely);
        }
        let _ = writeln!(s, "beat\t{}\t{:.3}\t{}\t{others}", r.now(i), b.tension, b.key.0 + 12 * usize::from(b.key.1));
    }
    for m in &r.moments {
        let name = crate::reason::KINDS.iter().find(|k| k.1 == m.kind).map_or("", |k| k.0);
        let state = named(m.state).map_or("", |n| n.label);
        let _ = writeln!(s, "moment\t{}\t{}\t{name}\t{}\t{state}", m.span[0], m.span[1], m.why);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reason::think;
    use crate::score::CONCERTS;

    #[test]
    fn what_is_kept_is_what_was_learnt() {
        let (kept, now) = (known(Some(1)), learnt(Some(1)));
        assert!(!now.is_empty());
        assert_eq!(
            kept.iter().map(Belief::to_bytes).collect::<Vec<_>>(),
            now.iter().map(Belief::to_bytes).collect::<Vec<_>>()
        );
        assert!(!known(None).is_empty());
    }

    #[test]
    fn the_hand_knows_what_is_coming() {
        let r = think(&CONCERTS[1].score());
        let t = touches(&r, &known(Some(1)));
        assert_eq!(t.len(), r.beats.len());
        assert!(t.iter().all(|t| (0.55..=1.3).contains(&t.pace) && (0.4..1.6).contains(&t.swell) && t.stops != 0));
        // it gives way in the beat before a reunion, and all voices in one tone get everything
        let at = |k: Kind| r.moments.iter().find(|m| m.kind == k).unwrap().span[0] / r.split;
        assert!(t[at(Kind::Reunion) - 1].pace < 0.9);
        assert_eq!(t[at(Kind::Union)].stops, TUTTI);
        // a piece does not get longer by it than a player would make it
        let time = t.iter().map(|t| 1.0 / f64::from(t.pace)).sum::<f64>() / t.len() as f64;
        assert!((0.95..1.06).contains(&time), "{time}");
    }
}
