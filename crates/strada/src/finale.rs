//! The last act of STRADA I: a concerto for a C64 and an orchestra.
//!
//! The circle did not close: it came back a comma too high. Both take the tone it reached
//! as home.
//!
//! 1. *Call and answer*, like bridge and chorus. The chip calls with an arpeggio and a
//!    slide; the strings answer with the same motif, tone for tone, and what was an
//!    arpeggio is a run now and the slide a glide of the finger. Twice.
//! 2. *Canon.* Three phrases fit over one ground. The violins have the first; while they
//!    go on to the second the chip has the first; and then all three sound at once.
//! 3. *The circle again*, in chords: F C G D A E, every root a pure fifth above the last
//!    and every chord pure in itself. So home moves once more, by 81/80. The violins
//!    climb, the chip descends against them.
//! 4. The end is one chord of everybody.
//!
//! The first chip is the soloist here and is heard as it is. The strings read two more,
//! see [`crate::orchestra`].

use crate::circle::Fifths;
use crate::compose::PURE;
use crate::tune::{Instrument, Line, Note, PULSE, SAW, TRIANGLE};

/// Frames to half a beat; eight of them to a bar.
const HALF: u32 = 13;
const BAR: u32 = 8 * HALF;
/// Frames of music, and of the hall after it.
pub const FRAMES: u32 = 32 * BAR + 220;

/// What stands above the root instead of or as a third.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Third {
    Minor,
    Major,
    Fourth,
}
use Third::{Fourth, Major, Minor};

/// Steps above A4 and half beats.
type Tones = &'static [(i32, u32)];

/// Root above A, its third, and how loud the strings are.
const BARS: [(i32, Third, u8); 30] = [
    // a call, its answer, and both once more
    (0, Minor, 8),
    (10, Major, 8),
    (0, Minor, 11),
    (10, Major, 11),
    (3, Major, 8),
    (5, Major, 8),
    (3, Major, 12),
    (7, Major, 12),
    // the ground, three times
    (0, Minor, 9),
    (10, Major, 9),
    (3, Major, 10),
    (5, Major, 10),
    (0, Minor, 10),
    (10, Major, 10),
    (3, Major, 10),
    (5, Major, 11),
    (0, Minor, 11),
    (10, Major, 11),
    (3, Major, 12),
    (5, Major, 12),
    // the fourth that wanted to fall through the whole piece, once more
    (0, Fourth, 9),
    // the circle
    (8, Major, 11),
    (3, Major, 11),
    (10, Major, 12),
    (5, Major, 13),
    (0, Major, 13),
    (7, Major, 14),
    // home, where it is now
    (5, Major, 14),
    (0, Major, 14),
    // three bars long
    (0, Major, 15),
];
const CANON: usize = 8;
const FOURTH: usize = 20;
const CIRCLE: core::ops::Range<usize> = 21..27;
const LAST: usize = BARS.len() - 1;

/// The three phrases of the canon, four bars each: a chant, an answer, a dance. On every
/// strong beat each has a tone of the chord, and never all the same one.
const PHRASES: [[Tones; 4]; 3] = [
    [&[(12, 4), (7, 4)], &[(10, 4), (14, 4)], &[(15, 6), (14, 2)], &[(12, 4), (9, 4)]],
    [
        &[(15, 2), (14, 2), (12, 2), (10, 2)],
        &[(14, 2), (12, 2), (10, 2), (7, 2)],
        &[(7, 2), (10, 2), (15, 2), (10, 2)],
        &[(5, 2), (9, 2), (17, 2), (14, 2)],
    ],
    [
        &[(7, 1), (12, 1), (15, 1), (19, 1), (15, 1), (12, 1), (7, 1), (12, 1)],
        &[(5, 1), (10, 1), (14, 1), (17, 1), (14, 1), (10, 1), (14, 1), (17, 1)],
        &[(19, 1), (15, 1), (10, 1), (7, 1), (10, 1), (15, 1), (19, 1), (22, 1)],
        &[(21, 1), (17, 1), (12, 1), (9, 1), (12, 1), (17, 1), (21, 1), (17, 1)],
    ],
];

/// The motifs of the call, two bars each. Where the last number is 1 an arpeggio starts on
/// that tone.
type Motif = &'static [(i32, u32, u8)];
const CALLS: [[Motif; 2]; 2] = [
    [&[(0, 4, 1), (15, 4, 0)], &[(14, 2, 0), (10, 6, 0)]],
    [&[(19, 3, 0), (15, 1, 0), (10, 4, 0)], &[(-7, 4, 1), (12, 4, 0)]],
];
/// Where the second answer does not stay but leads on.
const ONWARD: Motif = &[(-5, 4, 1), (14, 4, 0)];

fn motif(i: usize) -> Motif {
    if i == 7 { ONWARD } else { CALLS[i / 4][i % 2] }
}

/// What the first violins play in a bar.
fn violins(i: usize) -> Tones {
    match i {
        CANON..FOURTH => PHRASES[(i - CANON) / 4][(i - CANON) % 4],
        20 => &[(5, 8)],
        21 => &[(0, 2), (3, 2), (8, 4)],
        22 => &[(10, 2), (7, 2), (10, 4)],
        23 => &[(10, 2), (14, 2), (17, 4)],
        24 => &[(17, 2), (12, 2), (21, 4)],
        25 => &[(19, 2), (16, 2), (19, 4)],
        26 => &[(14, 2), (11, 2), (19, 4)],
        27 => &[(21, 4), (17, 4)],
        28 => &[(19, 6), (16, 2)],
        29 => &[(12, 18), (12, 4)],
        _ => &[],
    }
}

/// What the chip sings in a bar.
fn chip(i: usize) -> Tones {
    match i {
        // one phrase behind
        12..=19 => PHRASES[(i - CANON) / 4 - 1][(i - CANON) % 4],
        21 => &[(15, 4), (12, 4)],
        22 => &[(10, 4), (7, 4)],
        23 => &[(5, 4), (2, 4)],
        24 => &[(9, 4), (5, 4)],
        25 => &[(4, 4), (0, 4)],
        26 => &[(2, 4), (-1, 4)],
        27 => &[(9, 4), (5, 4)],
        // and now they say the same
        28 => &[(19, 6), (16, 2)],
        29 => &[(12, 18), (12, 4)],
        _ => &[],
    }
}

/// The roots of all bars in Hz, in the octave above `a`.
fn roots(a: f64, fifths: Fifths) -> [f64; BARS.len()] {
    let pure = fifths == Fifths::Pure;
    let sixth = if pure { PURE[8] } else { 2f64.powf(8.0 / 12.0) };
    let fold = |x: f64| x / 2f64.powf(x.log2().floor());
    let home = a * if pure { fold(sixth * fifths.ratio().powi(4)) } else { 1.0 };
    core::array::from_fn(|i| {
        let step = PURE[BARS[i].0 as usize];
        match i {
            _ if CIRCLE.contains(&i) => a * fold(sixth * fifths.ratio().powi((i - CIRCLE.start) as i32)),
            _ if i < CIRCLE.start => a * step,
            _ => home * step,
        }
    })
}

/// The same tone in the octave from `low` up.
fn from(low: f64, hz: f64) -> f64 {
    hz / 2f64.powf((hz / low).log2().floor())
}

const MINOR: &[f64] = &[1.0, 1.2, 1.5, 2.0];
const MAJOR: &[f64] = &[1.0, 1.25, 1.5, 2.0];
const FOURTHS: &[f64] = &[1.0, 4.0 / 3.0, 1.5, 2.0];
/// The arpeggios of the calls, which a bow takes for runs.
const RUN: [&[f64]; 2] = [&[1.0, 1.2, 1.5, 2.0, 2.4], &[1.0, 1.25, 1.5, 2.0, 2.5, 3.0]];

/// Steps of a chip's volume, frame and value.
type Swell = Vec<(u32, u8)>;

/// The notes of one chip: each voice may change its instrument from note to note.
#[derive(Default)]
struct Chip(Vec<Line>);

impl Chip {
    fn put(&mut self, voice: usize, sound: Instrument, note: Note) {
        match self.0.iter_mut().find(|l| l.voice == voice && l.sound == sound) {
            Some(line) => line.notes.push(note),
            None => self.0.push(Line { voice, sound, notes: vec![note] }),
        }
    }
}

/// Everything from frame `start` on for three chips, the soloist, the low strings with the
/// drum, and the violins; and the volume of each. `a` is the A4 that the circle reached.
pub fn finale(start: u32, a: f64, fifths: Fifths) -> ([Vec<Line>; 3], [Swell; 3]) {
    let root = roots(a, fifths);
    let soft = Instrument { ad: 0x6A, release: 9, vibrato: [14.0, 5.4, 0.3], slide: 7, ..SAW };
    let low = Instrument { ad: 0x5A, vibrato: [8.0, 4.8, 0.4], ..soft };
    let skin = Instrument { ad: 0x00, release: 0, vibrato: [0.0; 3], ..TRIANGLE };
    let lead = Instrument { ad: 0x19, slide: 7, ..PULSE };
    let run =
        |sound: Instrument, major: bool| Instrument { chord: RUN[usize::from(major)], vibrato: [0.0; 3], ..sound };
    let harp = |chord| Instrument { ad: 0x0A, width: [0.5, 0.0, 0.0], vibrato: [0.0; 3], chord, ..PULSE };
    let foot = Instrument { ad: 0x08, vibrato: [0.0; 3], ..TRIANGLE };
    let mut chips: [Chip; 3] = Default::default();
    let mut swell = Vec::new();

    for (i, &(step, third, level)) in BARS.iter().enumerate() {
        let at = start + i as u32 * BAR;
        let last = i == LAST;
        let note = |from: u32, len: u32, hz: f64, level: u8| Note {
            start: at + from * HALF,
            len: len * HALF,
            hz,
            level: level.min(15),
            slur: false,
        };
        // a tone stands pure in its chord, in the octave it was written in
        let pure = |tone: i32| {
            let near = a * 2f64.powf(f64::from(tone) / 12.0);
            from(near / 2f64.sqrt(), root[i] * PURE[(tone - step).rem_euclid(12) as usize])
        };
        // tones one after the other; before the very last there is a breath
        let line = |tones: Tones, level: u8, slurred: bool| {
            let mut t = 0;
            tones
                .iter()
                .enumerate()
                .map(|(k, &(tone, len))| {
                    let n = Note { slur: slurred && k > 0, ..note(t, len, pure(tone), level) };
                    t += len + if last { 2 } else { 0 };
                    n
                })
                .collect::<Vec<_>>()
        };
        let middle = root[i]
            * PURE[match third {
                Minor => 3,
                Major => 4,
                Fourth => 5,
            }];
        let [solo, deep, high] = &mut chips;

        // ---- the strings
        let calls = matches!(i, 0 | 1 | 4 | 5);
        let strings = !calls;
        if i < CANON {
            // one motif for both: the chip has it in the call, the strings in the answer
            let (who, sound, level) = if calls { (&mut *solo, lead, 12) } else { (&mut *high, soft, level) };
            let (mut t, mut plain) = (0, false);
            for &(tone, len, arpeggio) in motif(i) {
                let sound = if arpeggio == 1 { run(sound, third == Major) } else { sound };
                // from one plain tone to the next it slides
                let slur = plain && arpeggio == 0;
                who.put(0, sound, Note { slur, ..note(t, len, pure(tone), level) });
                (t, plain) = (t + len, arpeggio == 0);
            }
        }
        for n in line(violins(i), level, false) {
            high.put(0, soft, n);
        }
        let inner = level.saturating_sub(2);
        let strokes: &[(u32, u32)] = match i {
            LAST => &[(0, 18), (20, 4)],
            _ if CIRCLE.contains(&i) => &[(0, 2), (2, 2), (4, 2), (6, 2)],
            _ => &[(0, 4), (4, 4)],
        };
        if strings {
            if (16..FOURTH).contains(&i) {
                // the third voice of the canon is the chant again
                line(PHRASES[0][(i - CANON) % 4], level, false).into_iter().for_each(|n| high.put(1, soft, n));
            }
            for &(t, len) in strokes {
                if !(16..FOURTH).contains(&i) {
                    high.put(1, soft, note(t, len, from(if last { 500.0 } else { 350.0 }, middle), inner));
                }
                high.put(2, soft, note(t, len, from(250.0, 1.5 * root[i]), inner));
                let tenor = if third == Fourth { root[i] } else { middle };
                deep.put(0, low, note(t, len, from(131.0, tenor), inner));
            }
            for &(t, len) in if CIRCLE.contains(&i) { &[(0, 4), (4, 4)] } else { strokes } {
                deep.put(1, low, note(t, len, from(65.0, root[i]), level));
            }
        }

        // ---- the chip
        line(chip(i), 11, false).into_iter().for_each(|n| solo.put(0, lead, n));
        let chord = harp(match third {
            Minor => MINOR,
            Major => MAJOR,
            Fourth => FOURTHS,
        });
        let harps: &[(u32, u32)] = match i {
            _ if calls => &[(0, 8)],
            12..FOURTH => &[(0, 4), (4, 4)],
            FOURTH => &[(0, 8)],
            21..LAST => &[(0, 2), (2, 2), (4, 2), (6, 2)],
            LAST => &[(0, 18), (20, 4)],
            _ => &[],
        };
        for &(t, len) in harps {
            solo.put(1, chord, note(t, len, from(if i < 21 { 200.0 } else { 300.0 }, root[i]), 7));
        }
        let steps: &[(u32, u32)] = match i {
            _ if calls => &[(0, 2), (2, 2), (4, 2), (6, 2)],
            8..=19 => &[(0, 2), (2, 2), (4, 2), (6, 2)],
            21..LAST => &[(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1), (6, 1), (7, 1)],
            LAST => &[(0, 18), (20, 4)],
            _ => &[],
        };
        for (k, &(t, len)) in steps.iter().enumerate() {
            // the ground walks in octaves
            let up = if i >= 8 && k % 2 == 1 { 2.0 } else { 1.0 };
            solo.put(2, foot, note(t, len, up * from(82.0, root[i]), 10));
        }

        // ---- the kettledrums have home and its fifth, and keep still where neither fits
        let home = if i < CIRCLE.start + 4 { a } else { root[LAST] };
        let drum = if matches!(step, 0 | 5) { from(82.0, home) } else { from(82.0, 1.5 * home) };
        let mut hit = |t: u32, level: u8| {
            deep.put(2, skin, Note { start: at + t, len: 4, hz: drum, level, slur: false });
        };
        let roll = match i {
            FOURTH => BAR / 4..BAR,
            LAST => 0..18 * HALF,
            _ => 0..0,
        };
        let long = roll.len() as u32;
        for k in 0..long / 4 {
            hit(roll.start + 4 * k, 2 + (k * if last { 9 } else { 6 } * 4 / long) as u8);
        }
        let beats: &[(u32, u8)] = match i {
            _ if !matches!(step, 0 | 5 | 7) => &[],
            2 | 7 => &[(0, 0), (6, 3)],
            12..FOURTH => &[(0, 3)],
            _ if CIRCLE.contains(&i) => &[(0, 0), (4, 4), (6, 3)],
            27 | 28 => &[(0, 0), (4, 2)],
            LAST => &[(20, 0)],
            _ => &[],
        };
        for &(t, less) in beats {
            hit(t * HALF, level - less);
        }

        // the arm follows the volume of its chip
        let loud = match i {
            0..CANON => 11,
            8..12 => 10,
            12..16 => 11,
            16..FOURTH => 12,
            FOURTH => 9,
            21 | 22 => 11,
            23 | 24 => 12,
            25..LAST => 14,
            _ => 12,
        };
        swell.push((at, loud));
        if i == FOURTH {
            swell.extend([(at + 40, 10), (at + 80, 11)]);
        }
        if last {
            swell.extend([(at + 90, 13), (at + 170, 15)]);
        }
    }
    let solo = vec![
        (start, 11),
        (start + 12 * BAR, 12),
        (start + CIRCLE.start as u32 * BAR, 13),
        (start + LAST as u32 * BAR, 15),
    ];
    (chips.map(|c| c.0), [solo, swell.clone(), swell])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circle::COMMA;

    fn notes(chip: &[Line], voice: usize) -> Vec<Note> {
        let mut all: Vec<Note> = chip.iter().filter(|l| l.voice == voice).flat_map(|l| l.notes.clone()).collect();
        all.sort_by_key(|n| n.start);
        all
    }

    /// Pitch of a voice at a frame.
    fn at(chip: &[Line], voice: usize, frame: u32) -> Option<f64> {
        notes(chip, voice).iter().find(|n| (n.start..n.start + n.len).contains(&frame)).map(|n| n.hz)
    }

    #[test]
    fn home_moves_once_more_and_every_chord_is_pure() {
        let a = 440.0 * COMMA;
        let root = roots(a, Fifths::Pure);
        assert!((root[LAST] / a - 81.0 / 80.0).abs() < 1e-12);
        assert_eq!(roots(a, Fifths::Tempered)[LAST], a);
        for w in root[CIRCLE].windows(2) {
            assert!([1.5, 0.75].iter().any(|f| (w[1] / w[0] / f - 1.0).abs() < 1e-12), "{w:?}");
        }
        let ([solo, deep, high], _) = finale(0, a, Fifths::Pure);
        // on every strong beat whoever sounds stands above the root in a pure ratio
        for beat in 0..60 {
            let (i, t) = (beat / 2, beat as u32 * 4 * HALF);
            for (chip, voice) in [(&solo, 0), (&solo, 2), (&deep, 0), (&deep, 1), (&high, 0), (&high, 1), (&high, 2)] {
                let Some(hz) = at(chip, voice, t) else { continue };
                let over = from(1.0, hz / root[i]);
                assert!(
                    PURE.iter().any(|p| (over / p - 1.0).abs() < 1e-9 || (over / p - 2.0).abs() < 1e-9),
                    "bar {i}: {over}"
                );
            }
        }
    }

    #[test]
    fn the_strings_answer_tone_for_tone() {
        let ([solo, _, high], _) = finale(0, 440.0, Fifths::Pure);
        let bars = |chip: &[Line], from: u32, n: u32| -> Vec<(u32, u32, f64)> {
            let (a, b) = (from * BAR, (from + n) * BAR);
            notes(chip, 0).iter().filter(|n| (a..b).contains(&n.start)).map(|n| (n.start - a, n.len, n.hz)).collect()
        };
        assert_eq!(bars(&solo, 0, 2), bars(&high, 2, 2));
        // the second answer turns away in its last bar, to lead on
        assert_eq!(bars(&solo, 4, 1), bars(&high, 6, 1));
        assert_ne!(bars(&solo, 5, 1), bars(&high, 7, 1));
        // and nobody talks over the other
        assert!(bars(&high, 0, 2).is_empty() && bars(&solo, 2, 2).is_empty() && bars(&high, 4, 2).is_empty());
    }

    #[test]
    fn the_chip_follows_the_violins_and_in_the_end_all_three_phrases_sound() {
        let ([solo, _, high], _) = finale(0, 440.0, Fifths::Pure);
        let bar = |chip: &[Line], voice, from: usize| -> Vec<(u32, f64)> {
            let (a, b) = (from as u32 * BAR, (from as u32 + 4) * BAR);
            notes(chip, voice).iter().filter(|n| (a..b).contains(&n.start)).map(|n| (n.start - a, n.hz)).collect()
        };
        // four bars later the chip has to a tone what the violins had
        assert_eq!(bar(&solo, 0, 12), bar(&high, 0, 8));
        assert_eq!(bar(&solo, 0, 16), bar(&high, 0, 12));
        assert_eq!(bar(&high, 1, 16), bar(&high, 0, 8));
        // and on strong beats the three are never one tone, and never rub
        for beat in 32..40u32 {
            let t = beat * 4 * HALF;
            let three = [at(&solo, 0, t), at(&high, 0, t), at(&high, 1, t)].map(|x| from(1.0, x.unwrap() / 440.0));
            let steps = three.map(|x| (12.0 * x.log2()).round() as i32 % 12);
            assert!(steps.iter().any(|s| *s != steps[0]), "{beat}: {steps:?}");
            for (x, y) in [(0, 1), (0, 2), (1, 2)] {
                assert!(![1, 2, 6, 10, 11].contains(&(steps[x] - steps[y]).rem_euclid(12)), "{beat}: {steps:?}");
            }
        }
    }

    #[test]
    fn everybody_stays_on_the_instrument_and_ends_together() {
        let ([solo, deep, high], _) = finale(0, 446.0, Fifths::Pure);
        for (chip, range) in [(&solo, [60.0, 2000.0]), (&deep, [63.5, 500.0]), (&high, [190.0, 1800.0])] {
            for voice in 0..3 {
                let all = notes(chip, voice);
                assert!(all.iter().all(|n| (range[0]..range[1]).contains(&n.hz)));
                assert!(all.windows(2).all(|w| w[0].start + w[0].len <= w[1].start), "one tone at a time");
                assert_eq!(all.last().unwrap().start, LAST as u32 * BAR + 20 * HALF);
            }
        }
    }
}
