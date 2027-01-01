//! Which of the named states a sound resembles, while it sounds.
//!
//! Of lance-graph's 219 states 127 say something about tones: a mode, motions written in
//! degrees such as `6->5`, or a cadence by name. Those become a profile of the twelve
//! steps above home, and steps the melody and the bass take. The others say `none`,
//! `silence` or "motif returns" and are not guessed at.
//!
//! The players' cochlea is too blunt here: two tones of a chord share a place. This ear
//! has a resonator for every semitone from C3, and a tone counts where one is louder
//! than its neighbours and than what the partials of lower tones explain.
//! Neither the key nor the piece is known. Home is found together with the mode, as the
//! pair that explains best what was heard in the last seconds.
//!
//! It says what a sound resembles in an archive. It does not say what anybody feels.

use crate::RATE;
use core::f64::consts::{PI, TAU};
use lance_graph_contract::qualia_profile::{NamedQualia, index_of, named};
use ndarray::simd::F64x8;
use std::sync::LazyLock;

/// How many of the 219 say something about tones.
pub const KNOWN: usize = 127;
/// Id; modes it names; modes of the songs it is linked to, where it names none; motions;
/// tones it holds; cadences its words name; whether it borrows the minor fourth chord;
/// whether it goes round vi IV I V. Read out of the archive's musical file,
/// `data/qualia/calibrated_219.music_enriched.json`, the modes of the songs out of the
/// conversation it came from.
type Row = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, bool, bool);
#[rustfmt::skip]
const ROWS: [Row; KNOWN] = [
    ("anger_clean_no", "mixolydian", "", "", "", "", false, false),
    ("anger_controlled_cut", "aeolian dorian", "", "", "", "", false, false),
    ("anger_righteous_heat", "dorian", "", "5->1", "", "", false, false),
    ("anger_tired", "aeolian", "", "b6->5", "", "", false, false),
    ("authorship_listening_first", "", "", "", "4", "", false, false),
    ("authorship_non_possessive", "", "", "", "", "plagal", false, false),
    ("awe_breath_taken", "", "", "", "4", "", false, false),
    ("awe_cosmic_smallness", "", "", "", "", "pedal", false, false),
    ("awe_sacred_light", "dorian lydian", "", "", "", "plagal", false, false),
    ("awe_vast_open_sky", "lydian", "", "", "", "", false, false),
    ("awe_wordless_yes", "", "", "", "", "plagal", false, false),
    ("becoming_self_trust", "", "", "", "", "pedal", false, false),
    ("becoming_without_announcement", "", "", "", "", "authentic", false, false),
    ("courage_public_stand", "dorian", "", "", "", "", false, false),
    ("courage_quiet_step_forward", "dorian", "", "", "", "authentic", false, false),
    ("courage_repeat_attempt", "aeolian dorian", "", "", "", "", false, false),
    ("courage_voice_unsteady", "", "", "", "4", "", false, false),
    ("curiosity_hungry_focus", "", "", "", "", "pedal", false, false),
    ("curiosity_open_ear", "", "", "", "4", "", false, false),
    ("curiosity_playful_probe", "mixolydian", "", "", "", "", false, false),
    ("curiosity_wide_eyes", "lydian", "", "", "", "", false, false),
    ("death_grief_without_story", "aeolian dorian", "", "", "", "", false, false),
    ("death_sacred_end", "", "", "", "", "plagal", false, false),
    ("desire_body_first", "", "", "3->5", "", "", false, false),
    ("desire_slow_burn", "dorian", "", "6->5", "4", "pedal", false, false),
    ("desire_tender_request", "", "ionian", "4->3 2->1", "", "plagal", true, false),
    ("desire_unapologetic_pull", "mixolydian", "", "3->5 5->1", "", "", false, false),
    ("desire_want_with_teeth", "", "dorian", "6->b6", "", "", false, false),
    ("devotion_after_fight", "", "", "4->3 2->1 6->5", "", "plagal authentic", false, false),
    ("devotion_bold_yes", "ionian", "", "3->5 5->1 2->3", "", "authentic", false, false),
    ("devotion_clarity_kiss", "ionian mixolydian", "", "2->3 3->5 5->1", "", "authentic", false, false),
    ("devotion_forgive_and_hold_line", "", "mixolydian aeolian", "4->3 6->5 2->1", "", "plagal deceptive", true, false),
    ("devotion_gentle_guardian", "ionian", "", "3->2->1 5->6", "", "plagal authentic", false, false),
    ("devotion_heartbeat_oath", "mixolydian", "", "3->5 6->5", "5", "", false, false),
    ("devotion_held_after_break", "", "", "4->3 2->1 6->5", "", "plagal", false, false),
    ("devotion_honeyed_confession", "mixolydian", "", "2->3 3->5 6->5", "4", "", false, false),
    ("devotion_hurt_but_here", "aeolian", "", "b6->5 4->3 2->1", "", "plagal deceptive", true, false),
    ("devotion_jealous_prayer", "dorian", "", "6->b6 4->b3", "4", "", false, false),
    ("devotion_last_train_home", "", "ionian aeolian", "3->2 2->1 6->5", "", "", false, true),
    ("devotion_love_as_act", "", "", "", "", "plagal", false, false),
    ("devotion_oath_in_minor", "aeolian", "", "b6->5 3->2", "", "deceptive", false, false),
    ("devotion_sacrament_of_ordinary", "dorian", "", "6->5 4->3", "", "plagal", false, false),
    ("devotion_shelter_in_public", "ionian mixolydian", "", "1->2->3 2->1", "4", "plagal", false, false),
    ("devotion_stay_when_ugly", "ionian", "", "6->5 2->1", "4", "plagal authentic", true, false),
    ("devotion_total_presence", "", "", "", "", "pedal", false, false),
    ("devotion_unconditional_soft", "ionian", "", "3->2->1 6->5", "", "plagal", false, false),
    ("devotion_unseen_labor", "aeolian", "", "b6->5", "", "pedal", false, false),
    ("devotion_vigil", "aeolian", "", "b6->5", "4 1", "pedal", false, false),
    ("devotion_without_reward", "", "", "", "", "plagal", false, false),
    ("devotion_worship_without_church", "dorian", "", "1->2->b3", "4 6", "plagal pedal", false, false),
    ("devotion_yes_with_fear", "", "", "", "4", "plagal deceptive", true, false),
    ("discovery_pattern_click", "", "", "", "", "authentic", false, false),
    ("discovery_unexpected_truth", "", "", "", "4", "", false, false),
    ("discovery_world_reenchanted", "lydian", "", "", "", "plagal", false, false),
    ("ending_finality", "", "", "", "", "pedal", false, false),
    ("endurance_dignified_silence", "aeolian", "", "b6->5", "5", "", false, false),
    ("endurance_ritual_breathing", "dorian", "", "1->2->b3", "4 6", "plagal pedal", false, false),
    ("faith_quiet_yes", "", "", "", "", "plagal", false, false),
    ("faith_unprovable_ground", "", "", "", "", "pedal", false, false),
    ("grief_private_weight", "aeolian", "", "b6->5", "", "", false, false),
    ("grief_sacred_mourning", "dorian", "", "1->2->b3", "4", "plagal", false, false),
    ("grief_soft_acceptance", "", "", "4->3 2->1", "", "plagal", false, false),
    ("grief_unfinished_sentence", "", "aeolian", "", "4", "", false, false),
    ("innocence_before_knowing", "ionian", "", "", "", "", false, false),
    ("innocence_first_light", "ionian", "", "", "", "", false, false),
    ("innocence_playful_hum", "", "", "", "", "pedal", false, false),
    ("innocence_unquestioned_trust", "ionian", "", "3->2->1 6->5", "", "plagal", false, false),
    ("innocence_vulnerable_smile", "", "", "4->3", "", "plagal authentic", true, false),
    ("integration_final_truth", "", "", "", "", "authentic", false, false),
    ("integration_present_wholeness", "", "", "", "", "pedal", false, false),
    ("integration_soft_arrival", "", "dorian lydian", "", "", "plagal", false, false),
    ("integration_whole_with_scar", "", "dorian aeolian", "", "", "authentic", false, false),
    ("integration_yes_and_no", "dorian aeolian", "", "", "", "", false, false),
    ("liberation_bare_spine", "ionian", "", "3->5 5->1", "", "authentic", false, false),
    ("longing_body_memory", "", "", "6->5 3->5", "4", "", false, false),
    ("longing_bright_edge", "ionian", "", "2->3 3->5 6->5", "", "plagal deceptive", true, false),
    ("longing_choir_ache", "dorian", "", "1->2->b3", "4 6", "plagal", false, false),
    ("longing_clean_hurt", "aeolian", "", "3->2 2->1 6->5", "", "plagal", false, false),
    ("longing_defiant_reach", "dorian mixolydian", "", "3->5 5->1", "", "deceptive", false, false),
    ("longing_doorway_pause", "", "", "", "4", "", false, false),
    ("longing_hollow_room", "aeolian", "", "3->2 b6->5", "", "", false, false),
    ("longing_knife_softly", "", "dorian", "6->b6 4->3", "", "plagal deceptive", true, false),
    ("longing_moonlit_pull", "dorian", "", "6->5", "4", "", false, false),
    ("longing_open_hands", "", "ionian aeolian", "6->5 2->1", "4", "plagal deceptive", true, false),
    ("longing_phone_in_hand", "aeolian", "", "3->2", "4", "", false, false),
    ("longing_prayer_disguised", "dorian", "", "1->2->b3", "4 6", "plagal", false, false),
    ("longing_snowglobe_memory", "", "ionian", "3->2 6->5", "", "", false, true),
    ("longing_sunrise_text", "", "", "2->3", "4", "authentic deceptive", false, false),
    ("longing_sweet_surrender", "", "", "4->3 2->1 6->5", "", "plagal", true, false),
    ("longing_train_window", "", "ionian", "6->5 3->2", "", "", false, true),
    ("longing_warm_regret", "", "ionian", "4->3 3->2 6->5", "", "plagal", false, true),
    ("loss_control_silent_panic", "", "aeolian", "", "", "", false, false),
    ("love_benevolent_regard", "", "", "", "", "plagal", false, false),
    ("love_unconditional", "", "", "", "", "pedal", false, false),
    ("meaning_sufficient", "", "", "", "", "pedal", false, false),
    ("play_childlike_energy", "ionian", "", "", "", "", false, false),
    ("play_light_feet", "mixolydian", "", "", "", "", false, false),
    ("play_teasing_wink", "", "", "", "4", "", false, false),
    ("power_commanding_voice", "ionian", "", "", "", "authentic", false, false),
    ("power_crowned_after_cost", "dorian", "", "", "", "", false, false),
    ("power_dangerous_calm", "", "dorian", "", "", "pedal", false, false),
    ("power_rooted_presence", "", "", "", "5", "pedal", false, false),
    ("purpose_service", "", "", "", "", "plagal", false, false),
    ("rebirth_fragile_yes", "", "", "", "", "plagal", false, false),
    ("rebirth_light_returns", "lydian", "", "", "", "", false, false),
    ("release_acceptance", "", "", "", "", "plagal", false, false),
    ("release_laughter_break", "ionian", "", "", "", "", false, false),
    ("release_tears_fall", "", "", "", "", "plagal", false, false),
    ("repair_after_shatter", "", "", "4->3 2->1", "", "plagal", false, false),
    ("repair_bandage_kindness", "ionian", "", "3->2->1 6->5", "", "plagal", false, false),
    ("repair_no_promises", "", "", "", "", "pedal", false, false),
    ("repair_touch_returns", "", "", "6->5 4->3", "", "plagal authentic", true, false),
    ("return_place_unchanged", "", "", "", "", "pedal", false, false),
    ("return_without_story", "", "", "", "", "authentic", false, false),
    ("risk_blind_trust", "", "ionian", "", "", "plagal", false, false),
    ("risk_edge_peek", "", "", "", "4", "", false, false),
    ("stillness_safe_void", "", "dorian lydian", "", "", "pedal", false, false),
    ("stillness_time_stops", "", "", "", "", "pedal", false, false),
    ("surrender_exhale_finally", "", "", "", "", "plagal", false, false),
    ("surrender_no_more_fight", "", "", "", "", "pedal", false, false),
    ("surrender_soft_collapse", "", "", "", "", "plagal", false, false),
    ("trust_after_test", "", "", "", "", "authentic", false, false),
    ("trust_letting_be_held", "", "", "", "", "plagal", false, false),
    ("trust_shared_weight", "", "ionian", "", "", "", false, false),
    ("witness_end", "", "", "", "", "pedal", false, false),
    ("witness_joy", "", "", "", "", "plagal", false, false),
    ("witness_present", "", "", "", "", "pedal", false, false),
];

/// The modes by name, in the order of the circle of fifths from bright to dark.
pub const MODES: [(&str, [usize; 7]); 6] = [
    ("Lydian", [0, 2, 4, 6, 7, 9, 11]),
    ("Ionian", [0, 2, 4, 5, 7, 9, 11]),
    ("Mixolydian", [0, 2, 4, 5, 7, 9, 10]),
    ("Dorian", [0, 2, 3, 5, 7, 9, 10]),
    ("Aeolian", [0, 2, 3, 5, 7, 8, 10]),
    ("Phrygian", [0, 1, 3, 5, 7, 8, 10]),
];
type Tones = [f64; 12];
type Steps = [[f64; 12]; 12];

/// Seconds after which what was heard has faded to a third.
const FADE: f64 = 10.0;
/// Semitones with a resonator, from C3 up.
const BANK: usize = 48;
/// The leading voice is looked for from here on, G4.
const HIGH: usize = 19;
/// The bass is looked for below this, C5.
const LOW: usize = 24;
type Lanes = [[f64; 8]; BANK / 8];
/// Samples heard at a time, 10 ms.
pub const HOP: usize = 480;
/// States named in an answer.
pub const NEAR: usize = 3;
/// Floats of an answer, see [`Reader::read`].
pub const LOOK: usize = 4 + NEAR;

/// A state as tones. Without a mode it fits at any home whose cadence it shares.
struct Shape {
    what: &'static NamedQualia,
    mode: Option<usize>,
    tones: Tones,
    steps: Steps,
    bass: Steps,
}

fn unit(mut t: Tones) -> Tones {
    let size = t.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
    t.iter_mut().for_each(|v| *v /= size);
    t
}

/// One shape for every mode a state allows.
static SHAPES: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    let mut out = Vec::new();
    for (id, own, song, motions, held, cadences, borrows, round) in ROWS {
        let Some(what) = index_of(id).and_then(named) else { continue };
        let modes = if own.is_empty() { song } else { own };
        let mut wanted: Vec<Option<usize>> = (0..MODES.len())
            .filter(|m| modes.split(' ').any(|n| n.eq_ignore_ascii_case(MODES[*m].0)))
            .map(Some)
            .collect();
        if wanted.is_empty() && !motions.is_empty() {
            // a plain 3 and 6 say nothing of their size, so the usual bright and the
            // usual dark mode are both allowed, unless the chords are major
            wanted = if borrows || round { vec![Some(1)] } else { vec![Some(1), Some(4)] };
        }
        if wanted.is_empty() {
            wanted = vec![None];
        }
        for mode in wanted {
            let scale = MODES[mode.unwrap_or(1)].1;
            let degree = |d: &str| -> usize {
                let n = d.trim_start_matches('b').parse::<usize>().unwrap_or(1) - 1;
                match d {
                    "b3" => 3,
                    "b6" => 8,
                    _ => scale[n % 7],
                }
            };
            let words = |w: &'static str| w.split(' ').filter(|w| !w.is_empty());
            let mut tones = [0.0; 12];
            if mode.is_some() {
                scale.iter().for_each(|t| tones[*t] = 1.0);
            }
            tones[0] += 1.0;
            tones[7] += 0.5;
            tones[8] += if borrows { 0.5 } else { 0.0 };
            words(held).for_each(|h| tones[degree(h)] += 1.0);
            let mut steps = [[0.0; 12]; 12];
            for m in words(motions) {
                let d: Vec<usize> = m.split("->").map(degree).collect();
                d.iter().for_each(|t| tones[*t] += 0.5);
                d.windows(2).for_each(|w| steps[w[0]][w[1]] = 1.0);
            }
            let mut bass = [[0.0; 12]; 12];
            for c in words(cadences) {
                match c {
                    "plagal" => bass[5][0] = 1.0,
                    "authentic" => bass[7][0] = 1.0,
                    "deceptive" => bass[7][scale[5]] = 1.0,
                    _ => tones[0] += 1.0,
                }
            }
            for (from, to) in bass.iter().enumerate() {
                tones[from] += 0.3 * to.iter().sum::<f64>();
            }
            out.push(Shape { what, mode, tones: unit(tones), steps, bass });
        }
    }
    out
});

/// What was made of the last seconds.
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    /// Home, semitones above C.
    pub home: usize,
    /// Place in [`MODES`].
    pub mode: usize,
    /// How much better this mode at this home fits than the next other one, 0..1.
    pub sure: f64,
    /// The states it resembles most, by their number in the archive, and how well.
    pub near: [(u8, f64); NEAR],
}

/// What was heard, added up: tones, those in the bass, and the steps that melody and bass
/// took from one tone to another. Sums of it are sums of what was heard.
#[derive(Clone, Debug, Default)]
pub(crate) struct Heap {
    tones: Tones,
    low: Tones,
    steps: [Steps; 2],
    heard: f64,
}

impl Heap {
    fn numbers(&self) -> impl Iterator<Item = &f64> {
        let steps = self.steps.as_flattened().as_flattened();
        self.tones.iter().chain(&self.low).chain(steps).chain(core::iter::once(&self.heard))
    }

    fn numbers_mut(&mut self) -> impl Iterator<Item = &mut f64> {
        let steps = self.steps.as_flattened_mut().as_flattened_mut();
        self.tones.iter_mut().chain(&mut self.low).chain(steps).chain(core::iter::once(&mut self.heard))
    }

    /// Let it fade to this share.
    pub(crate) fn fade(&mut self, keep: f64) {
        self.numbers_mut().for_each(|v| *v *= keep);
    }

    /// Add so much of another.
    pub(crate) fn add(&mut self, other: &Heap, share: f64) {
        self.numbers_mut().zip(other.numbers()).for_each(|(a, b)| *a += share * b);
    }
}

/// An ear that compares.
pub struct Reader {
    cos: Lanes,
    sin: Lanes,
    push: Lanes,
    re: Lanes,
    im: Lanes,
    heap: Heap,
    /// Melody and bass: the tone, how long it has stood, and the last one that stood.
    lead: [(usize, u32, Option<usize>); 2],
    /// The same two in the last 10 ms, as semitones above C3.
    voices: [Option<usize>; 2],
}

impl Default for Reader {
    fn default() -> Self {
        let fill = |f: &dyn Fn(f64, f64) -> f64| -> Lanes {
            core::array::from_fn(|b| {
                core::array::from_fn(|k| {
                    let hz = 440.0 * 2f64.powf(((8 * b + k) as f64 - 21.0) / 12.0);
                    // as narrow as two fifths of a semitone, but never slower than 60 ms
                    f((-PI * (0.024 * hz).max(5.0) / RATE).exp(), TAU * hz / RATE)
                })
            })
        };
        let zero = [[0.0; 8]; BANK / 8];
        Reader {
            cos: fill(&|r, w| r * w.cos()),
            sin: fill(&|r, w| r * w.sin()),
            push: fill(&|r, _| 1.0 - r),
            re: zero,
            im: zero,
            heap: Heap::default(),
            lead: [(0, 0, None); 2],
            voices: [None; 2],
        }
    }
}

impl Reader {
    /// Hear 10 ms of music at 48 kHz.
    pub fn hear(&mut self, x: &[f32; HOP]) {
        let v = F64x8::from_array;
        for b in 0..BANK / 8 {
            let (c, s, p) = (v(self.cos[b]), v(self.sin[b]), v(self.push[b]));
            let (mut re, mut im) = (v(self.re[b]), v(self.im[b]));
            for x in x {
                (re, im) = (c * re - s * im + p * F64x8::splat(f64::from(*x)), s * re + c * im);
            }
            (self.re[b], self.im[b]) = (re.to_array(), im.to_array());
        }
        let keep = (-0.01 / FADE).exp();
        self.heap.fade(keep);
        self.voices = [None; 2];
        let loud: [f64; BANK] = core::array::from_fn(|i| self.re[i / 8][i % 8].hypot(self.im[i / 8][i % 8]));
        let most = loud.iter().copied().fold(0.0, f64::max);
        if most < 1e-4 {
            return;
        }
        let at = |i: usize| loud.get(i).copied().unwrap_or(0.0);
        // what is left of a tone when lower ones have taken their partials
        let own: [f64; BANK] = core::array::from_fn(|i| {
            let peak = loud[i] > at(i + 1) && (i == 0 || loud[i] >= loud[i - 1]);
            let owed = [(12, 0.5), (19, 0.4), (24, 0.3), (28, 0.25)]
                .iter()
                .filter(|(up, _)| i >= *up)
                .map(|(up, share)| share * loud[i - up])
                .fold(0.0, f64::max);
            if peak { ((loud[i] - owed) / most).max(0.0) } else { 0.0 }
        });
        for (i, o) in own.iter().enumerate().filter(|o| *o.1 > 0.1) {
            self.heap.tones[i % 12] += o.sqrt();
            self.heap.heard += 1.0;
        }
        // the leading voice is the highest tone, the bass the lowest
        let top = own.iter().rposition(|o| *o > 0.3).filter(|i| *i >= HIGH);
        let low = own.iter().position(|o| *o > 0.15).filter(|i| *i < LOW);
        if let Some(i) = low {
            self.heap.low[i % 12] += 1.0;
        }
        self.voices = [top, low];
        for ((tone, lead), steps) in [top, low].iter().zip(&mut self.lead).zip(&mut self.heap.steps) {
            let Some(tone) = tone.map(|t| t % 12) else { continue };
            (lead.0, lead.1) = if tone == lead.0 { (tone, lead.1 + 1) } else { (tone, 1) };
            // a tone that stood for 80 ms was meant
            if lead.1 == 8 {
                if let Some(from) = lead.2.filter(|l| *l != tone) {
                    steps[from][tone] += 1.0;
                }
                lead.2 = Some(tone);
            }
        }
    }

    /// What it resembles, once there was something to hear.
    pub fn now(&self) -> Option<Reading> {
        self.heap.reading()
    }

    /// What was heard, fading.
    pub(crate) fn heap(&self) -> &Heap {
        &self.heap
    }

    /// The bass, a step above C, if one has stood for 80 ms well below the leading voice.
    pub(crate) fn bass(&self) -> Option<usize> {
        let [top, low] = self.voices;
        let low = low.filter(|l| top.is_some_and(|t| t >= l + 5))?;
        (self.lead[1].0 == low % 12 && self.lead[1].1 >= 8).then_some(low % 12)
    }

    /// The same as numbers: whether there is anything, home, mode, how sure, and the
    /// states by their number in the archive.
    pub fn read(&self, out: &mut [f32; LOOK]) {
        *out = [0.0; LOOK];
        if let Some(r) = self.now() {
            out[..4].copy_from_slice(&[1.0, r.home as f32, r.mode as f32, r.sure as f32]);
            out[4..].iter_mut().zip(r.near).for_each(|(o, n)| *o = f32::from(n.0));
        }
    }
}

/// Every pair of home and mode: how well it fits.
pub(crate) type Keys = [[f64; MODES.len()]; 12];

impl Heap {
    /// What it resembles.
    pub(crate) fn reading(&self) -> Option<Reading> {
        self.at(None)
    }

    /// How well every pair of home and mode fits.
    pub(crate) fn keys(&self) -> Option<Keys> {
        if self.heard < 1.0 {
            return None;
        }
        let (tones, low) = (unit(self.tones), unit(self.low));
        let mut keys = [[f64::MIN; MODES.len()]; 12];
        for shape in SHAPES.iter() {
            let Some(mode) = shape.mode else { continue };
            for (home, keys) in keys.iter_mut().enumerate() {
                let tone = (0..12).map(|i| shape.tones[i] * tones[(home + i) % 12]).sum::<f64>();
                keys[mode] = keys[mode].max(tone + 0.3 * low[home]);
            }
        }
        Some(keys)
    }

    /// What it resembles, at the home and in the mode that are given or else found.
    pub(crate) fn at(&self, given: Option<(usize, usize)>) -> Option<Reading> {
        if self.heard < 1.0 {
            return None;
        }
        let (tones, low) = (unit(self.tones), unit(self.low));
        let size = |s: &Steps| s.as_flattened().iter().map(|v| v * v).sum::<f64>().sqrt();
        let walked = [size(&self.steps[0]), size(&self.steps[1])];
        // best of every state, and of every pair of home and mode
        let mut best: Vec<(f64, usize, &Shape)> = Vec::new();
        let keys = self.keys()?;
        for shape in SHAPES.iter() {
            let asked = [&shape.steps, &shape.bass];
            let mut top = (f64::MIN, 0);
            let homes = given.map_or(0..12, |g| g.0..g.0 + 1);
            for home in homes {
                let tone = (0..12).map(|i| shape.tones[i] * tones[(home + i) % 12]).sum::<f64>();
                // a bass stands on home more often than elsewhere
                let key = tone + 0.3 * low[home];
                let mut fit = key;
                for (k, want) in asked.iter().enumerate() {
                    let both = size(want) * walked[k];
                    if both > 0.0 {
                        let met: f64 = (0..144)
                            .map(|i| want[i / 12][i % 12] * self.steps[k][(home + i / 12) % 12][(home + i) % 12])
                            .sum();
                        fit += 0.3 * met / both;
                    }
                }
                if fit > top.0 {
                    top = (fit, home);
                }
            }
            best.push((top.0, top.1, shape));
        }
        let all = || (0..72).map(|k| (keys[k / 6][k % 6], k / 6, k % 6));
        let (fit, home, mode) = match given {
            Some((home, mode)) => (keys[home][mode], home, mode),
            None => all().max_by(|a, b| a.0.total_cmp(&b.0))?,
        };
        let next = all().filter(|k| (k.1, k.2) != (home, mode)).map(|k| k.0).fold(f64::MIN, f64::max);
        // of the states only those at this home
        best.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut near = [(0, 0.0); NEAR];
        let mut n = 0;
        for (fit, at, shape) in best {
            let id = index_of(shape.what.id)?;
            if n < NEAR && at == home && near[..n].iter().all(|x| x.0 != id) {
                near[n] = (id, fit);
                n += 1;
            }
        }
        Some(Reading { home, mode, sure: (10.0 * (fit - next)).clamp(0.0, 1.0), near })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chords of bare partials, a second each: bass, middle and leading voice as steps
    /// above `home`, which is given as a frequency.
    fn read(home: f64, chords: &[[i32; 3]]) -> Option<Reading> {
        let mut r = Reader::default();
        for (n, chord) in chords.iter().cycle().take(16).enumerate() {
            for hop in 0..100 {
                r.hear(&core::array::from_fn(|i| {
                    let t = ((n * 100 + hop) * HOP + i) as f64 / RATE;
                    let voice = |s: &i32| {
                        let hz = home * 2f64.powf(f64::from(*s) / 12.0);
                        (1..5).map(|k| (TAU * hz * f64::from(k) * t).sin() / f64::from(k)).sum::<f64>()
                    };
                    (0.1 * chord.iter().map(voice).sum::<f64>()) as f32
                }));
            }
        }
        r.now()
    }

    #[test]
    fn it_finds_home_and_mode_in_any_key() {
        // i VII v i with the sixth of Dorian on top, and I V IV I
        let dorian = [[0, 15, 24], [0, 19, 21], [10, 14, 17], [0, 19, 15], [5, 21, 24], [0, 15, 19]];
        let ionian = [[0, 16, 19], [7, 14, 23], [5, 17, 21], [0, 16, 24], [0, 19, 16]];
        for (home, name) in [(146.83, 2), (196.0, 7), (174.61, 5)] {
            let (d, i) = (read(home, &dorian).unwrap(), read(home, &ionian).unwrap());
            assert_eq!((d.home, MODES[d.mode].0), (name, "Dorian"), "{d:?}");
            assert_eq!((i.home, MODES[i.mode].0), (name, "Ionian"), "{i:?}");
            assert!(d.near.iter().all(|n| n.0 != 0) && d.near != i.near);
        }
    }

    #[test]
    fn silence_resembles_nothing() {
        let mut r = Reader::default();
        (0..300).for_each(|_| r.hear(&[0.0; HOP]));
        assert!(r.now().is_none());
    }

    #[test]
    fn every_row_is_one_of_the_219_and_says_something() {
        for r in ROWS {
            assert!(index_of(r.0).is_some(), "{}", r.0);
            assert!([r.1, r.2, r.3, r.4, r.5].iter().any(|w| !w.is_empty()), "{}", r.0);
        }
        assert!(SHAPES.len() >= KNOWN);
    }
}
