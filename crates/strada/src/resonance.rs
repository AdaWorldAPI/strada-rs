//! What is felt, as a progression, and a progression, as what is felt.
//!
//! A [`Resonance64`] has the three sides of lance-graph's `ResonanceDto`: It, what is there; I, who
//! sings; Thou, who is sung to. A song goes that way, from what is there through the singer to the
//! other, and each side chooses the chords of its part. [`unbuild`] goes the same way back with the same
//! table: what one would have to feel to sing this. To hear and to sing are one thing here. What is heard is no
//! feeling yet; what it does to who hears it is theirs, and not in here.
//!
//! The table of [`CHORDS`] is no list of moods. A chord is measured by what it is made of: where its tones
//! lie on the circle of fifths, how near they are to where they want to go, on which side of home its root is, and
//! how plainly it says what it is. That these are what people feel is this instrument's reading and has
//! not been tested with listeners.

use crate::band::HOLD;
use crate::motion::Rng;
use crate::reason;
use crate::score::Score;
use std::sync::LazyLock;

pub use lance_graph_contract::world_model::GestaltState;

/// The axes that both spaces of qualia in lance-graph have (`qualia_profile::SHARED_AXES`), in its order.
pub const AXES: [&str; 5] = ["valence", "arousal", "tension", "warmth", "clarity"];
/// Places of the axes.
pub const VALENCE: usize = 0;
/// How awake.
pub const AROUSAL: usize = 1;
/// How far from rest.
pub const TENSION: usize = 2;
/// How near.
pub const WARMTH: usize = 3;
/// How plain.
pub const CLARITY: usize = 4;

/// A side of the resonance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// What is there: the context.
    It,
    /// Who sings.
    I,
    /// Who is sung to.
    Thou,
}

impl Side {
    /// In the order of a song.
    pub const ALL: [Side; 3] = [Side::It, Side::I, Side::Thou];
}

/// What one side feels, each axis from -7 to 7, where 0 is the middle and no gap. What is not known is [`NONE`].
pub type Felt = [i8; 5];

/// Not given. Nobody is made to feel the middle because nothing is known.
pub const NONE: i8 = -8;
/// A side of which nothing is known.
pub const NOBODY: Felt = [NONE; 5];

/// Three sides with five axes of four bits each, then which side leads (two bits) and how the field
/// moves (two bits). It is a reading that lies beside a `CausalEdge64` and a `QualiaI4_16D`, and neither of them.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Resonance64(pub u64);

impl Default for Resonance64 {
    fn default() -> Self {
        Resonance64::new(NOBODY, NOBODY, NOBODY)
    }
}

impl Resonance64 {
    /// Put three sides together. Who leads and how it moves follow from them.
    pub fn new(it: Felt, i: Felt, thou: Felt) -> Self {
        let mut bits = 0u64;
        for (s, side) in [it, i, thou].iter().enumerate() {
            for (a, v) in side.iter().enumerate() {
                bits |= u64::from((*v).clamp(-8, 7) as u8 & 15) << (4 * (5 * s + a));
            }
        }
        let size = |f: &Felt| f.iter().filter(|v| **v != NONE).map(|v| i32::from(*v).pow(2)).sum::<i32>();
        let all = [it, i, thou];
        // in doubt it is who sings
        let leads = [0, 2, 1].into_iter().max_by_key(|s| size(&all[*s])).unwrap_or(1) as u64;
        Resonance64(bits | leads << 60)
    }

    /// What a side feels.
    pub fn side(self, side: Side) -> Felt {
        core::array::from_fn(|a| (((self.0 >> (4 * (5 * side as usize + a))) as u8) << 4) as i8 >> 4)
    }

    /// The three parts of something heard as one: what it says as a whole.
    pub fn whole(self) -> Felt {
        let all = Side::ALL.map(|s| self.side(s));
        core::array::from_fn(|a| {
            let given: Vec<f64> = all.iter().filter(|f| f[a] != NONE).map(|f| f64::from(f[a])).collect();
            if given.is_empty() { NONE } else { (given.iter().sum::<f64>() / given.len() as f64).round() as i8 }
        })
    }

    /// The side that feels most.
    pub fn leads(self) -> Side {
        Side::ALL[((self.0 >> 60) as usize & 3).min(2)]
    }

    /// How the field moves.
    pub fn moves(self) -> GestaltState {
        match self.0 >> 62 {
            0 => GestaltState::Crystallizing,
            1 => GestaltState::Contested,
            2 => GestaltState::Dissolving,
            _ => GestaltState::Epiphany,
        }
    }

    /// The same, moving like this.
    pub fn moving(self, how: GestaltState) -> Self {
        Resonance64(self.0 & !(3 << 62) | (how as u64) << 62)
    }
}

impl core::fmt::Debug for Resonance64 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let [it, i, thou] = Side::ALL.map(|s| self.side(s));
        write!(f, "It {it:?} I {i:?} Thou {thou:?}, {:?} leads, {:?}", self.leads(), self.moves())
    }
}

/// A chord above home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    /// Semitones above home.
    pub root: i32,
    /// Its three tones above the root.
    pub shape: [i32; 3],
    /// What it is called.
    pub name: &'static str,
}

const MAJOR: [i32; 3] = [0, 4, 7];
const MINOR: [i32; 3] = [0, 3, 7];
const DIM: [i32; 3] = [0, 3, 6];
const HELD: [i32; 3] = [0, 5, 7];

const fn chord(name: &'static str, root: i32, shape: [i32; 3]) -> Chord {
    Chord { root, shape, name }
}

/// All there are. The first two are home.
pub const CHORDS: [Chord; 20] = [
    chord("I", 0, MAJOR),
    chord("i", 0, MINOR),
    chord("ii", 2, MINOR),
    chord("ii°", 2, DIM),
    chord("II", 2, MAJOR),
    chord("♭III", 3, MAJOR),
    chord("iii", 4, MINOR),
    chord("IV", 5, MAJOR),
    chord("iv", 5, MINOR),
    chord("V", 7, MAJOR),
    chord("v", 7, MINOR),
    chord("♭VI", 8, MAJOR),
    chord("vi", 9, MINOR),
    chord("♭VII", 10, MAJOR),
    chord("vii°", 11, DIM),
    chord("Isus", 0, HELD),
    chord("IVsus", 5, HELD),
    chord("Vsus", 7, HELD),
    chord("♭II", 1, MAJOR),
    chord("♭VIIsus", 10, HELD),
];

impl Chord {
    /// Tones, in semitones above home.
    pub fn tones(self) -> [i32; 3] {
        self.shape.map(|t| (self.root + t) % 12)
    }

    /// Valence, tension, warmth and clarity as they follow from what it is made of.
    fn made(self) -> [f64; 4] {
        // steps to the right on the circle of fifths, -5 to 6
        let fifths = |t: i32| f64::from((t * 7 + 5).rem_euclid(12) - 5);
        let tones = self.tones();
        let bright = tones.iter().map(|t| fifths(*t)).sum::<f64>() / 3.0;
        let third = match self.shape[1] {
            4 => 1.0,
            3 => -1.0,
            _ => 0.0,
        };
        // a tone that is not at home wants to go there, most of all from a semitone away
        let away = tones.iter().filter(|t| ![0, 7].contains(*t)).count() as f64
            + tones.iter().filter(|t| [1, 6, 8, 11].contains(*t)).count() as f64 * 1.5;
        let dim = if self.shape == DIM { 2.5 } else { 0.0 };
        let held = if self.shape == HELD { 1.0 } else { 0.0 };
        let side = fifths(self.root);
        [
            2.2 * third + 0.9 * (bright - 1.0) - 0.6 * dim,
            away + dim + 1.5 * held - if self.root == 0 { 1.5 } else { 0.0 },
            // the side of the fourth is soft, that of the fifth is not; without a third nobody is near
            -0.8 * side - 2.5 * held - dim,
            3.0 - 0.7 * side.abs() - 2.5 * held - dim,
        ]
    }

    /// The same against all the others, in spreads.
    fn felt(self) -> [f64; 4] {
        let i = CHORDS.iter().position(|c| *c == self).unwrap_or(0);
        FELT[i]
    }
}

static FELT: LazyLock<[[f64; 4]; CHORDS.len()]> = LazyLock::new(|| {
    let made = CHORDS.map(Chord::made);
    let n = CHORDS.len() as f64;
    let mean: [f64; 4] = core::array::from_fn(|a| made.iter().map(|m| m[a]).sum::<f64>() / n);
    let wide: [f64; 4] =
        core::array::from_fn(|a| (made.iter().map(|m| (m[a] - mean[a]).powi(2)).sum::<f64>() / n).sqrt());
    made.map(|m| core::array::from_fn(|a| (m[a] - mean[a]) / wide[a]))
});

/// Axes of a [`Felt`] in the order of [`Chord::felt`]; arousal is no chord but how fast and wide one moves.
const HEARD: [usize; 4] = [VALENCE, TENSION, WARMTH, CLARITY];

/// What it costs to go from one chord to the next. Who leads or is held over goes where it has to.
pub(crate) fn step(a: Chord, b: Chord) -> f64 {
    if a == b {
        return 2.0;
    }
    if a.shape == HELD && b.root != a.root && b.root != 0 {
        return 4.0;
    }
    if a.shape == DIM && ![1, 11, 5].contains(&(b.root - a.root).rem_euclid(12)) {
        return 3.0;
    }
    match (b.root - a.root).rem_euclid(12) {
        // home by the fifth, by the fourth
        5 => 0.0,
        7 => 0.2,
        0 => 0.3,
        2 | 10 => 0.4,
        1 | 11 => 0.5,
        6 => 2.0,
        _ => 0.5,
    }
}

impl Resonance64 {
    /// What is sung where a side speaks: its own, and where nothing is known of it that of the singer.
    pub fn sung(self, side: Side) -> Felt {
        let (own, me) = (self.side(side), self.side(Side::I));
        core::array::from_fn(|a| if own[a] == NONE { me[a] } else { own[a] })
    }
}

/// The side that speaks in bar `b` of `bars`. The last bar is home and nobody's.
pub fn speaks(b: usize, bars: usize) -> Side {
    match bars {
        0..=2 => Side::I,
        3 => [Side::It, Side::I, Side::Thou][b.min(2)],
        _ => Side::ALL[(3 * b / (bars - 1)).min(2)],
    }
}

/// A chord for every bar, found from the end: home, and before it on every place the chord that says best
/// what the side feels that speaks there, and from which one can go on.
pub fn progression(r: Resonance64, bars: usize, rng: &mut Rng) -> Vec<Chord> {
    longing(r, 0.0, bars, rng)
}

/// The same for somebody who longs to be home, 0 to 1. The chord before home pulls the harder, and who longs much
/// is led astray once, a step beside home, and has to set out again.
pub fn longing(r: Resonance64, longs: f64, bars: usize, rng: &mut Rng) -> Vec<Chord> {
    let bars = bars.max(1);
    // at home it is as the other is met
    let met = r.sung(if bars > 2 { Side::Thou } else { Side::I })[VALENCE];
    let home = CHORDS[usize::from(met != NONE && met < 0)];
    let minor = home.shape == MINOR;
    let astray = longs > 0.6 && bars > 4;
    // what a place is bound to, if it is: who sets out, and where that does not lead
    let bound = |b: usize, c: &Chord| match bars - b {
        2 if longs > 0.3 => [7, 11].contains(&c.root) && c.shape[1] != 3 || c.name == "vii°",
        3 if astray => *c == if minor { CHORDS[11] } else { CHORDS[12] },
        4 if astray => c.name == "V",
        _ => true,
    };
    let mut costs = vec![[f64::MAX; CHORDS.len()]; bars];
    let mut next = vec![[0usize; CHORDS.len()]; bars];
    for (i, c) in CHORDS.iter().enumerate() {
        if *c == home {
            costs[bars - 1][i] = 0.0;
        }
    }
    for b in (0..bars - 1).rev() {
        let want = r.sung(speaks(b, bars));
        for (i, c) in CHORDS.iter().enumerate().filter(|(_, c)| bound(b, c)) {
            let far = c.felt().into_iter().zip(HEARD).filter(|(_, a)| want[*a] != NONE);
            let far = far.map(|(f, a)| (f - f64::from(want[a]) / 3.5).powi(2)).sum::<f64>() * 0.5;
            // who is at home before the end has nowhere to go
            let early = if b + 2 == bars && c.root == 0 && c.shape != HELD { 3.0 } else { 0.0 };
            let taste = 0.5 * rng.uniform();
            let (n, way) = (0..CHORDS.len())
                .filter(|n| costs[b + 1][*n] < f64::MAX)
                .map(|n| (n, costs[b + 1][n] + 1.2 * step(*c, CHORDS[n])))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap_or((0, 0.0));
            costs[b][i] = far + early + taste + way;
            next[b][i] = n;
        }
    }
    let first = (0..CHORDS.len()).min_by(|a, b| costs[0][*a].total_cmp(&costs[0][*b])).unwrap_or(0);
    let mut at = first;
    (0..bars)
        .map(|b| {
            let c = CHORDS[at];
            at = next[b][at];
            c
        })
        .collect()
}

/// What one would have to feel to make these chords. `awake` is how fast and wide it moves in each of the
/// three parts, from -7 to 7. Home at the end is where everybody goes and says only which home it is.
pub fn unbuild(chords: &[Chord], awake: [f64; 3]) -> Resonance64 {
    let bars = chords.len();
    let side = |s: Side| -> Felt {
        let mine: Vec<[f64; 4]> = (0..bars.saturating_sub(1).max(1))
            .filter(|b| speaks(*b, bars) == s || bars <= 2)
            .map(|b| chords[b].felt())
            .collect();
        let mut out = [0i8; 5];
        for (k, a) in HEARD.into_iter().enumerate() {
            let mean = mine.iter().map(|m| m[k]).sum::<f64>() / mine.len().max(1) as f64;
            out[a] = (3.5 * mean).round().clamp(-7.0, 7.0) as i8;
        }
        out[AROUSAL] = awake[s as usize].round().clamp(-7.0, 7.0) as i8;
        out
    };
    Resonance64::new(side(Side::It), side(Side::I), side(Side::Thou))
}

/// How far two feelings are apart on the axes that both have, 0 to 1, if there is one.
pub fn apart(a: Felt, b: Felt) -> Option<f64> {
    let both: Vec<f64> = (a.iter().zip(b))
        .filter(|(a, b)| **a != NONE && *b != NONE)
        .map(|(a, b)| (f64::from(*a) - f64::from(b)).powi(2))
        .collect();
    (!both.is_empty()).then(|| (both.iter().sum::<f64>() / both.len() as f64).sqrt() / 14.0)
}

/// What a piece says to who hears it: its chords in their keys, and how fast its highest line goes.
pub fn heard(s: &Score) -> Resonance64 {
    let thought = reason::think(s);
    let chords: Vec<Chord> = thought.beats.iter().filter_map(|b| b.chord.map(|c| like(c, b.key))).collect();
    if chords.is_empty() {
        return Resonance64::default();
    }
    let beats = s.steps as f64 / s.split as f64;
    let part = |p: usize| {
        let (from, to) = (p * s.steps / 3, (p + 1) * s.steps / 3);
        let most = s.page.iter().map(|l| l[from..to].iter().filter(|k| **k > HOLD).count()).max().unwrap_or(0);
        let each = most as f64 / (beats / 3.0 * 60.0 / s.tempo).max(1e-9);
        // two tones a second are the middle, and every doubling is half of what there is
        3.5 * (each.max(0.05) / 2.0).log2()
    };
    unbuild(&chords, [part(0), part(1), part(2)])
}

/// The chord of the table that has most of its tones.
fn like(c: reason::Chord, (home, _): reason::Key) -> Chord {
    let root = (c.root as i32 - home as i32).rem_euclid(12);
    let shape = if c.dim() {
        DIM
    } else if c.dark() {
        MINOR
    } else {
        MAJOR
    };
    let tones = shape.map(|t| (root + t) % 12);
    let fits = |k: &&Chord| k.tones().iter().filter(|t| tones.contains(t)).count();
    *CHORDS.iter().rev().max_by_key(|k| (fits(k), k.root == root)).unwrap_or(&CHORDS[0])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::CONCERTS;

    fn any(rng: &mut Rng) -> Felt {
        core::array::from_fn(|_| (15.0 * rng.uniform()).floor() as i8 - 7)
    }

    #[test]
    fn all_of_it_is_in_64_bits_and_what_is_not_known_stays_so() {
        let mut rng = Rng::new(2);
        for how in
            [GestaltState::Crystallizing, GestaltState::Contested, GestaltState::Dissolving, GestaltState::Epiphany]
        {
            let (it, i) = (any(&mut rng), any(&mut rng));
            let r = Resonance64::new(it, i, NOBODY).moving(how);
            assert_eq!((r.side(Side::It), r.side(Side::I), r.side(Side::Thou), r.moves()), (it, i, NOBODY, how));
            assert!(r.leads() != Side::Thou && r.sung(Side::Thou) == i);
        }
        assert_eq!(Resonance64::default().side(Side::I), NOBODY);
        // and nobody still has a way home
        let p = progression(Resonance64::default(), 5, &mut rng);
        assert!(p.len() == 5 && p[4].root == 0, "{p:?}");
    }

    #[test]
    fn glad_and_sad_find_the_chords_everybody_knows() {
        let names = |f: Felt| -> Vec<&str> {
            progression(Resonance64::new(NOBODY, f, NOBODY), 6, &mut Rng::new(1)).iter().map(|c| c.name).collect()
        };
        let (glad, sad, tense) = (names([6, 0, -5, 5, 5]), names([-6, 0, -4, 5, 0]), names([-4, 0, 7, -5, -6]));
        assert!(glad.contains(&"IV") && glad[5] == "I", "{glad:?}");
        assert!(sad.contains(&"iv") && sad[5] == "i", "{sad:?}");
        assert!(tense.contains(&"vii°") && !tense[..5].contains(&"i"), "{tense:?}");
    }

    #[test]
    fn what_was_put_in_is_read_again() {
        let mut rng = Rng::new(7);
        let pairs: Vec<(Resonance64, Resonance64)> = (0..300)
            .map(|_| {
                let r = Resonance64::new(any(&mut rng), any(&mut rng), any(&mut rng));
                (r, unbuild(&progression(r, 7, &mut rng), [0.0; 3]))
            })
            .collect();
        let far = |a: Resonance64, b: Resonance64| -> f64 {
            let chords = |mut f: Felt| {
                f[AROUSAL] = NONE;
                f
            };
            Side::ALL.iter().filter_map(|s| apart(chords(a.side(*s)), chords(b.side(*s)))).sum()
        };
        // among ten others, where chance finds one of eleven
        let found = (0..300).filter(|i| {
            let own = far(pairs[*i].0, pairs[*i].1);
            (1..=10).all(|k| far(pairs[(i + 29 * k) % 300].0, pairs[*i].1) > own)
        });
        let found = found.count();
        assert!(found > 220, "{found} of 300");
    }

    #[test]
    fn pieces_are_heard_as_what_they_are() {
        let all: Vec<Felt> = CONCERTS.iter().map(|c| heard(&c.score()).side(Side::I)).collect();
        assert!(all.iter().all(|f| !f.contains(&NONE)), "{all:?}");
        let different: std::collections::HashSet<_> = all.iter().collect();
        assert!(different.len() == all.len(), "{all:?}");
    }
}
