//! Reading the chip's curves as gestures.
//!
//! With three voices and a 50 Hz routine, a composer for the chip wrote what the chip
//! could do: a chord as an arpeggio of two frames a tone, a glide as small steps, a
//! vibrato as a wave that starts on time. A bow that copies this to the letter sounds
//! like a machine. Here it is taken for what it means:
//!
//! - an arpeggio is a run: every new tone once, slurred, slow at first and then faster,
//!   and the last one stays;
//! - two tones in turn are a trill;
//! - steps that lead somewhere are one glide of the finger;
//! - a wave around a tone is the wish for a vibrato. It comes late, grows, and quickens;
//! - a held tone swells and lets go again, high ones are lighter.
//!
//! The registers stay as they are. What the hand reads instead is made here, for one
//! voice, and only from what has been so far.

use crate::motion::Limb;
use crate::sid::{Clock, Registers};
use core::f64::consts::TAU;

/// Steps that follow each other faster than this belong to one figure, in ms.
const QUICK: u32 = 70;
/// From here on a step is another tone and not part of a curve, in octaves.
const TONE: f64 = 0.8 / 12.0;
/// What the first tone of a run lasts, in ms.
const PACE: u32 = 135;
/// How far back a curve is looked at, in ms.
const LOOK: usize = 240;

/// A player's reading of one voice.
#[derive(Clone, Debug)]
pub struct Gesture {
    clock: Clock,
    voice: usize,
    gate: bool,
    /// Pitch in octaves: what the register said last, and for how long it has stood.
    word: u16,
    said: f64,
    stood: u32,
    /// Tones of the figure so far, and those still to come.
    figure: Vec<f64>,
    plan: Vec<f64>,
    /// Tones of the run that were played, and ms until the next.
    done: u32,
    wait: u32,
    /// The tone the hand is on, its finger, and for how long.
    tone: f64,
    finger: Limb,
    held: u32,
    past: [f64; LOOK],
    at: usize,
    turn: f64,
}

impl Gesture {
    /// A reader of this voice.
    pub fn new(clock: Clock, voice: usize) -> Self {
        Gesture {
            clock,
            voice,
            gate: false,
            word: 0,
            said: 0.0,
            stood: 1000,
            figure: Vec::new(),
            plan: Vec::new(),
            done: 0,
            wait: 0,
            tone: 0.0,
            finger: Limb::new(0.0),
            held: 0,
            past: [0.0; LOOK],
            at: 0,
            turn: 0.0,
        }
    }

    /// Go to another tone.
    fn go(&mut self, tone: f64) {
        self.tone = tone;
        self.held = 0;
        self.turn = 0.0;
        // a wide step at leisure is heard as one, in a run there is no time for that
        let rise = if self.plan.is_empty() && self.done == 0 { 0.030 } else { 0.012 };
        self.finger.go(tone, rise);
    }

    /// Hear one more millisecond and say what the hand shall read.
    pub fn read(&mut self, regs: &Registers) -> Registers {
        let v = self.voice;
        let (gate, word) = (regs.gate(v), regs.word(v));
        let now = self.clock.pitch(word.max(1)).log2();
        let begins = gate && !self.gate;
        self.gate = gate;
        if begins {
            self.figure.clear();
            self.plan.clear();
            (self.done, self.stood, self.said) = (0, 0, now);
            self.past = [now; LOOK];
            self.figure.push(now);
            self.go(now);
            self.finger = Limb::new(now);
        } else if word != self.word {
            if (now - self.said).abs() > TONE {
                if self.stood >= QUICK {
                    // a tone of its own, after which another figure may begin
                    self.figure.clear();
                    self.figure.push(now);
                    self.plan.insert(0, now);
                    self.wait = if self.plan.len() > 1 { self.wait } else { 0 };
                } else if !self.figure.iter().any(|f| (f - now).abs() < TONE) {
                    if self.figure.len() == 1 && self.plan.is_empty() {
                        // the first tone turns out to have begun a run: it gets its time
                        self.wait = PACE.saturating_sub(self.held);
                        self.done = 1;
                    }
                    self.figure.push(now);
                    self.plan.insert(0, now);
                }
                self.stood = 0;
                self.past = [now; LOOK];
            }
            self.said = now;
        }
        self.word = word;
        self.past[self.at] = now;
        self.at = (self.at + 1) % LOOK;
        self.stood = self.stood.saturating_add(1);
        self.held = self.held.saturating_add(1);
        self.wait = self.wait.saturating_sub(1);

        if self.wait == 0 {
            if let Some(next) = self.plan.pop() {
                self.go(next);
                // the run gathers speed
                let pace = (f64::from(PACE) * 0.86f64.powi(self.done as i32)).max(64.0);
                self.wait = if self.figure.len() > 1 { pace as u32 } else { 0 };
                self.done = if self.figure.len() > 1 { self.done + 1 } else { 0 };
            } else if self.stood < QUICK && self.figure.len() == 2 {
                let other = self.figure[usize::from((self.tone - self.figure[0]).abs() < TONE)];
                self.go(other);
                self.wait = 78;
                self.done = 1;
            } else if self.stood >= QUICK {
                self.done = 0;
                self.follow(now);
            }
        }

        let t = f64::from(self.held) / 1000.0;
        let bloom = if self.figure.len() == 2 && self.stood < QUICK { 0.0 } else { ((t - 0.40) / 1.3).clamp(0.0, 1.0) };
        self.turn += (4.9 + 0.9 * bloom) / 1000.0;
        let sway = 21.0 / 1200.0 * bloom * bloom * (3.0 - 2.0 * bloom) * (TAU * self.turn).sin();
        let hz = 2f64.powf(self.finger.step() + sway);

        // breath: a run is light, a held tone grows for a second and then lets go
        let breath = if self.done > 1 {
            0.62
        } else {
            0.62 + 0.38 * (t / 0.9).min(1.0) - 0.22 * ((t - 1.2) / 1.5).clamp(0.0, 1.0)
        };
        let height = 1.0 - 0.12 * (hz / 880.0).log2().clamp(0.0, 1.5);
        let mut r = *regs;
        [r.0[7 * v], r.0[7 * v + 1]] = self.clock.word(hz).to_le_bytes();
        r.0[24] = regs.0[24] & 0xF0 | (15.0 * regs.volume() * breath * height).round().clamp(0.0, 15.0) as u8;
        r
    }

    /// A curve that leads somewhere is followed, a wave stays where its middle is.
    fn follow(&mut self, now: f64) {
        let [low, high] = [f64::min, f64::max].map(|f| self.past.iter().copied().reduce(f).unwrap_or(now));
        let was = self.past[self.at];
        let wave = (now - was).abs() < 0.6 * (high - low).max(1e-4) || high - low < 0.02;
        let to = if wave && high - low < TONE { 0.5 * (low + high) } else { now };
        if (to - self.finger.goal()).abs() > 1e-5 {
            if (to - self.tone).abs() > TONE {
                self.held = 0;
                self.tone = to;
            }
            self.finger.go(to, if wave { 0.20 } else { 0.07 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tune::{Instrument, Line, SAW, Tune};

    /// What the hand reads in Hz, and the volume, every millisecond.
    fn play(sound: Instrument, notes: &[(f64, i32, u8)], ms: u32) -> Vec<(f64, u8)> {
        let t = Tune::compile(Clock::Pal, &[Line::new(0, sound, 0, notes)], &[(0, 12)], 400);
        let (mut g, mut regs) = (Gesture::new(Clock::Pal, 0), Registers::default());
        let mut next = t.writes.iter().peekable();
        (0..ms)
            .map(|ms| {
                while let Some(w) = next.next_if(|w| w.cycle < u64::from(ms + 1) * 985) {
                    regs.store(w.reg, w.value);
                }
                let r = g.read(&regs);
                (Clock::Pal.pitch(r.word(0)), r.0[24] & 15)
            })
            .collect()
    }

    fn cents(a: f64, b: f64) -> f64 {
        1200.0 * (a / b).log2()
    }

    #[test]
    fn an_arpeggio_is_a_run_that_gathers_speed_and_stays_on_top() {
        const CHORD: &[f64] = &[1.0, 1.2, 1.5, 1.8, 2.0];
        let sound = Instrument { chord: CHORD, vibrato: [0.0; 3], ..SAW };
        let x = play(sound, &[(440.0, 150, 10)], 2500);
        // the time at which each tone is reached: once, in order
        let when: Vec<usize> =
            CHORD.iter().map(|c| x.iter().position(|p| cents(p.0, 440.0 * c).abs() < 25.0).unwrap()).collect();
        let steps: Vec<usize> = when.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(steps.windows(2).all(|w| w[1] <= w[0]) && steps[3] < steps[0] && steps[3] >= 60, "{steps:?}");
        assert!(x[when[4] + 100..].iter().all(|p| cents(p.0, 880.0).abs() < 40.0), "it stays");
    }

    #[test]
    fn a_vibrato_comes_late_and_grows() {
        // on the chip it is there at once
        let sound = Instrument { vibrato: [30.0, 7.0, 0.0], ..SAW };
        let x = play(sound, &[(440.0, 200, 10)], 3500);
        let swing = |from: usize| {
            let y: Vec<f64> = x[from..from + 250].iter().map(|p| cents(p.0, 440.0)).collect();
            y.iter().copied().fold(f64::MIN, f64::max) - y.iter().copied().fold(f64::MAX, f64::min)
        };
        let [early, middle, late] = [200, 1000, 2400].map(swing);
        assert!(early < 15.0 && middle > early && late > 30.0 && late < 60.0, "{early} {middle} {late}");
        // and the tone swells
        assert!(x[1100].1 > x[60].1 + 2 && x[1100].1 > x[3200].1);
    }

    #[test]
    fn a_slide_arrives_and_plain_notes_are_left_alone() {
        let sound = Instrument { slide: 20, vibrato: [0.0; 3], ..SAW };
        let x = play(sound, &[(440.0, 60, 10), (660.0, -60, 10)], 2300);
        assert!(cents(x[1100].0, 440.0).abs() < 10.0 && cents(x[1900].0, 660.0).abs() < 25.0);
        // on its way through everything between, without a jump
        assert!(x[1150..1900].windows(2).all(|w| cents(w[1].0, w[0].0).abs() < 25.0));
        let plain =
            play(Instrument { vibrato: [0.0; 3], ..SAW }, &[(440.0, 30, 10), (495.0, 30, 10), (528.0, 30, 10)], 1700);
        for (ms, hz) in [(400, 440.0), (1000, 495.0), (1600, 528.0)] {
            assert!(cents(plain[ms].0, hz).abs() < 15.0, "{ms}: {}", plain[ms].0);
        }
    }
}
