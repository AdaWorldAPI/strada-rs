//! Music as register writes.
//!
//! A [`Line`] is played by a small routine once per video frame, the way a tune on
//! the real machine is. What comes out is a list of [`Write`]s, and only that list
//! goes to the performers.

use crate::circle::Fifths;
use crate::compose::PURE;
use crate::finale::{self, finale};
use crate::sid::{Clock, Registers, Write};

/// One note on the frame grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// First frame.
    pub start: u32,
    /// Frames until the next note may begin.
    pub len: u32,
    /// Pitch in Hz.
    pub hz: f64,
    /// Sustain level, 0..=15.
    pub level: u8,
    /// Keep the gate open from the note before.
    pub slur: bool,
}

/// How a voice sounds on the chip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instrument {
    /// Waveform bits of the control register (0x10 triangle to 0x80 noise).
    pub wave: u8,
    /// Attack and decay nibbles.
    pub ad: u8,
    /// Release nibble.
    pub release: u8,
    /// Pulse width 0..1, how far it sways, and sways per second.
    pub width: [f64; 3],
    /// Vibrato depth in cents, rate in Hz, and delay in seconds.
    pub vibrato: [f64; 3],
    /// Pitch ratios stepped through, two frames each. Empty for a plain note.
    pub chord: &'static [f64],
    /// Frames a slurred note takes to slide from the one before.
    pub slide: u32,
}

/// A hollow pulse whose width sways slowly.
pub const PULSE: Instrument = Instrument {
    wave: 0x40,
    ad: 0x2A,
    release: 9,
    width: [0.36, 0.14, 0.31],
    vibrato: [14.0, 5.2, 0.5],
    chord: &[],
    slide: 0,
};
/// The sawtooth, the waveform that is closest to a bowed string.
pub const SAW: Instrument = Instrument { wave: 0x20, ad: 0x3A, release: 8, vibrato: [13.0, 5.5, 0.35], ..PULSE };
/// A soft triangle.
pub const TRIANGLE: Instrument = Instrument { wave: 0x10, ad: 0x4A, vibrato: [0.0; 3], ..PULSE };

/// One voice's part.
#[derive(Clone, Debug)]
pub struct Line {
    /// Chip voice, 0..3.
    pub voice: usize,
    /// Its sound.
    pub sound: Instrument,
    /// The notes in order.
    pub notes: Vec<Note>,
}

impl Line {
    /// Notes one after another from `start`: `(Hz, frames, level)`. 0 Hz is a rest.
    /// A negative length slurs the note to the one before.
    pub fn new(voice: usize, sound: Instrument, start: u32, notes: &[(f64, i32, u8)]) -> Self {
        let mut at = start;
        let mut out = Vec::new();
        for &(hz, len, level) in notes {
            let frames = len.unsigned_abs();
            if hz > 0.0 {
                out.push(Note { start: at, len: frames, hz, level, slur: len < 0 });
            }
            at += frames;
        }
        Line { voice, sound, notes: out }
    }
}

/// A tune: every byte the chip is told, and when.
#[derive(Clone, Debug)]
pub struct Tune {
    /// Chip the words were calculated for.
    pub clock: Clock,
    /// Writes in order of time.
    pub writes: Vec<Write>,
    /// The same for two more chips, where a piece has them: what the low strings and the
    /// drum read, and what the violins read once the first chip plays for itself.
    pub more: [Vec<Write>; 2],
    /// Length in frames.
    pub frames: u32,
}

impl Tune {
    /// Run the playing routine. `volume` holds `(frame, value)` steps of $D418.
    pub fn compile(clock: Clock, lines: &[Line], volume: &[(u32, u8)], frames: u32) -> Self {
        let mut regs = Registers([0xFF; 25]);
        let mut writes = Vec::new();
        let rate = clock.hz() / clock.frame() as f64;
        for frame in 0..frames {
            let mut next = regs;
            if frame == 0 {
                next = Registers::default();
            }
            if let Some(v) = volume.iter().rev().find(|v| v.0 <= frame) {
                next.0[24] = v.1 & 15;
            }
            for line in lines {
                let v = 7 * line.voice;
                let s = &line.sound;
                let Some(i) = line.notes.iter().position(|n| (n.start..n.start + n.len).contains(&frame)) else {
                    // another line may be speaking on this voice
                    if line.notes.last().is_some_and(|n| n.start + n.len == frame) {
                        next.0[v + 4] &= 0xFE;
                    }
                    continue;
                };
                let n = &line.notes[i];
                let t = f64::from(frame - n.start) / rate;
                let mut hz = n.hz;
                if let Some(from) = i.checked_sub(1).map(|i| &line.notes[i]).filter(|_| n.slur && s.slide > 0) {
                    let way = (f64::from(frame - n.start + 1) / f64::from(s.slide)).min(1.0);
                    hz = from.hz * (n.hz / from.hz).powf(way);
                }
                if !s.chord.is_empty() {
                    hz *= s.chord[(frame - n.start) as usize / 2 % s.chord.len()];
                }
                let [depth, speed, delay] = s.vibrato;
                let swell = ((t - delay) / 0.3).clamp(0.0, 1.0);
                let sway = (core::f64::consts::TAU * speed * (t - delay)).sin();
                hz *= 2f64.powf(depth * swell * sway / 1200.0);
                [next.0[v], next.0[v + 1]] = clock.word(hz).to_le_bytes();
                let [w, by, rate_hz] = s.width;
                let w = w + by * (core::f64::consts::TAU * rate_hz * f64::from(frame) / rate).sin();
                [next.0[v + 2], next.0[v + 3]] = ((w * 4096.0) as u16).min(4095).to_le_bytes();
                next.0[v + 5] = s.ad;
                next.0[v + 6] = (n.level << 4) | s.release;
                // two frames of closed gate in front of every new stroke
                let held = line.notes.get(i + 1).is_some_and(|m| m.slur && m.start == n.start + n.len);
                let open = held || frame + 2 < n.start + n.len;
                next.0[v + 4] = s.wave | u8::from(open);
            }
            // the routine writes what changed, the gate last, a dozen cycles each
            let mut cycle = u64::from(frame) * clock.frame();
            let order = (0..25u8).filter(|r| r % 7 != 4).chain([4, 11, 18]);
            for reg in order {
                let value = next.0[usize::from(reg)];
                if regs.0[usize::from(reg)] != value {
                    writes.push(Write { cycle, reg, value });
                    cycle += 12;
                }
            }
            regs = next;
        }
        Tune { clock, writes, more: Default::default(), frames }
    }

    /// Seconds of music.
    pub fn seconds(&self) -> f64 {
        self.frames as f64 * self.clock.frame() as f64 / self.clock.hz()
    }
}

/// Frames where the acts of [`unclosed_circle`] begin, and where it ends.
pub const ACTS: [u32; 9] = [0, 1100, 2200, 3200, 4550, 5500, 6100, 7300, 7300 + finale::FRAMES];
/// Names of the acts.
pub const ACT_NAMES: [&str; 8] =
    ["Remanence", "Contact", "Doppelspalt", "Ascent", "The Unclosed Circle", "Release", "Lark", "Concerto"];
/// Frame on which each of the twelve fifths is reached; index 0 is the start.
pub const STEPS: [u32; 13] = [3200, 3310, 3460, 3600, 3730, 3855, 3970, 4080, 4185, 4285, 4380, 4470, 4550];

/// STRADA I. Two minutes for three voices, a solo, and a minute for an orchestra.
///
/// The tune is in a Dorian mode on A, with the natural sixth, and its phrases stop
/// on the fourth, which wants to fall to the third and is not allowed to. Twelve
/// fifths then climb away from A and come back to it: with [`Fifths::Pure`] a comma
/// too high, with [`Fifths::Tempered`] exactly.
pub fn unclosed_circle(fifths: Fifths) -> Tune {
    const A3: f64 = 220.0;
    const B3: f64 = A3 * 9.0 / 8.0;
    const C4: f64 = A3 * 6.0 / 5.0;
    const D4: f64 = A3 * 4.0 / 3.0;
    const E4: f64 = A3 * 3.0 / 2.0;
    const FS4: f64 = A3 * 5.0 / 3.0;
    const G4: f64 = A3 * 9.0 / 5.0;
    const A4: f64 = 2.0 * A3;
    const B4: f64 = 2.0 * B3;
    const C5: f64 = 2.0 * C4;
    const D5: f64 = 2.0 * D4;
    const E5: f64 = 2.0 * E4;
    const G3: f64 = G4 / 2.0;
    const MINOR: &[f64] = &[1.0, 1.2, 1.5, 2.0];
    const MAJOR: &[f64] = &[1.0, 1.25, 1.5, 2.0];
    let harp = |chord| Instrument { ad: 0x4B, width: [0.5, 0.0, 0.0], chord, ..TRIANGLE };
    let bass = Instrument { ad: 0x3B, ..TRIANGLE };
    let drone = Instrument { ad: 0x8A, release: 10, vibrato: [0.0; 3], ..SAW };
    let pure_tri = Instrument { ad: 0x9A, release: 10, ..TRIANGLE };

    let mut lines = vec![
        // I. Remanence
        Line::new(
            0,
            PULSE,
            100,
            &[
                (E4, 100, 9),
                (G4, 50, 9),
                (A4, 50, 10),
                (B4, 75, 10),
                (C5, -25, 10),
                (B4, 50, 9),
                (G4, 50, 8),
                (A4, 150, 9),
                (0.0, 50, 0),
                (FS4, 50, 8),
                (G4, -50, 9),
                (E4, 100, 8),
                (D4, 200, 8),
            ],
        ),
        Line::new(1, harp(MINOR), 50, &[(A3, 50, 3), (A3, 200, 4), (E4 / 2.0, 200, 4), (A3, 200, 4)]),
        Line::new(1, harp(MAJOR), 700, &[(D4 / 2.0, 200, 4), (D4 / 2.0, 200, 3)]),
        Line::new(2, bass, 100, &[(A3 / 2.0, 200, 8), (E4 / 4.0, 200, 8), (A3 / 2.0, 200, 8), (D4 / 2.0, 400, 7)]),
        // II. Contact
        Line::new(
            0,
            SAW,
            1100,
            &[
                (A4, 75, 9),
                (B4, -25, 9),
                (C5, 50, 10),
                (E5, -50, 11),
                (D5, 75, 11),
                (C5, -25, 10),
                (B4, 50, 10),
                (A4, -50, 9),
                (G4, 50, 9),
                (B4, 50, 10),
                (D5, 100, 11),
                (C5, 75, 11),
                (B4, -25, 10),
                (A4, 50, 10),
                (E4, -50, 9),
                (FS4, 75, 9),
                (G4, -25, 9),
                (A4, 50, 10),
                (D5, 150, 10),
            ],
        ),
        Line::new(1, harp(MINOR), 1100, &[(A3, 200, 4)]),
        Line::new(1, harp(MAJOR), 1300, &[(G3, 200, 4)]),
        Line::new(1, harp(MINOR), 1500, &[(E4 / 2.0, 200, 4), (A3, 200, 4)]),
        Line::new(1, harp(MAJOR), 1900, &[(D4 / 2.0, 300, 4)]),
        Line::new(
            2,
            bass,
            1100,
            &[(A3 / 2.0, 200, 8), (G3 / 2.0, 200, 8), (E4 / 4.0, 200, 8), (A3 / 2.0, 200, 8), (D4 / 2.0, 300, 7)],
        ),
        // III. Doppelspalt
        Line::new(0, SAW, 2200, &[(A4, 300, 9), (E4, 150, 8), (G4, -50, 8), (C5, 200, 10), (B4, 100, 9), (D4, 200, 7)]),
        Line::new(1, SAW, 2300, &[(A3, 200, 6), (C4, 200, 6), (E4, 150, 7), (G3, 150, 6), (A3, 200, 6)]),
    ];

    // IV. Ascent: one player has the even fifths, the other the odd ones, and each
    // holds its note until it has to move. So every pair is a pure fifth or fourth.
    let r = fifths.ratio();
    let step = |n: usize| {
        let (m, k) = (n as i32, n as f64);
        A3 * r.powi(m) / 2f64.powf((k / 2.0).floor())
    };
    let end = |n: usize| if n + 2 <= 12 { STEPS[n + 2] } else { STEPS[12] };
    let climb = |from: usize| -> Vec<Note> {
        (from..12)
            .step_by(2)
            .map(|n| Note { start: STEPS[n], len: end(n) - STEPS[n], hz: step(n), level: 7 + n as u8 / 2, slur: false })
            .collect()
    };
    lines.push(Line { voice: 1, sound: SAW, notes: climb(0) });
    lines.push(Line { voice: 0, sound: SAW, notes: climb(1) });
    lines.push(Line::new(2, drone, STEPS[0], &[(A3, (STEPS[5] - STEPS[0]) as i32, 6)]));
    lines.push(Line {
        voice: 2,
        sound: SAW,
        notes: [7, 9, 11]
            .map(|n| Note { start: STEPS[n], len: end(n) - STEPS[n], hz: step(n) / 2.0, level: 9, slur: false })
            .to_vec(),
    });
    // V. The circle returns to where it began, and A is already there.
    let back = step(12);
    lines.push(Line::new(1, SAW, STEPS[12], &[(back, 150, 9)]));
    lines.push(Line::new(1, pure_tri, STEPS[12] + 150, &[(back / 2.0, 800, 9)]));
    lines.push(Line::new(2, pure_tri, STEPS[12], &[(A3, 1250, 9)]));
    lines.push(Line::new(
        0,
        SAW,
        5000,
        &[
            (A4, 100, 7),
            (C5, 50, 7),
            (B4, -50, 7),
            (E5, 100, 8),
            (D5, 200, 8),
            // VI. and only now may the fourth fall
            (C5, -100, 7),
            (B4, -50, 6),
            (A4, 250, 6),
        ],
    ));
    // VII. Alone again, high up, written as one wrote for the chip: arpeggios of two
    // frames a tone, slides, a vibrato that is there at once. The bow makes of it what it
    // means, see `crate::gesture`.
    let up = |n: i32| back * 2f64.powi(n.div_euclid(12)) * PURE[n.rem_euclid(12) as usize];
    let sing = Instrument { ad: 0x5A, release: 9, vibrato: [16.0, 6.5, 0.0], slide: 14, ..SAW };
    let run = |chord| Instrument { chord, ..sing };
    const RISE: &[f64] = &[1.0, 6.0 / 5.0, 4.0 / 3.0, 3.0 / 2.0, 9.0 / 5.0, 2.0];
    const WIDE: &[f64] = &[1.0, 6.0 / 5.0, 4.0 / 3.0, 3.0 / 2.0, 9.0 / 5.0, 2.0, 12.0 / 5.0, 8.0 / 3.0];
    const TURN: &[f64] = &[1.0, 9.0 / 8.0];
    let t = ACTS[6];
    lines.push(Line::new(0, sing, t + 40, &[(up(7), 90, 12), (up(3), 45, 11), (up(2), -35, 11), (up(0), -60, 12)]));
    lines.push(Line::new(0, run(RISE), t + 280, &[(up(0), 110, 12)]));
    lines.push(Line::new(
        0,
        sing,
        t + 395,
        &[(up(14), 30, 12), (up(15), -25, 12), (up(12), -60, 12), (up(10), -45, 11)],
    ));
    lines.push(Line::new(0, run(RISE), t + 565, &[(up(7), 125, 13)]));
    lines.push(Line::new(0, sing, t + 695, &[(up(17), 40, 13), (up(15), -30, 12), (up(14), -25, 12)]));
    lines.push(Line::new(0, run(TURN), t + 795, &[(up(12), 75, 12)]));
    lines.push(Line::new(0, run(WIDE), t + 880, &[(up(7), 110, 12)]));
    lines.push(Line::new(0, sing, t + 1000, &[(up(24), 150, 11)]));
    // two who hold their breath below
    let breath = Instrument { ad: 0x9A, release: 11, vibrato: [0.0; 3], ..SAW };
    lines.push(Line::new(1, breath, t + 20, &[(up(-5), 330, 6), (up(-2), 220, 6), (up(-5), 560, 6)]));
    lines.push(Line::new(2, breath, t + 20, &[(up(-12), 550, 6), (up(-7), 200, 6), (up(-12), 360, 6)]));
    // VIII. The chip and an orchestra make their home where the circle has arrived.
    let ([solo, deep, high], [own, low, top]) = finale(ACTS[7], back, fifths);
    lines.extend(solo);
    let mut volume = vec![
        (0, 11),
        (1100, 12),
        (1700, 13),
        (2200, 12),
        (2900, 11),
        (3200, 10),
        (3460, 11),
        (3730, 12),
        (3970, 13),
        (4185, 14),
        (4380, 15),
        (4550, 13),
        (4650, 11),
        (4700, 10),
        (5300, 9),
        (5500, 8),
        (5650, 7),
        (5750, 6),
        (6100, 13),
        (6660, 14),
        (7150, 12),
    ];
    volume.extend(&own);
    let more = [(deep, low), (high, top)].map(|(l, v)| Tune::compile(Clock::Pal, &l, &v, ACTS[8]).writes);
    Tune { more, ..Tune::compile(Clock::Pal, &lines, &volume, ACTS[8]) }
}

/// Long notes for the laboratory, six minutes of them: room to hear one cause at a
/// time. The second voice holds A, a fifth or a fourth below.
pub fn long_notes() -> Tune {
    const LINE: [(f64, i32, u8); 8] = [
        (440.0, 200, 9),
        (330.0, 150, 9),
        (396.0, 50, 9),
        (528.0, 150, 10),
        (495.0, 50, 9),
        (440.0, 100, 9),
        (586.67, 200, 10),
        (440.0, 200, 8),
    ];
    let loops = 16;
    let all: Vec<_> = (0..loops).flat_map(|_| LINE).collect();
    let low: Vec<_> = (0..loops).flat_map(|_| [(220.0, 550, 6), (220.0, 550, 6)]).collect();
    let lines = [Line::new(0, SAW, 10, &all), Line::new(1, TRIANGLE, 10, &low)];
    Tune::compile(Clock::Pal, &lines, &[(0, 14)], 1100 * loops)
}

/// Two long tones a comma apart, or exactly together. The second voice has the lower
/// one, `base`.
pub fn two_tones(fifths: Fifths, base: f64, volume: u8) -> Tune {
    let sound = Instrument { ad: 0x8A, vibrato: [0.0; 3], ..SAW };
    let back = base * fifths.ratio().powi(12) / 128.0;
    let lines = [Line::new(1, sound, 10, &[(back, 1000, 9); 18]), Line::new(2, sound, 10, &[(base, 1000, 9); 18])];
    Tune::compile(Clock::Pal, &lines, &[(0, volume)], 18_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_are_in_order_and_change_something() {
        let t = unclosed_circle(Fifths::Pure);
        assert!(t.writes.is_sorted_by_key(|w| w.cycle));
        let mut regs = Registers([0xFF; 25]);
        for w in &t.writes {
            assert_ne!(regs.0[usize::from(w.reg)], w.value, "{w:?}");
            regs.store(w.reg, w.value);
        }
        assert!((213.0..222.0).contains(&t.seconds()));
    }

    /// Frequency word of a voice in the middle of act V.
    fn words(f: Fifths) -> [u16; 2] {
        let t = unclosed_circle(f);
        let mut regs = Registers::default();
        for w in t.writes.iter().take_while(|w| w.cycle < 4900 * t.clock.frame()) {
            regs.store(w.reg, w.value);
        }
        [regs.word(1), regs.word(2)]
    }

    #[test]
    fn the_registers_hold_the_comma_and_the_control_does_not() {
        let [back, start] = words(Fifths::Pure);
        let beat = Clock::Pal.pitch(back) - Clock::Pal.pitch(start);
        // one register step is 0.059 Hz, so 3.0015 becomes 2.995
        assert!((beat - 3.0015).abs() < 0.059, "{beat}");
        let [back, start] = words(Fifths::Tempered);
        assert_eq!(back, start);
    }

    #[test]
    fn every_gate_closes_long_enough_to_open_again() {
        let t = unclosed_circle(Fifths::Pure);
        for v in 0..3u8 {
            let gates: Vec<_> = t.writes.iter().filter(|w| w.reg == 7 * v + 4).collect();
            for g in gates.windows(2).filter(|g| g[0].value & 1 == 0 && g[1].value & 1 == 1) {
                assert!(g[1].cycle - g[0].cycle >= 30_000, "voice {v}: {g:?}");
            }
        }
    }
}
