//! Reasoning about a score as music theory does: what this is, what it wants, and whether
//! it came.
//!
//! Beat by beat the notes give a chord and a key. A chord with a tritone wants something:
//! that is said before the next chord is looked at, and then it came, or it did not. From
//! that and from the voices follow the moments a listener has words for: a suspension, a
//! resolution, a deception, a release, an ascent, a departure and a reunion, all voices
//! becoming one, one voice set free.
//!
//! Every moment carries its reason in the terms of theory, with the tones that prove it, and
//! a state out of lance-graph's 219. The state is the nearest, on six axes the notes can say
//! something about, among those whose own musical words name the technique ([`WORDS`]).
//! The archive's words and numbers agree with each other (a deceptive cadence goes with
//! tension and hunger for a resolution, descent with grief). They have one author, and
//! nobody has asked listeners.

use crate::band::{HOLD, LINES};
use crate::score::Score;
use lance_graph_contract::qualia_profile::{NamedQualia, index_of, named};

/// Kinds of chords: their name and tones above the root.
const CHORDS: [(&str, &[usize]); 8] = [
    ("", &[0, 4, 7]),
    ("m", &[0, 3, 7]),
    ("7", &[0, 4, 7, 10]),
    ("m7", &[0, 3, 7, 10]),
    ("maj7", &[0, 4, 7, 11]),
    ("dim", &[0, 3, 6]),
    ("dim7", &[0, 3, 6, 9]),
    ("m7♭5", &[0, 3, 6, 10]),
];

/// What a chord does in its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Rest: I, and VI and III, which share two tones with it.
    Tonic,
    /// On the way: II and IV.
    Before,
    /// V and VII: it wants the tonic.
    Dominant,
    /// The dominant of another step, which wants that step.
    Applied,
    /// None of these.
    Color,
}

/// A chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    /// Semitones above C.
    pub root: usize,
    /// Place in the table of kinds.
    pub kind: usize,
    /// Lowest tone, semitones above C.
    pub bass: usize,
}

impl Chord {
    fn has(self, tone: usize) -> bool {
        CHORDS[self.kind].1.contains(&((tone + 12 - self.root) % 12))
    }

    fn name(self) -> &'static str {
        CHORDS[self.kind].0
    }

    pub fn dark(self) -> bool {
        CHORDS[self.kind].1[1] == 3
    }

    /// Whether its fifth is diminished.
    pub fn dim(self) -> bool {
        CHORDS[self.kind].1[2] == 6
    }

    pub fn tritone(self) -> bool {
        matches!(self.name(), "7" | "dim" | "dim7" | "m7♭5")
    }

    /// Its function in this key.
    pub fn role(self, (home, minor): Key) -> Role {
        let step = (self.root + 12 - home) % 12;
        let dim = matches!(self.name(), "dim" | "dim7");
        match step {
            7 if !self.dark() => Role::Dominant,
            11 if dim || self.name() == "m7♭5" => Role::Dominant,
            2 if self.dark() => Role::Before,
            _ if self.name() == "7" || dim => Role::Applied,
            5 => Role::Before,
            0 | 9 if !minor => Role::Tonic,
            4 if !minor && self.dark() => Role::Tonic,
            0 | 3 | 8 if minor => Role::Tonic,
            _ => Role::Color,
        }
    }

    /// Root this chord wants to go to. That is its function: a dominant falls a fifth, a
    /// leading tone rises a semitone, and what comes before the dominant wants the dominant.
    pub fn wants(self, key: Key) -> Option<usize> {
        let up = match self.role(key) {
            Role::Dominant | Role::Applied if matches!(self.name(), "dim" | "dim7" | "m7♭5") => 1,
            Role::Dominant | Role::Applied => 5,
            Role::Before => return Some((key.0 + 7) % 12),
            _ => return None,
        };
        Some((self.root + up) % 12)
    }

    /// Whether `next` is what was wanted. Any tone of a diminished seventh can be its root,
    /// and the leading tone's chord stands for the dominant.
    pub fn came(self, next: Chord, key: Key) -> bool {
        let Some(w) = self.wants(key) else { return false };
        let same = next.root == w;
        match self.role(key) {
            Role::Before => same && !next.dark() || next.role(key) == Role::Dominant,
            _ => same || self.name() == "dim7" && (next.root + 12 - w).is_multiple_of(3) && !next.tritone(),
        }
    }
}

/// A key: its tonic in semitones above C, and whether it is minor.
pub type Key = (usize, bool);

/// What a beat is.
#[derive(Clone, Copy, Debug)]
pub struct Beat {
    /// The chord, if there is one.
    pub chord: Option<Chord>,
    /// The key it stands in.
    pub key: Key,
    /// 0 at rest, 1 as far from it as this piece goes.
    pub tension: f64,
    /// Lines that sound.
    pub voices: usize,
    /// Highest tone, a MIDI key, 0 in a silence.
    pub top: u8,
}

/// What can happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Kind {
    /// A tritone stands and wants to be resolved.
    Expect,
    /// A tone is held into a chord it does not belong to, and then gives way.
    Suspend,
    /// What was wanted comes.
    Resolve,
    /// Something else comes.
    Deceive,
    /// A cadence at home, and the music breathes.
    Release,
    /// The melody climbs to a new height.
    Ascend,
    /// Home is left.
    Depart,
    /// Home again after a long way.
    Reunion,
    /// All voices sing one tone.
    Union,
    /// One voice alone, without a bass.
    Freedom,
    /// The bass stays while the harmony moves.
    Stand,
    /// One voice repeats what another has said.
    Answer,
}

/// All kinds in order, by the name that is shown.
pub const KINDS: [(&str, Kind); 12] = [
    ("Expectation", Kind::Expect),
    ("Suspension", Kind::Suspend),
    ("Resolution", Kind::Resolve),
    ("Deception", Kind::Deceive),
    ("Release", Kind::Release),
    ("Ascent", Kind::Ascend),
    ("Departure", Kind::Depart),
    ("Reunion", Kind::Reunion),
    ("Union", Kind::Union),
    ("Freedom", Kind::Freedom),
    ("Standing ground", Kind::Stand),
    ("Answer", Kind::Answer),
];

/// States whose musical words in `data/qualia/calibrated_219.music_enriched.json`, or whose
/// family, name the technique, in the order of [`KINDS`]. The words are above each row.
#[rustfmt::skip]
const WORDS: [&[&str]; 12] = [
    // avoid resolution, unresolv, delayed, avoid tonic, hunger
    &["authorship_listening_first", "courage_public_stand", "courage_quiet_step_forward", "courage_truth_before_outcome", "curiosity_open_ear", "death_final_note", "desire_slow_burn", "devotion_honeyed_confession", "devotion_stay_when_ugly", "endurance_dignified_silence", "integration_whole_with_scar", "longing_sunrise_text", "loss_control_ground_slips", "repair_after_shatter", "risk_edge_peek", "surrender_truth_without_defense", "transformation_skin_shedding"],
    // suspen
    &["authorship_listening_first", "awe_breath_taken", "courage_voice_unsteady", "desire_slow_burn", "devotion_honeyed_confession", "devotion_jealous_prayer", "devotion_yes_with_fear", "discovery_unexpected_truth", "grief_unfinished_sentence", "longing_doorway_pause", "longing_moonlit_pull", "longing_open_hands", "longing_phone_in_hand", "longing_sunrise_text", "risk_edge_peek"],
    // 4->3, authentic, resolv
    &["anger_feral_burst", "anger_tired", "awe_wordless_yes", "becoming_without_announcement", "courage_quiet_step_forward", "death_final_note", "desire_slow_burn", "desire_tender_request", "devotion_after_fight", "devotion_bold_yes", "devotion_clarity_kiss", "devotion_forgive_and_hold_line", "devotion_gentle_guardian", "devotion_held_after_break", "devotion_honeyed_confession", "devotion_hurt_but_here", "devotion_oath_in_minor", "devotion_sacrament_of_ordinary", "devotion_stay_when_ugly", "devotion_unseen_labor", "devotion_vigil", "devotion_yes_with_fear", "discovery_pattern_click", "ending_satisfied", "faith_standing_without_sign", "grief_private_weight", "grief_soft_acceptance", "grief_unfinished_sentence", "innocence_vulnerable_smile", "integration_dual_truth", "integration_final_truth", "integration_whole_with_scar", "liberation_bare_spine", "longing_bright_edge", "longing_doorway_pause", "longing_hollow_room", "longing_knife_softly", "longing_phone_in_hand", "longing_sunrise_text", "longing_sweet_surrender", "longing_warm_regret", "loss_control_silent_panic", "power_commanding_voice", "repair_after_shatter", "repair_touch_returns", "return_without_story", "risk_edge_peek", "stillness_after_truth", "transformation_identity_blur", "trust_after_test", "witness_suffering"],
    // deceptive
    &["devotion_forgive_and_hold_line", "devotion_hurt_but_here", "devotion_oath_in_minor", "devotion_yes_with_fear", "longing_bright_edge", "longing_defiant_reach", "longing_knife_softly", "longing_open_hands", "longing_sunrise_text"],
    // release_, letting_, ending_
    &["ending_finality", "ending_honored_boundary", "ending_no_echo", "ending_no_return", "ending_satisfied", "letting_go_complete", "letting_go_non_attachment", "letting_go_release", "letting_go_trust", "letting_go_without_grief", "release_acceptance", "release_breathing_again", "release_energy_discharged", "release_laughter_break", "release_tears_fall"],
    // ascen, upward, lift, rising, leap up
    &["anger_righteous_heat", "awe_breath_taken", "awe_sacred_light", "awe_vast_open_sky", "awe_wordless_yes", "becoming_first_shape", "becoming_standing_differently", "courage_public_stand", "courage_quiet_step_forward", "courage_repeat_attempt", "courage_truth_before_outcome", "courage_voice_unsteady", "curiosity_wide_eyes", "devotion_after_fight", "devotion_bold_yes", "devotion_gentle_guardian", "devotion_held_after_break", "devotion_last_train_home", "devotion_oath_in_minor", "devotion_shelter_in_public", "discovery_hidden_room", "discovery_world_reenchanted", "faith_quiet_yes", "grief_soft_acceptance", "innocence_first_light", "innocence_vulnerable_smile", "longing_bright_edge", "longing_defiant_reach", "longing_train_window", "power_crowned_after_cost", "power_unshowy_control", "purpose_long_arc", "rebirth_first_breath", "rebirth_fragile_yes", "rebirth_light_returns", "rebirth_new_life_stirs", "release_laughter_break", "repair_earned_trust", "repair_no_promises", "risk_blind_trust", "risk_irreversible_step", "surrender_no_more_fight", "surrender_truth_without_defense", "transformation_point_of_no_return", "trust_after_test", "trust_without_proof", "witness_joy"],
    // modulat, new tonic, new key, chromatic mediant, secondary dominants
    &["authorship_after_silence", "becoming_first_shape", "becoming_standing_differently", "desire_body_first", "desire_unapologetic_pull", "desire_want_with_teeth", "devotion_jealous_prayer", "discovery_hidden_room", "longing_body_memory", "longing_knife_softly", "longing_moonlit_pull", "rebirth_new_life_stirs", "risk_all_in", "risk_irreversible_step", "transformation_burning_bridge", "transformation_skin_shedding"],
    // tonic presence, return_, repair_
    &["integration_present_wholeness", "meaning_sufficient", "repair_after_shatter", "repair_bandage_kindness", "repair_earned_trust", "repair_no_promises", "repair_touch_returns", "return_place_unchanged", "return_quiet_homecoming", "return_seen_differently", "return_weight_carried", "return_without_story", "witness_end", "witness_present"],
    // communal, unison, communion_
    &["communion_belonging", "communion_resonance", "communion_shared_stillness", "communion_unspoken", "communion_without_boundary", "meaning_shared"],
    // open voicing, open interval, open fifth, liberation_, rebirth_
    &["awe_vast_open_sky", "awe_wordless_yes", "curiosity_wide_eyes", "devotion_shelter_in_public", "discovery_hidden_room", "innocence_first_light", "liberation_bare_spine", "longing_choir_ache", "longing_prayer_disguised", "longing_snowglobe_memory", "love_allowing", "love_without_need", "rebirth_first_breath", "rebirth_fragile_yes", "rebirth_light_returns", "rebirth_new_life_stirs", "rebirth_without_past"],
    // pedal
    &["awe_cosmic_smallness", "curiosity_hungry_focus", "desire_slow_burn", "devotion_sacrament_of_ordinary", "devotion_unseen_labor", "devotion_vigil", "devotion_worship_without_church", "endurance_ritual_breathing", "innocence_playful_hum", "integration_breathing_whole", "longing_hollow_room", "power_dangerous_calm", "power_rooted_presence", "repair_no_promises", "return_place_unchanged", "stillness_safe_void", "stillness_time_stops", "surrender_no_more_fight"],
    // call, answer, echo, play_
    &["authorship_listening_first", "courage_truth_before_outcome", "curiosity_open_ear", "devotion_shelter_in_public", "discovery_pattern_click", "play_childlike_energy", "play_light_feet", "play_private_delight", "play_rule_break_smile", "play_teasing_wink", "return_weight_carried", "surrender_truth_without_defense", "transformation_burning_bridge"],
];

/// Something that happens.
#[derive(Clone, Debug)]
pub struct Moment {
    /// First step and the one after the last.
    pub span: [usize; 2],
    /// What it is.
    pub kind: Kind,
    /// The reason, in the terms of theory.
    pub why: String,
    /// Number of a state among the 219.
    pub state: u8,
}

/// How often a dominant got what it wanted, and how often it would have by chance.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    /// Dominants that were followed by another chord.
    pub asked: usize,
    /// Those that were followed by the one they wanted.
    pub came: usize,
    /// How often the same wishes would have come true after other chords of the same piece.
    pub chance: f64,
}

/// A piece that has been thought through.
#[derive(Clone, Debug, Default)]
pub struct Reason {
    /// Steps in a beat.
    pub split: usize,
    /// Every beat.
    pub beats: Vec<Beat>,
    /// What happens, in order.
    pub moments: Vec<Moment>,
    /// Whether the expectations were right.
    pub tally: Tally,
}

/// A note: step, steps it lasts, key.
type Note = (usize, usize, u8);

fn notes(s: &Score) -> [Vec<Note>; LINES] {
    core::array::from_fn(|v| {
        let line = &s.page[v][..s.steps];
        let mut out: Vec<Note> = Vec::new();
        for (i, k) in line.iter().enumerate() {
            match *k {
                0 => {}
                HOLD => {
                    if let Some(n) = out.last_mut().filter(|n| n.0 + n.1 == i) {
                        n.1 += 1;
                    }
                }
                key => out.push((i, 1, key)),
            }
        }
        out
    })
}

/// Names of tones, with flats where the key has flats.
fn tone(pc: usize, (home, minor): Key) -> String {
    const SHARP: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
    const FLAT: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B"];
    let major = if minor { (home + 3) % 12 } else { home };
    // the sixth and seventh of a minor key are raised even among flats
    let raised = minor && (pc == (home + 11) % 12 || pc == (home + 4) % 12) && !matches!(home, 0 | 3 | 5 | 8 | 10);
    (if raised || matches!(major, 7 | 2 | 9 | 4 | 11 | 6) { SHARP } else { FLAT })[pc % 12].to_string()
}

/// A tone of a chord, spelled as a third, fifth or seventh above its root.
fn spelled(pc: usize, c: Chord, key: Key) -> String {
    const LETTERS: [(char, i32); 7] = [('C', 0), ('D', 2), ('E', 4), ('F', 5), ('G', 7), ('A', 9), ('B', 11)];
    let above = (pc + 12 - c.root) % 12;
    let letters = match above {
        0 => 0,
        3 | 4 => 2,
        6 | 7 => 4,
        9..=11 if c.has(pc) => 6,
        _ => return tone(pc, key),
    };
    let root = tone(c.root, key);
    let at = LETTERS.iter().position(|l| root.starts_with(l.0)).unwrap_or(0);
    let (letter, plain) = LETTERS[(at + letters) % 7];
    match (pc as i32 - plain + 18).rem_euclid(12) - 6 {
        0 => letter.to_string(),
        1 => format!("{letter}♯"),
        -1 => format!("{letter}♭"),
        _ => tone(pc, key),
    }
}

/// A key in words.
pub fn key_name(k: Key) -> String {
    format!("{} {}", tone(k.0, k), if k.1 { "minor" } else { "major" })
}

fn chord_name(c: Chord, k: Key) -> String {
    format!("{}{}", tone(c.root, k), CHORDS[c.kind].0)
}

/// Its place in the key, as a Roman numeral. The dominant of another step is named after it.
fn numeral(c: Chord, key: Key) -> String {
    const MAJOR: [&str; 12] = ["I", "♭II", "II", "♭III", "III", "IV", "♯IV", "V", "♭VI", "VI", "♭VII", "VII"];
    const MINOR: [&str; 12] = ["I", "♭II", "II", "III", "♯III", "IV", "♯IV", "V", "VI", "♯VI", "VII", "VII"];
    let step = |root: usize| (if key.1 { MINOR } else { MAJOR })[(root + 12 - key.0) % 12];
    let high = match c.name() {
        "dim" => "°",
        "dim7" => "°⁷",
        "m7♭5" => "ø⁷",
        "7" | "m7" | "maj7" => "⁷",
        _ => "",
    };
    if c.role(key) == Role::Applied {
        let goal = c.wants(key).unwrap_or(c.root);
        // the step it leads to, as it is at home in this key
        let scale: [usize; 7] = if key.1 { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] };
        let dark = scale
            .iter()
            .position(|s| *s == (goal + 12 - key.0) % 12)
            .is_some_and(|i| (scale[(i + 2) % 7] + 12 - scale[i]) % 12 == 3);
        let to = if dark { step(goal).to_lowercase() } else { step(goal).to_string() };
        return format!("{}{high} of {to}", if c.dark() { "vii" } else { "V" });
    }
    let n = step(c.root);
    format!("{}{high}", if c.dark() { n.to_lowercase() } else { n.to_string() })
}

/// A chord named by twice its step above the tonic, and one more if it is minor.
pub(crate) fn step_name(code: u32, key: Key) -> String {
    let root = (key.0 + code as usize / 2) % 12;
    numeral(Chord { root, kind: code as usize % 2, bass: root }, key)
}

/// Correlation of what sounds with the tones of a key. The profiles are Temperley's (1999),
/// who corrected those of Krumhansl and Kessler: they took the dominant for the tonic too often.
fn fit(heap: &[f64; 12], (home, minor): Key) -> f64 {
    const MAJOR: [f64; 12] = [5.0, 2.0, 3.5, 2.0, 4.5, 4.0, 2.0, 4.5, 2.0, 3.5, 1.5, 4.0];
    const MINOR: [f64; 12] = [5.0, 2.0, 3.5, 4.5, 2.0, 4.0, 2.0, 4.5, 3.5, 2.0, 1.5, 4.0];
    let p = if minor { &MINOR } else { &MAJOR };
    let mean = |v: &[f64; 12]| v.iter().sum::<f64>() / 12.0;
    let (a, b) = (mean(heap), mean(p));
    let (mut xy, mut xx, mut yy) = (0.0, 1e-12, 0.0);
    for i in 0..12 {
        let (x, y) = (heap[(home + i) % 12] - a, p[i] - b);
        (xy, xx, yy) = (xy + x * y, xx + x * x, yy + y * y);
    }
    xy / (xx * yy).sqrt()
}

/// The likeliest way through the keys; a change has its price.
fn keys(heaps: &[[f64; 12]]) -> Vec<Key> {
    const CHANGE: f64 = 4.0;
    let all: Vec<Key> = (0..24).map(|i| (i % 12, i >= 12)).collect();
    let mut best = vec![0.0f64; 24];
    let mut from: Vec<[usize; 24]> = Vec::new();
    for t in 0..heaps.len() {
        // a bar to either side
        let mut near = [0.0; 12];
        for (d, heap) in heaps.iter().enumerate().take(t + 5).skip(t.saturating_sub(4)) {
            let w = 1.0 - 0.18 * d.abs_diff(t) as f64;
            near.iter_mut().zip(heap).for_each(|(n, h)| *n += w * h);
        }
        let lead = (0..24).fold(0, |a, b| if best[b] > best[a] { b } else { a });
        let mut row = [0; 24];
        best = (0..24)
            .map(|k| {
                let go = best[lead] - CHANGE;
                row[k] = if best[k] >= go { k } else { lead };
                best[k].max(go) + fit(&near, all[k])
            })
            .collect();
        from.push(row);
    }
    let mut at = (0..24).fold(0, |a, b| if best[b] > best[a] { b } else { a });
    let mut out = vec![all[at]; heaps.len()];
    for t in (0..heaps.len()).rev() {
        out[t] = all[at];
        at = from[t][at];
    }
    out
}

/// The chord that explains best what sounds in a beat.
fn chord(heap: &[f64; 12], bass: usize, key: Key) -> Option<Chord> {
    let all: f64 = heap.iter().sum();
    let sounding = heap.iter().filter(|h| **h > 0.08 * all).count();
    if all <= 0.0 || sounding < 2 {
        return None;
    }
    let scale: &[usize] = if key.1 { &[0, 2, 3, 5, 7, 8, 11] } else { &[0, 2, 4, 5, 7, 9, 11] };
    let mut best = (f64::MIN, None);
    for root in 0..12 {
        for (kind, (_, tones)) in CHORDS.iter().enumerate() {
            let has = |i: usize| heap[(root + tones[i]) % 12] / all;
            let inside: f64 = (0..tones.len()).map(has).sum();
            let missing = (0..tones.len()).filter(|i| has(*i) < 0.04).count() as f64;
            // without its third it is no chord of this kind, without its seventh no seventh chord
            let empty = f64::from(u8::from(has(1) < 0.04)) + f64::from(u8::from(tones.len() > 3 && has(3) < 0.08));
            let home = tones.iter().filter(|t| scale.contains(&((root + **t + 12 - key.0) % 12))).count() as f64
                / tones.len() as f64;
            let score = inside - 0.10 * missing - 0.35 * empty + 0.12 * f64::from(u8::from(bass == root)) + 0.10 * home
                - 0.05 * (tones.len() as f64 - 3.0);
            if score > best.0 {
                best = (score, Some(Chord { root, kind, bass }));
            }
        }
    }
    // less than this is not a chord but a line passing through
    best.1.filter(|_| best.0 > 0.72)
}

/// Think a score through.
pub fn think(s: &Score) -> Reason {
    let (split, lines) = (s.split, notes(s));
    let count = s.steps.div_ceil(split);
    let mut heaps = vec![[0.0f64; 12]; count];
    let (mut low, mut top, mut voices) = (vec![255u8; count], vec![0u8; count], vec![0usize; count]);
    for line in &lines {
        for (b, v) in voices.iter_mut().enumerate() {
            *v += usize::from(line.iter().any(|n| n.0 < (b + 1) * split && n.0 + n.1 > b * split));
        }
        for &(from, long, key) in line {
            for b in from / split..(from + long).div_ceil(split).min(count) {
                let share = (from + long).min((b + 1) * split) - from.max(b * split);
                // what begins on the beat counts more than what passes
                let w = share as f64 / split as f64 * if from <= b * split { 1.3 } else { 0.8 };
                heaps[b][usize::from(key) % 12] += w;
                (low[b], top[b]) = (low[b].min(key), top[b].max(key));
            }
        }
    }
    let keys = keys(&heaps);
    let mut beats: Vec<Beat> = (0..count)
        .map(|b| {
            let chord = chord(&heaps[b], usize::from(low[b]) % 12, keys[b]);
            Beat { chord, key: keys[b], tension: 0.0, voices: voices[b], top: top[b] }
        })
        .collect();
    let home = main_key(&beats);
    tension(&mut beats, home);
    let mut r = Reason { split, tally: tally(&beats), beats, moments: Vec::new() };
    harmony(&mut r, &lines);
    voices_alone(&mut r, &lines);
    way(&mut r, home);
    climb(&mut r);
    answers(&mut r, &lines);
    r.moments.sort_by_key(|m| (m.span[0], m.kind as usize));
    for i in 0..r.moments.len() {
        let m = &r.moments[i];
        let at = (m.span[0] / split).min(r.beats.len() - 1);
        r.moments[i].state = state(m.kind, &r.beats, at);
    }
    r
}

/// The key of the end, if the piece spends some time in it, else of most of it.
fn main_key(beats: &[Beat]) -> Key {
    let time = |k: Key| beats.iter().filter(|b| b.key == k).count();
    let last = beats.last().map_or((0, false), |b| b.key);
    let most = beats.iter().map(|b| b.key).max_by_key(|k| time(*k)).unwrap_or(last);
    if 4 * time(last) >= time(most) { last } else { most }
}

/// Steps between two tonics around the circle of fifths, minor counted at its relative.
fn apart(a: Key, b: Key) -> usize {
    let place = |k: Key| (if k.1 { k.0 + 3 } else { k.0 }) * 7 % 12;
    let d = (place(a) + 12 - place(b)) % 12;
    d.min(12 - d)
}

fn tension(beats: &mut [Beat], home: Key) {
    let (low, high) = beats.iter().filter(|b| b.top > 0).fold((127, 0), |a, b| (a.0.min(b.top), a.1.max(b.top)));
    let mut raw: Vec<f64> = beats
        .iter()
        .map(|b| {
            let chord = b.chord.map_or(0.15, |c| {
                let tritone = match c.role(b.key) {
                    Role::Dominant | Role::Applied => 0.25 + if c.tritone() { 0.15 } else { 0.0 },
                    Role::Before => 0.12,
                    _ => 0.0,
                };
                let far = [0.0, 0.16, 0.10, 0.10, 0.14, 0.06, 0.20, 0.05, 0.12, 0.08, 0.12, 0.16];
                tritone + far[(c.root + 12 - b.key.0) % 12] + if c.bass == c.root { 0.0 } else { 0.05 }
            });
            let height = f64::from(b.top.saturating_sub(low)) / f64::from(high.saturating_sub(low).max(1));
            chord + 0.05 * apart(b.key, home) as f64 + 0.20 * height + 0.02 * b.voices as f64
        })
        .collect();
    // a listener does not forget at once
    for i in 1..raw.len() {
        raw[i] = raw[i].max(0.55 * raw[i - 1]);
    }
    let (a, z) = raw.iter().fold((f64::MAX, f64::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
    beats.iter_mut().zip(raw).for_each(|(b, v)| b.tension = (v - a) / (z - a).max(1e-9));
}

/// Chords one after another: beat where each begins, and the chord.
fn changes(beats: &[Beat]) -> Vec<(usize, Chord)> {
    let mut out: Vec<(usize, Chord)> = Vec::new();
    for (i, c) in beats.iter().enumerate().filter_map(|(i, b)| Some((i, b.chord?))) {
        if out.last().is_none_or(|(_, l)| (l.root, l.kind) != (c.root, c.kind)) {
            out.push((i, c));
        }
    }
    out
}

/// Chords that are followed by another within a bar: beat, first, next, key.
pub(crate) fn asked(beats: &[Beat]) -> Vec<(usize, Chord, Chord, Key)> {
    let near = |w: &[(usize, Chord)]| w[1].0 - w[0].0 <= 4 && w[0].1.root != w[1].1.root;
    changes(beats).windows(2).filter(|w| near(w)).map(|w| (w[0].0, w[0].1, w[1].1, beats[w[0].0].key)).collect()
}

fn tally(beats: &[Beat]) -> Tally {
    let pairs = asked(beats);
    let mut t = Tally::default();
    let want: Vec<_> = pairs.iter().filter(|p| matches!(p.1.role(p.3), Role::Dominant | Role::Applied)).collect();
    t.asked = want.len();
    t.came = want.iter().filter(|(_, a, b, k)| a.came(*b, *k)).count();
    // the same wishes against what followed other chords in the same piece
    let hits = want
        .iter()
        .flat_map(|(_, a, _, k)| pairs.iter().filter(move |p| p.1.root != a.root).map(move |p| a.came(p.2, *k)));
    let (n, yes) = hits.fold((0usize, 0usize), |s, h| (s.0 + 1, s.1 + usize::from(h)));
    t.chance = yes as f64 / n.max(1) as f64;
    t
}

/// Where a tone that sounds in the old chord is followed by its neighbour in the new one. In
/// whose line does not matter: chords are dealt out anew every time, and an ear follows the
/// step.
fn led(lines: &[Vec<Note>; LINES], split: usize, from: usize, to: usize, tone: usize, by: &[i32]) -> Option<(u8, u8)> {
    let (begin, turn, end) = (from * split, to * split, (to + 1) * split);
    let old = lines.iter().flatten().filter(|n| n.0 < turn && n.0 + n.1 > begin && usize::from(n.2) % 12 == tone);
    let new = |key: i32| lines.iter().flatten().any(|n| (turn..end).contains(&n.0) && i32::from(n.2) == key);
    old.flat_map(|n| by.iter().map(move |s| (n.2, i32::from(n.2) + s)))
        .find(|(_, k)| new(*k))
        .map(|(a, b)| (a, b as u8))
}

impl Reason {
    fn add(&mut self, kind: Kind, from: usize, to: usize, why: String) {
        let n = self.beats.len();
        let span = [from * self.split, to.clamp(from + 1, n.max(from + 1)) * self.split];
        self.moments.push(Moment { span, kind, why, state: 0 });
    }

    /// What can be said about this beat, before the next is known: chord, place in the key
    /// and what it wants.
    pub fn now(&self, beat: usize) -> String {
        let Some(b) = self.beats.get(beat) else { return String::new() };
        let Some(c) = b.chord else { return format!("{}: a line, no chord", key_name(b.key)) };
        let mut s = format!("{}: {} ({})", key_name(b.key), numeral(c, b.key), chord_name(c, b.key));
        if let Some(w) = c.wants(b.key) {
            let word = if c.role(b.key) == Role::Before { ", on the way to" } else { ", and wants" };
            s += &format!("{word} {}", tone(w, b.key));
        }
        s
    }
}

fn harmony(r: &mut Reason, lines: &[Vec<Note>; LINES]) {
    let (split, all) = (r.split, changes(&r.beats));
    for (i, &(at, c)) in all.iter().enumerate() {
        let key = r.beats[at].key;
        let end = all.get(i + 2).map_or(r.beats.len(), |x| x.0);
        let Some(&(next, n)) = all.get(i + 1) else { continue };
        let role = c.role(key);
        let (here, there) = (numeral(c, key), numeral(n, key));
        let rests = end - next >= 2 || next + 1 >= r.beats.len() || r.beats[next + 1].voices + 2 < r.beats[next].voices;
        let ends = end >= r.beats.len();
        // the other way home, without a leading tone
        if (role == Role::Before || ends) && n.root == key.0 && c.root == (key.0 + 5) % 12 && n.bass == n.root && rests
        {
            r.add(
                Kind::Release,
                next,
                end.min(next + 4),
                format!("plagal cadence, {here} → {there} in {}: home without a leading tone", key_name(key)),
            );
            continue;
        }
        let Some(want) = c.wants(key).filter(|_| next - at <= 4) else { continue };
        if role == Role::Before || n.root == c.root {
            continue;
        }
        // of a tritone one tone wants up, the other down
        let (up, down) = if c.dark() { (c.root, (c.root + 6) % 12) } else { ((c.root + 4) % 12, (c.root + 10) % 12) };
        let [u, d] = [up, down].map(|t| spelled(t, c, key));
        let because = if c.tritone() { format!("the tritone {u}–{d}") } else { format!("its leading tone {u}") };
        r.add(Kind::Expect, at, next, format!("{here} in {}: {because} wants {}", key_name(key), tone(want, key)));
        if c.came(n, key) {
            let rise = led(lines, split, at, next, up, &[1]);
            let fall = if c.tritone() { led(lines, split, at, next, down, &[-1, -2]) } else { None };
            let mut why = format!("{here} → {there} in {}", key_name(key));
            for (pair, name, word) in [(rise, &u, "rises"), (fall, &d, "falls")] {
                if let Some((_, b)) = pair {
                    why += &format!(", {name} {word} to {}", spelled(usize::from(b) % 12, n, key));
                }
            }
            // at home, on its root, after the dominant itself, and the music stays
            if role == Role::Dominant && !c.dark() && n.root == key.0 && n.bass == n.root && rests {
                r.add(Kind::Release, next, end.min(next + 4), format!("authentic cadence, {why}, and it stays"));
            } else {
                r.add(Kind::Resolve, next, next + 1, why);
            }
        } else if n.role(key) == Role::Tonic || n.role(key) == Role::Before {
            let sixth = (n.root + 12 - key.0) % 12 == if key.1 { 8 } else { 9 };
            let name = if role == Role::Dominant && sixth { "deceptive cadence: " } else { "" };
            r.add(
                Kind::Deceive,
                next,
                next + 1,
                format!(
                    "{name}{here} wanted {} and got {there} ({}) in {}",
                    tone(want, key),
                    chord_name(n, key),
                    key_name(key)
                ),
            );
        }
    }
    // a tone held over the beat into a chord that does not have it, then down by a step
    let mut last = 0;
    for line in lines {
        for w in line.windows(2) {
            let ((from, long, a), (to, _, b)) = (w[0], w[1]);
            let beat = (from / split + 1) * split;
            let held = from < beat && from + long > beat && to == from + long && to - beat <= 2 * split;
            let fall = i32::from(a) - i32::from(b);
            let Some(c) = r.beats.get(beat / split).and_then(|b| b.chord) else { continue };
            let (x, y) = (usize::from(a) % 12, usize::from(b) % 12);
            if held && (1..=2).contains(&fall) && !c.has(x) && c.has(y) && (beat / split).abs_diff(last) >= 4 {
                last = beat / split;
                let key = r.beats[last].key;
                let name = match (x + 12 - c.root) % 12 {
                    5 => "4–3",
                    2 => "9–8",
                    10 | 11 => "7–6",
                    _ => "a suspension",
                };
                let why = format!(
                    "{name}: {} is held into {} and gives way to {}",
                    tone(x, key),
                    chord_name(c, key),
                    spelled(y, c, key)
                );
                r.add(Kind::Suspend, last, to.div_ceil(split), why);
            }
        }
    }
    // the bass stays for two bars or more while at least three chords pass
    let mut from = 0;
    while from < r.beats.len() {
        let bass = |b: usize| r.beats[b].chord.map(|c| c.bass);
        let Some(tone_) = bass(from) else {
            from += 1;
            continue;
        };
        let to = (from..r.beats.len()).find(|b| bass(*b).is_some_and(|x| x != tone_)).unwrap_or(r.beats.len());
        let moves = all.iter().filter(|c| (from..to).contains(&c.0)).count();
        if to - from >= 8 && moves >= 3 {
            let key = r.beats[from].key;
            r.add(Kind::Stand, from, to, format!("pedal point: {} stays below {moves} chords", tone(tone_, key)));
        }
        from = to.max(from + 1);
    }
}

/// All in one tone, and one alone.
fn voices_alone(r: &mut Reason, lines: &[Vec<Note>; LINES]) {
    #[derive(Clone, Copy, PartialEq)]
    enum Is {
        One,
        Alone,
        Other,
    }
    let split = r.split;
    let is: Vec<Is> = (0..r.beats.len())
        .map(|b| {
            let (from, to) = (b * split, (b + 1) * split);
            let mut same = true;
            let mut most = 0;
            let mut begun = 0;
            for s in from..to {
                let now: Vec<u8> = lines
                    .iter()
                    .filter_map(|l| {
                        let i = l.partition_point(|n| n.0 <= s).checked_sub(1)?;
                        (l[i].0 + l[i].1 > s).then_some(l[i].2)
                    })
                    .collect();
                same &= now.windows(2).all(|w| w[0] % 12 == w[1] % 12);
                most = most.max(now.len());
                begun += lines.iter().filter(|l| l.binary_search_by_key(&s, |n| n.0).is_ok()).count();
            }
            match most {
                1 if begun >= 3 && r.beats[b].top >= 55 => Is::Alone,
                2.. if same => Is::One,
                _ => Is::Other,
            }
        })
        .collect();
    let mut from = 0;
    while from < is.len() {
        let to = (from..is.len()).find(|b| is[*b] != is[from]).unwrap_or(is.len());
        let (long, before) = (to - from, from.checked_sub(1).map_or(0, |b| r.beats[b].voices));
        if is[from] == Is::One && long >= 2 {
            r.add(
                Kind::Union,
                from,
                to,
                format!(
                    "unison: up to {} voices sing the same line for {long} beats",
                    (from..to).map(|b| r.beats[b].voices).max().unwrap_or(2)
                ),
            );
        } else if is[from] == Is::Alone && long >= 3 {
            let why = format!(
                "{long} beats of one voice with nothing below it{}",
                if before >= 3 { format!(", after {before} together") } else { String::new() }
            );
            r.add(Kind::Freedom, from, to, why);
        }
        from = to;
    }
}

/// Leaving home and coming back.
fn way(r: &mut Reason, home: Key) {
    let mut left: Option<usize> = None;
    let mut b = 1;
    while b < r.beats.len() {
        let (was, is) = (r.beats[b - 1].key, r.beats[b].key);
        if was != is {
            let stays = r.beats[b..].iter().take_while(|x| x.key == is).count();
            if is == home {
                if let Some(since) = left.take().filter(|s| b - s >= 16) {
                    // it is home when its chord is there
                    let there =
                        (b..(b + 8).min(r.beats.len())).find(|x| r.beats[*x].chord.is_some_and(|c| c.root == home.0));
                    let at = there.unwrap_or(b);
                    let away = b - since;
                    r.add(
                        Kind::Reunion,
                        at,
                        at + 2,
                        format!("home in {} after {away} beats away, by way of {}", key_name(home), key_name(was)),
                    );
                }
            } else if stays >= 8 {
                left.get_or_insert(b);
                let how = match (is.0 + 12 - was.0) % 12 {
                    7 if is.1 == was.1 => "to the dominant",
                    5 if is.1 == was.1 => "to the subdominant",
                    9 if is.1 && !was.1 => "to the relative minor",
                    3 if !is.1 && was.1 => "to the relative major",
                    0 => "the same tonic in another light",
                    _ => "further away",
                };
                r.add(Kind::Depart, b, b + 2, format!("bridge from {} to {}, {how}", key_name(was), key_name(is)));
            }
        }
        b += 1;
    }
}

/// A climb of an octave or more to a height not reached in the eight bars before.
fn climb(r: &mut Reason) {
    let top: Vec<f64> = r.beats.iter().map(|b| f64::from(b.top)).collect();
    let mut b = 4;
    while b < top.len() {
        let peak = top[b] > 0.0
            && top[b.saturating_sub(32)..b].iter().all(|t| *t < top[b])
            && top.get(b + 1).is_none_or(|n| *n <= top[b]);
        // from the lowest place in the three bars before
        let from = (b.saturating_sub(12)..b).filter(|x| top[*x] > 0.0).min_by(|a, c| top[*a].total_cmp(&top[*c]));
        if let Some(from) = from.filter(|f| peak && top[b] - top[*f] >= 12.0) {
            let key = r.beats[b].key;
            let names = [from, b].map(|x| tone(r.beats[x].top as usize % 12, key));
            let why = format!(
                "the melody climbs {} semitones from {} to {}, higher than in the last eight bars",
                top[b] - top[from],
                names[0],
                names[1]
            );
            r.add(Kind::Ascend, from, b + 1, why);
            b += 8;
        }
        b += 1;
    }
}

/// The same figure in another line soon after: seven tones with the same steps and lengths.
fn answers(r: &mut Reason, lines: &[Vec<Note>; LINES]) {
    const TONES: usize = 7;
    let split = r.split;
    // pattern, line, first step, key
    type Figure = [(i32, usize); TONES - 1];
    let mut said: Vec<(Figure, usize, usize, u8)> = Vec::new();
    for (v, line) in lines.iter().enumerate() {
        for w in line.windows(TONES) {
            let figure = core::array::from_fn(|i| (i32::from(w[i + 1].2) - i32::from(w[i].2), w[i + 1].0 - w[i].0));
            let steps: std::collections::BTreeSet<i32> = figure.iter().map(|f: &(i32, usize)| f.0).collect();
            // scales and trills are everywhere and say nothing
            if steps.len() >= 4 && w[TONES - 1].0 - w[0].0 <= 4 * split * 2 {
                said.push((figure, v, w[0].0, w[0].2));
            }
        }
    }
    said.sort_by_key(|s| s.2);
    let mut last = None::<usize>;
    for (i, a) in said.iter().enumerate() {
        let beat = a.2 / split;
        if last.is_some_and(|l| beat < l + 8) {
            continue;
        }
        let found = said[..i]
            .iter()
            .rev()
            .take_while(|b| a.2 - b.2 <= 24 * split)
            .find(|b| b.0 == a.0 && b.1 != a.1 && a.2 - b.2 >= split);
        if let Some(b) = found {
            last = Some(beat);
            let away = (a.2 - b.2) as f64 / split as f64;
            let by = i32::from(a.3) - i32::from(b.3);
            let how = match by.rem_euclid(12) {
                0 => "at the same tone or an octave".to_string(),
                7 => "a fifth up".to_string(),
                5 => "a fourth up".to_string(),
                n => format!("{n} semitones up"),
            };
            r.add(
                Kind::Answer,
                beat,
                beat + 2,
                format!("imitation: the same seven tones in another voice, {how}, {away:.0} beats later"),
            );
        }
    }
}

/// Mean and spread of an axis over all 219.
fn usual(axis: usize) -> (f64, f64) {
    let all = (1..=219).filter_map(named).map(|n: &NamedQualia| f64::from(n.pcs[axis]) / 100.0);
    let n = 219.0;
    let mean = all.clone().sum::<f64>() / n;
    (mean, (all.map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt())
}

/// The nearest state among those that name the technique, by what the notes say of valence,
/// arousal, dominance, brightness, tension and hunger for a resolution. How notes become
/// these numbers is decided here and nowhere measured.
fn state(kind: Kind, beats: &[Beat], at: usize) -> u8 {
    let b = &beats[at];
    let around = &beats[at.saturating_sub(2)..(at + 3).min(beats.len())];
    let mean = |f: &dyn Fn(&Beat) -> f64| around.iter().map(f).sum::<f64>() / around.len() as f64;
    let minor = if b.key.1 { -1.0 } else { 1.0 };
    let height = (mean(&|b| f64::from(b.top)) - 74.0) / 8.0;
    let full = (mean(&|b| b.voices as f64) - 4.0) / 2.0;
    let tense = (mean(&|b| b.tension) - 0.45) / 0.2;
    let wants =
        if b.chord.is_some_and(|c| matches!(c.role(b.key), Role::Dominant | Role::Applied)) { 1.2 } else { -0.4 };
    let want = [
        (0, 0.9 * minor),
        (1, 0.5 * full + 0.5 * tense),
        (2, full),
        (4, 0.6 * minor + 0.6 * height),
        (5, tense),
        (16, wants),
    ];
    let i = KINDS.iter().position(|k| k.1 == kind).unwrap_or(0);
    WORDS[i]
        .iter()
        .filter_map(|id| index_of(id))
        .min_by(|a, c| {
            let far = |idx: u8| {
                want.iter()
                    .map(|(axis, v)| {
                        let (mean, spread) = usual(*axis);
                        let stands = named(idx).map_or(0.0, |n| (f64::from(n.pcs[*axis]) / 100.0 - mean) / spread);
                        (stands - v.clamp(-2.0, 2.0)).powi(2)
                    })
                    .sum::<f64>()
            };
            far(*a).total_cmp(&far(*c))
        })
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::{CONCERTS, Note as Written, deal};

    /// Chords of whole beats.
    fn chords(all: &[&[u8]]) -> Reason {
        let notes =
            all.iter().enumerate().flat_map(|(i, c)| c.iter().map(move |k| Written { from: 4 * i, long: 4, key: *k }));
        think(&deal(notes.collect(), 4, 100.0))
    }

    const C: &[u8] = &[48, 64, 67, 72];
    const F: &[u8] = &[53, 65, 69, 72];
    const G7: &[u8] = &[43, 65, 71, 74];
    const A: &[u8] = &[45, 64, 69, 72];

    #[test]
    fn a_dominant_wants_its_tonic_and_gets_it_or_not() {
        let r = chords(&[C, F, G7, C, C, F, G7, A, A, F, G7, C, C, C]);
        assert!(r.beats.iter().all(|b| b.key == (0, false)));
        assert_eq!(r.now(2), "C major: V⁷ (G7), and wants C");
        let at = |k: Kind| r.moments.iter().filter(|m| m.kind == k).map(|m| m.span[0] / 4).collect::<Vec<_>>();
        assert_eq!(at(Kind::Expect), [2, 6, 10]);
        assert_eq!(at(Kind::Deceive), [7]);
        assert_eq!(at(Kind::Release), [3, 11]);
        let why = |k: Kind| &r.moments.iter().find(|m| m.kind == k).unwrap().why;
        assert_eq!(why(Kind::Deceive), "deceptive cadence: V⁷ wanted C and got vi (Am) in C major");
        assert!(why(Kind::Release).contains("V⁷ → I in C major, B rises to C"), "{}", why(Kind::Release));
        assert_eq!((r.tally.asked, r.tally.came), (3, 2));
    }

    #[test]
    fn what_is_known_of_these_pieces_is_found() {
        // BWV 1047 begins and ends in F major, and all play one line from bar 103 on
        let r = think(&CONCERTS[0].score());
        assert_eq!((r.beats[0].key, r.beats.last().unwrap().key), ((5, false), (5, false)));
        let union = r.moments.iter().find(|m| m.kind == Kind::Union).unwrap();
        assert_eq!(union.span[0] / 16 + 1, 103);
        // BWV 565 is in D minor, goes to F major, and its fugue begins with one voice alone in bar 30
        let r = think(&CONCERTS[1].score());
        assert!(r.beats[0].key == (2, true) && r.beats.iter().any(|b| b.key == (5, false)));
        assert!(r.moments.iter().any(|m| m.kind == Kind::Freedom && m.span[0] / 96 + 1 == 30));
        // what dominants want comes more often than the same wish after any chord
        for c in &CONCERTS {
            let t = think(&c.score()).tally;
            assert!(t.came as f64 > 1.2 * t.chance * t.asked as f64, "{} {t:?}", c.name);
        }
    }

    #[test]
    fn every_moment_has_a_state_and_every_word_is_in_the_archive() {
        for id in WORDS.iter().flat_map(|w| w.iter()) {
            assert!(index_of(id).is_some(), "{id}");
        }
        let r = think(&CONCERTS[5].score());
        assert!(!r.moments.is_empty() && r.moments.iter().all(|m| named(m.state).is_some() && !m.why.is_empty()));
    }
}
