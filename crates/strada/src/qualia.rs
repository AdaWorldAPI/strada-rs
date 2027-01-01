//! Musical states from the calibrated 219, as something to improvise by.
//!
//! The coordinates come from lance-graph's own table (`qualia_profile`), by id. What
//! that table does not hold, the melodic motions, harmony and "keep this" rules, is
//! copied here from `data/qualia/calibrated_219.music_enriched.json` and written as
//! steps above the tonic. The words behind every entry are the archive's.
//!
//! How a coordinate turns into bow and time is not in the archive. Those rules are in
//! [`crate::improvise`] and [`State::feeling`]; they are this instrument's reading, and
//! nobody has listened to them blind.

use crate::recall::Feeling;
use Shape::{Held, Major, Minor, Open};
use lance_graph_contract::qualia_profile::{index_of, named};

/// A state and what it does with a line. Steps are semitones above the tonic.
#[derive(Debug, PartialEq, Eq)]
pub struct State {
    /// Its id among the 219.
    pub id: &'static str,
    /// Tones of its mode.
    pub mode: &'static [i32],
    /// Its melodic motions.
    pub motions: &'static [&'static [i32]],
    /// Tones it holds and does not let go.
    pub held: &'static [i32],
    /// Whether a phrase may come home to the tonic.
    pub closes: bool,
    /// Its progression: root above the tonic and the shape of each chord. Written from
    /// the archive's harmonic words; where those name a mode or a cadence and no
    /// chords, with the progression the archive's own code gives to that word.
    pub chords: &'static [(i32, Shape)],
}

/// What stands above a root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Minor third and fifth.
    Minor,
    /// Major third and fifth.
    Major,
    /// The fourth in place of the third, not yet released.
    Held,
    /// Fifth and octave alone.
    Open,
}

const DORIAN: &[i32] = &[0, 2, 3, 5, 7, 9, 10];
const MIXOLYDIAN: &[i32] = &[0, 2, 4, 5, 7, 9, 10];
const IONIAN: &[i32] = &[0, 2, 4, 5, 7, 9, 11];
const LYDIAN: &[i32] = &[0, 2, 4, 6, 7, 9, 11];
const AEOLIAN: &[i32] = &[0, 2, 3, 5, 7, 8, 10];

/// The states that can be chosen.
pub const STATES: [State; 11] = [
    // 1->2->b3, 4 held, 6 natural; dorian, pedal, plagal; no leading tone snap
    // i IV i IV over a pedal
    State {
        id: "endurance_ritual_breathing",
        mode: DORIAN,
        motions: &[&[0, 2, 3]],
        held: &[5, 9],
        closes: false,
        chords: &[(0, Minor), (5, Major), (0, Minor), (5, Major)],
    },
    // the same and: keep dorian tint, avoid V-I slam
    // i ii IV i
    State {
        id: "longing_choir_ache",
        mode: DORIAN,
        motions: &[&[0, 2, 3]],
        held: &[5, 9],
        closes: false,
        chords: &[(0, Minor), (2, Minor), (5, Major), (0, Minor)],
    },
    // m2 friction, 6->5, 4 held; keep the m2 friction unresolved
    // suspensions over a pedal
    State {
        id: "desire_slow_burn",
        mode: DORIAN,
        motions: &[&[9, 7], &[8, 7], &[3, 2]],
        held: &[5, 2],
        closes: false,
        chords: &[(0, Held), (0, Minor), (0, Held), (5, Major)],
    },
    // 1->2->b3, 4 held; keep dorian color, avoid V-I
    // i IV VII i
    State {
        id: "grief_sacred_mourning",
        mode: DORIAN,
        motions: &[&[0, 2, 3]],
        held: &[5],
        closes: false,
        chords: &[(0, Minor), (5, Major), (10, Major), (0, Minor)],
    },
    // ascending fourth, 5->1; keep the upward leap
    // i IV VII i, driven
    State {
        id: "anger_righteous_heat",
        mode: DORIAN,
        motions: &[&[0, 5], &[7, 12]],
        held: &[],
        closes: true,
        chords: &[(0, Minor), (5, Major), (10, Major), (0, Minor)],
    },
    // ascending fourth, held apex; hold the apex longer than comfort
    // i IV i IV, the release delayed to the end
    State {
        id: "courage_public_stand",
        mode: DORIAN,
        motions: &[&[0, 5], &[7, 12]],
        held: &[12],
        closes: true,
        chords: &[(0, Minor), (5, Major), (10, Major), (5, Major)],
    },
    // 4 held (long), avoid 2->1; do not cadence, leave it hanging
    // i VII VI VII, never home
    State {
        id: "longing_doorway_pause",
        mode: AEOLIAN,
        motions: &[&[3, 2], &[7, 5]],
        held: &[5],
        closes: false,
        chords: &[(0, Minor), (10, Major), (8, Major), (10, Held)],
    },
    // 6->5, 4 held->3, 2->1 (late); retain the held 4 against harmony
    // borrowed iv and a deceptive cadence: I iv V vi
    State {
        id: "longing_open_hands",
        mode: IONIAN,
        motions: &[&[9, 7], &[5, 4], &[2, 0]],
        held: &[5],
        closes: true,
        chords: &[(0, Major), (5, Minor), (7, Major), (9, Minor)],
    },
    // quick skips, call-response; mixolydian, rhythmic surprise
    // I bVII IV I
    State {
        id: "play_light_feet",
        mode: MIXOLYDIAN,
        motions: &[&[0, 4, 7], &[7, 4, 9, 7]],
        held: &[],
        closes: true,
        chords: &[(0, Major), (10, Major), (5, Major), (0, Major)],
    },
    // wide intervals, slow ascent; lydian hint, open fifths, keep the raised 4
    // I II in open fifths
    State {
        id: "awe_vast_open_sky",
        mode: LYDIAN,
        motions: &[&[0, 7, 14], &[2, 6, 7]],
        held: &[7],
        closes: false,
        chords: &[(0, Open), (2, Open), (0, Open), (2, Major)],
    },
    // none or drone; pedal only, let it fade naturally
    // a drone
    State {
        id: "stillness_safe_void",
        mode: DORIAN,
        motions: &[],
        held: &[0, 7],
        closes: true,
        chords: &[(0, Open), (0, Open), (0, Open), (0, Open)],
    },
];

/// Axes used here, by their place in the archive.
#[derive(Clone, Copy, Debug)]
#[allow(missing_docs)]
pub enum Axis {
    Arousal = 1,
    Dominance = 2,
    Warmth = 3,
    Brightness = 4,
    Tension = 5,
    Desire = 10,
    Grief = 11,
    Hunger = 16,
    Sacredness = 9,
}

/// Mean and spread of the eight axes over all 219, to say what is much and what little.
const USUAL: [(Axis, f64, f64); 8] = [
    (Axis::Arousal, 0.36, 0.20),
    (Axis::Dominance, 0.56, 0.20),
    (Axis::Warmth, 0.30, 0.21),
    (Axis::Brightness, 0.57, 0.13),
    (Axis::Tension, 0.45, 0.29),
    (Axis::Desire, 0.24, 0.22),
    (Axis::Grief, 0.21, 0.18),
    (Axis::Hunger, 0.27, 0.24),
];

impl State {
    /// The archive's own words for it.
    pub fn label(&self) -> &'static str {
        index_of(self.id).and_then(named).map_or(self.id, |n| n.label)
    }

    /// An axis as stored, about -1..1.
    pub fn axis(&self, a: Axis) -> f64 {
        index_of(self.id).and_then(named).map_or(0.0, |n| f64::from(n.pcs[a as usize]) / 100.0)
    }

    /// How far it stands from the middle of all 219, in spreads, within -2..2.
    pub fn stands(&self, a: Axis) -> f64 {
        let (_, mean, spread) = USUAL.iter().find(|u| u.0 as usize == a as usize).copied().unwrap_or((a, 0.0, 1.0));
        ((self.axis(a) - mean) / spread).clamp(-2.0, 2.0)
    }

    /// Playing from memory in this state: little arousal is soft, little dominance
    /// hesitates, desire and tension reach and swell, and what hungers for a close
    /// lingers before it ends.
    pub fn feeling(&self) -> Feeling {
        let more = |v: f64| (0.5 + 0.25 * v).clamp(0.0, 1.0);
        Feeling {
            soft: more(-self.stands(Axis::Arousal)) * 0.8,
            hesitant: more(-self.stands(Axis::Dominance)),
            longing: more(0.6 * self.stands(Axis::Desire) + 0.6 * self.stands(Axis::Tension)),
            linger: more(0.5 * self.stands(Axis::Hunger) + 0.5 * self.stands(Axis::Grief)),
            rotor: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lance_graph_contract::qualia_profile::NAMED;

    #[test]
    fn every_state_is_one_of_the_219_and_stays_in_its_mode() {
        for s in &STATES {
            assert!(index_of(s.id).is_some(), "{}", s.id);
            let strange = |t: &&i32| !s.mode.contains(&t.rem_euclid(12));
            // only the friction of desire steps outside, as the archive asks
            let out = s.motions.iter().flat_map(|m| m.iter()).chain(s.held).filter(strange).count();
            assert_eq!(out, usize::from(s.id == "desire_slow_burn"), "{}", s.id);
        }
    }

    #[test]
    fn usual_is_what_the_219_are() {
        for (a, mean, spread) in USUAL {
            let v: Vec<f64> = NAMED.iter().map(|n| f64::from(n.pcs[a as usize]) / 100.0).collect();
            let m = v.iter().sum::<f64>() / v.len() as f64;
            let s = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
            assert!((m - mean).abs() < 0.01 && (s - spread).abs() < 0.01, "{a:?} {m:.3} {s:.3}");
        }
    }

    #[test]
    fn stillness_is_softer_than_anger_and_desire_longs_more_than_play() {
        let of = |id: &str| STATES.iter().find(|s| s.id == id).unwrap().feeling();
        assert!(of("stillness_safe_void").soft > of("anger_righteous_heat").soft + 0.4);
        assert!(of("desire_slow_burn").longing > of("play_light_feet").longing + 0.3);
    }
}
