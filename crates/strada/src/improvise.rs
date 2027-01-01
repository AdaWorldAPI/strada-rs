//! Playing along with a machine that nobody can rehearse with.
//!
//! A game decides every note while it is played, so nothing can be learned before. Its
//! notes are all as long and as loud as each other, and a bow has hardly begun when
//! they end. Three players answer that, knowing only what has sounded so far and the 30
//! ms that every hand reads ahead:
//!
//! - the first plays the game's own notes, but binds them in groups of changing size
//!   and lets their loudness follow the line;
//! - the second plays what is not there: long tones, swelling, with a vibrato that
//!   comes late, joined by quick runs. It takes its tones from what the game has played
//!   lately and avoids what would clash with the bass or the melody;
//! - the third plays the game's bass, two notes to a bow and without the chip's short
//!   envelope.
//!
//! It can do so in one of the musical states of [`crate::qualia`]: then it knows the
//! state's mode, moves as the state moves, holds what it holds, and closes only if it
//! may. Arousal makes it denser and louder, tension bears more friction, brightness and
//! warmth choose the height, desire deepens the vibrato.
//!
//! The registers of the chip are not touched. Same writes, same seed, same invention.

use crate::motion::Rng;
use crate::qualia::{Axis, State};
use crate::sid::{Clock, Registers};
use core::f64::consts::TAU;

/// The gap between two notes of the game that a bound bow carries over, in ms.
const BIND: u32 = 60;
/// Notes of the game until an old tone counts half.
const FORGET: f64 = 24.0;
/// Range of the second player as MIDI numbers, A3 to C6.
const LOW: i32 = 57;
const HIGH: i32 = 84;

/// Three players who phrase and invent.
#[derive(Clone, Debug)]
pub struct Improviser {
    clock: Clock,
    rng: Rng,
    ms: u64,
    open: bool,
    closed: u32,
    word: u16,
    group: u32,
    mean: f64,
    level: f64,
    onset: u64,
    beat: f64,
    /// How much each tone of the octave has sounded lately.
    heard: [f64; 12],
    /// The same over a longer time, which tells the tonic.
    ground: [f64; 12],
    state: Option<&'static State>,
    /// The second line: tones still to come with their lengths in ms.
    plan: Vec<(i32, u32)>,
    tone: i32,
    since: u32,
    length: u32,
    silent: u32,
    stroke: bool,
    /// The bass: its word, whether it was open, ms since it closed, notes on this bow.
    under: (u16, bool, u32, u32),
}

fn midi(hz: f64) -> f64 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

/// How badly two tones clash, 0 not at all.
fn clash(a: i32, b: i32) -> f64 {
    [0.2, 3.0, 2.0, 0.0, 0.0, 0.5, 2.2, 0.0, 0.0, 0.0, 1.0, 2.6][(a - b).rem_euclid(12) as usize]
}

impl Improviser {
    /// Three players with a character.
    pub fn new(clock: Clock, seed: u64) -> Self {
        Improviser {
            clock,
            rng: Rng::new(seed ^ 0x1AB0),
            ms: 0,
            open: false,
            closed: 0,
            word: 0,
            group: 1,
            mean: 74.0,
            level: 0.5,
            onset: 0,
            beat: 240.0,
            heard: [0.0; 12],
            ground: [0.0; 12],
            state: None,
            plan: Vec::new(),
            tone: 69,
            since: 0,
            length: 0,
            silent: 1000,
            stroke: false,
            under: (0, false, 0, 0),
        }
    }

    /// Invent in this state from now on.
    pub fn feel(&mut self, state: Option<&'static State>) {
        self.state = state;
    }

    /// How much there is of something in the state, 0 without one.
    fn stands(&self, a: Axis) -> f64 {
        self.state.map_or(0.0, |s| s.stands(a))
    }

    /// Home: the tone whose fifth and third have sounded most along with it, and with
    /// which the bass began.
    fn tonic(&self) -> i32 {
        let g = |i: usize| self.ground[i % 12];
        let home = |t: usize| g(t) + 0.8 * g(t + 7) + 0.5 * (g(t + 3) + g(t + 4)) - 0.5 * (g(t + 1) + g(t + 6));
        (0..12).max_by(|a, b| home(*a).total_cmp(&home(*b))).unwrap_or(0) as i32
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[((self.rng.uniform() * of.len() as f64) as usize).min(of.len() - 1)]
    }

    /// Hear one more millisecond of the game's registers. Returns what the
    /// three players read instead, each in the place of its voice.
    pub fn hear(&mut self, game: &Registers) -> [Registers; 3] {
        self.ms += 1;
        let open = game.gate(0);
        let begins = open && (!self.open || game.word(0) != self.word);
        let bound = begins && self.closed < BIND && self.group > 0 && game.word(0) != self.word;
        let [lead, bass] = [0, 2].map(|v| midi(self.clock.pitch(game.word(v)).max(20.0)));
        if begins {
            self.note(lead, bass, bound);
            self.word = game.word(0);
        }
        self.closed = if open { 0 } else { self.closed.saturating_add(1) };
        self.open = open;

        let mut first = *game;
        // the bow stays on the string through the gap, if this group goes on
        let holds = open || self.closed < BIND && self.group > 1;
        // one closed millisecond makes a new stroke
        let holds = holds && !(begins && !bound);
        first.0[4] = first.0[4] & 0xFE | u8::from(holds);
        first.0[6] = 0xF7;
        self.level += 0.02 * ((0.60 + 0.022 * (lead - self.mean)).clamp(0.38, 0.86) - self.level);
        first.0[24] = game.0[24] & 0xF0 | (15.0 * self.level * game.volume() / (13.0 / 15.0)).round().min(15.0) as u8;
        if game.volume() == 0.0 || !open && self.closed > 400 {
            // the game is silent, so nobody invents
            self.plan.clear();
            self.length = 0;
        }
        [first, self.second(game), self.third(game)]
    }

    /// The bass, bound in pairs.
    fn third(&mut self, game: &Registers) -> Registers {
        let (open, word) = (game.gate(2), game.word(2));
        let (before, was, closed, notes) = self.under;
        let begins = open && (!was || word != before);
        let on = begins && closed < BIND && notes == 1;
        let notes = if !begins { notes } else { u32::from(!on) };
        let closed = if open { 0 } else { closed.saturating_add(1) };
        self.under = (if open { word } else { before }, open, closed, notes);
        let mut r = *game;
        let holds = (open || closed < BIND && notes == 1) && !(begins && !on);
        r.0[18] = 0x20 | u8::from(holds);
        r.0[19] = 0x42;
        r.0[20] = 0xF8;
        r.0[24] = game.0[24] & 0xF0 | (7.0 * game.volume() / (13.0 / 15.0)).round().min(15.0) as u8;
        r
    }

    /// The game begins a note.
    fn note(&mut self, lead: f64, bass: f64, bound: bool) {
        self.group = if bound { self.group - 1 } else { self.pick(&[1, 2, 2, 3, 4, 4, 6]) };
        self.mean += 0.06 * (lead - self.mean);
        let gone = (self.ms - self.onset) as f64;
        if gone < 900.0 {
            self.beat += 0.3 * (gone - self.beat);
        }
        self.onset = self.ms;
        let [lead, bass] = [lead, bass].map(|m| m.round() as i32);
        for h in &mut self.heard {
            *h *= 0.5f64.powf(1.0 / FORGET);
        }
        self.ground.iter_mut().for_each(|g| *g *= 0.99);
        let first = if self.ground.iter().sum::<f64>() == 0.0 { 20.0 } else { 1.0 };
        self.ground[bass.rem_euclid(12) as usize] += first;
        self.ground[lead.rem_euclid(12) as usize] += 1.0;
        for m in [lead, bass] {
            self.heard[m.rem_euclid(12) as usize] += 1.0;
        }
        let runs = !self.plan.is_empty();
        let holding = self.length > 0 && self.since < self.length;
        // a held tone that has begun to clash gives way by a step
        let hurts = holding && !runs && clash(self.tone, bass) + 0.7 * clash(self.tone, lead) > self.bears();
        if runs || holding && !hurts {
            return;
        }
        let ended = !holding;
        if ended && self.silent == 0 && self.rng.uniform() < 0.22 - 0.07 * self.stands(Axis::Arousal) {
            // a breath
            self.length = 0;
            self.silent = 1;
            return;
        }
        if ended && self.silent > 0 && f64::from(self.silent) < 1.5 * self.beat {
            return;
        }
        if !hurts && self.motion(lead, bass) {
            return;
        }
        let to = self.choose(lead, bass, hurts);
        let notes = if hurts { 2 } else { self.long() };
        let hold = (f64::from(notes) * self.beat) as u32;
        // now and then the way there is a run through the scale, three to a note
        if !hurts && (to - self.tone).abs() > 3 && self.rng.uniform() < 0.6 {
            let way = (to - self.tone).signum();
            let quick = (self.beat / 3.0).max(70.0) as u32;
            let steps: Vec<i32> =
                (1..(to - self.tone).abs()).map(|i| self.tone + way * i).filter(|m| self.belongs(*m)).collect();
            let late = steps.len().saturating_sub(6);
            self.plan.extend(steps[late..].iter().map(|m| (*m, quick)));
        }
        self.plan.push((to, hold));
        self.plan.reverse();
        self.stroke = self.silent > 0 || self.rng.uniform() < 0.6;
        self.next();
    }

    fn belongs(&self, m: i32) -> bool {
        let step = (m - self.tonic()).rem_euclid(12);
        self.heard[m.rem_euclid(12) as usize] > 0.25 || self.state.is_some_and(|s| s.mode.contains(&step))
    }

    /// Friction it bears before it gives way.
    fn bears(&self) -> f64 {
        2.5 + 0.5 * self.stands(Axis::Tension)
    }

    /// How many notes of the game a tone lasts.
    fn long(&mut self) -> u32 {
        match self.stands(Axis::Arousal) {
            a if a > 0.8 => self.pick(&[1, 2, 2, 3, 4]),
            a if a < -0.8 => self.pick(&[6, 8, 8, 12]),
            _ => self.pick(&[2, 3, 4, 4, 6, 8]),
        }
    }

    /// Move as the state moves, or hold what it holds. False if it would hurt now.
    fn motion(&mut self, lead: i32, bass: i32) -> bool {
        let Some(s) = self.state else { return false };
        let u = self.rng.uniform();
        let (steps, held): (&[i32], bool) = if u < 0.35 && !s.held.is_empty() {
            let k = self.pick(&[0usize, 1]).min(s.held.len() - 1);
            (&s.held[k..=k], true)
        } else if u < 0.80 && !s.motions.is_empty() {
            (self.pick(s.motions), false)
        } else {
            return false;
        };
        // in the octave that lies nearest to where the hand is
        let tonic = self.tonic();
        let place = |octave: i32| 12 * octave + tonic;
        let Some(ground) = (4..=7)
            .map(place)
            .filter(|g| steps.iter().all(|t| (LOW..=HIGH).contains(&(g + t))))
            .min_by_key(|g| (g + steps[0] - self.tone).abs())
        else {
            return false;
        };
        let last = ground + steps[steps.len() - 1];
        // what a state holds, it holds against the harmony
        let bears = self.bears() + if held { 1.0 } else { 0.0 };
        if clash(last, bass) + 0.7 * clash(last, lead) > bears {
            return false;
        }
        let pace = if self.stands(Axis::Arousal) > 0.8 { 1.0 } else { 2.0 };
        let hold = f64::from(self.long()) * if held { 1.6 } else { 1.0 };
        for (i, t) in steps.iter().enumerate() {
            let notes = if i + 1 == steps.len() { hold } else { pace };
            self.plan.push((ground + t, (notes * self.beat) as u32));
        }
        self.plan.reverse();
        self.stroke = self.silent > 0 || self.rng.uniform() < 0.5;
        self.next();
        true
    }

    /// The tone that fits best among those the game has used.
    fn choose(&mut self, lead: i32, bass: i32, near: bool) -> i32 {
        let mut best = (f64::MAX, self.tone);
        for m in LOW..=HIGH {
            if !self.belongs(m) || m == self.tone {
                continue;
            }
            let way = f64::from((m - self.tone).abs());
            let far = if near { 1.2 * way } else { 0.16 * (way - 5.0).abs() };
            let crowd = if (m - lead).abs() < 3 { 1.6 } else { 0.0 };
            // leans towards the middle, and away from the melody's side
            let middle = 69.0 + 2.5 * self.stands(Axis::Brightness) - 1.5 * self.stands(Axis::Warmth);
            let place = 0.05 * (f64::from(m) - middle).abs();
            let step = (m - self.tonic()).rem_euclid(12);
            let shuns = self.state.map_or(0.0, |s| {
                let strange = if s.mode.contains(&step) { 0.0 } else { 1.2 };
                // one that may not close stays away from home
                strange + if !s.closes && step == 0 { 1.5 } else { 0.0 }
            });
            let cost =
                far + crowd + place + shuns + 1.3 * clash(m, bass) + 0.9 * clash(m, lead) + 1.6 * self.rng.uniform();
            if cost < best.0 {
                best = (cost, m);
            }
        }
        best.1
    }

    fn next(&mut self) {
        if let Some((tone, length)) = self.plan.pop() {
            (self.tone, self.length, self.since, self.silent) = (tone, length, 0, 0);
        } else {
            self.length = 0;
        }
    }

    fn second(&mut self, game: &Registers) -> Registers {
        let mut r = *game;
        self.since += 1;
        if self.length > 0 && self.since >= self.length && !self.plan.is_empty() {
            self.next();
        }
        // a last tone is held until the next note of the game decides what follows
        let sounds = self.length > 0 && f64::from(self.since) < f64::from(self.length) + 1.2 * self.beat;
        if !sounds {
            self.silent = self.silent.saturating_add(1);
        }
        let gate = sounds && !self.stroke;
        self.stroke = false;
        let t = f64::from(self.since) / 1000.0;
        let u = (f64::from(self.since) / f64::from(self.length.max(1))).min(1.0);
        let depth = 17.0 + 5.0 * self.stands(Axis::Desire);
        let swing = depth * ((t - 0.25) / 0.4).clamp(0.0, 1.0) * (TAU * 5.6 * t).sin();
        let hz = 440.0 * 2f64.powf((f64::from(self.tone) - 69.0 + swing / 100.0) / 12.0);
        let swell = 0.40 + 0.06 * self.stands(Axis::Arousal) + 0.30 * (core::f64::consts::PI * (0.15 + 0.75 * u)).sin();
        let [lo, hi] = self.clock.word(hz).to_le_bytes();
        r.0[7..14].copy_from_slice(&[lo, hi, 0, 0, 0x20 | u8::from(gate), 0x32, 0xF8]);
        r.0[24] = game.0[24] & 0xF0 | (15.0 * swell).round() as u8;
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Notes as the game sends them: 200 ms, 40 ms nothing, always as loud.
    fn game(ms: u32) -> Registers {
        let words = include_bytes!("../../../fixtures/starwake.words").as_chunks::<2>().0;
        let n = (ms / 240) as usize;
        let bass = [38.0, 36.0, 34.0, 33.0][n / 8 % 4];
        let [blo, bhi] = Clock::Pal.word(440.0 * 2f64.powf((bass - 69.0) / 12.0)).to_le_bytes();
        let mut r = Registers::default();
        let [lo, hi] = words[n % 128];
        for (reg, v) in [(0, lo), (1, hi), (4, 0x20 | u8::from(ms % 240 < 200)), (14, blo), (15, bhi), (24, 13)] {
            r.store(reg, v);
        }
        r
    }

    fn listen(seed: u64) -> Vec<[Registers; 3]> {
        let mut two = Improviser::new(Clock::Pal, seed);
        (0..60_000).map(|ms| two.hear(&game(ms))).collect()
    }

    #[test]
    fn the_first_keeps_the_games_notes_and_binds_some() {
        let all = listen(7);
        assert!(all.iter().enumerate().all(|(ms, r)| r[0].word(0) == game(ms as u32).word(0)));
        let strokes = all.windows(2).filter(|w| !w[0][0].gate(0) && w[1][0].gate(0)).count();
        assert!((60..170).contains(&strokes), "{strokes} strokes for 250 notes");
        let mut levels: Vec<u8> = all.iter().map(|r| r[0].0[24] & 15).collect();
        levels.sort_unstable();
        assert!(levels[54_000] >= levels[6_000] + 3);
    }

    #[test]
    fn the_second_fills_the_gaps_and_fits() {
        let all = listen(7);
        let sounding = all.iter().filter(|r| r[1].gate(1)).count();
        assert!((36_000..57_000).contains(&sounding), "{sounding}");
        // long and short, unlike the game
        let mut lengths = Vec::new();
        let (mut tone, mut from) = (0, 0);
        let (mut bad, mut count) = (0, 0);
        for (ms, r) in all.iter().enumerate() {
            let m = if r[1].gate(1) { midi(Clock::Pal.pitch(r[1].word(1))).round() as i32 } else { 0 };
            if m != tone {
                if tone != 0 {
                    lengths.push(ms - from);
                }
                (tone, from) = (m, ms);
            }
            if m != 0 && ms > 5_000 {
                count += 1;
                let bass = midi(Clock::Pal.pitch(game(ms as u32).word(2))).round() as i32;
                bad += usize::from(clash(m, bass) >= 2.0);
            }
        }
        assert!(lengths.iter().any(|l| *l > 1000) && lengths.iter().any(|l| (60..130).contains(l)), "{lengths:?}");
        assert!(bad * 5 < count, "{bad} of {count} ms clash with the bass");
    }

    #[test]
    fn a_state_brings_its_own_tones_and_keeps_its_word() {
        use crate::qualia::STATES;
        // share of the time on every step above D, in one state
        let steps = |id: &str| {
            let mut two = Improviser::new(Clock::Pal, 7);
            two.feel(STATES.iter().find(|s| s.id == id));
            let mut on = [0.0; 12];
            for ms in 0..120_000 {
                let r = two.hear(&game(ms))[1];
                if r.gate(1) {
                    let m = midi(Clock::Pal.pitch(r.word(1))).round() as i32;
                    on[(m - 2).rem_euclid(12) as usize] += 1.0 / 120_000.0;
                }
            }
            (two.tonic(), on)
        };
        let (tonic, dorian) = steps("endurance_ritual_breathing");
        let (_, door) = steps("longing_doorway_pause");
        let (_, still) = steps("stillness_safe_void");
        assert_eq!(tonic, 2);
        // the natural sixth and the held fourth are there; the doorway has the flat sixth
        assert!(dorian[9] > 0.05 && dorian[5] > 0.05 && dorian[9] > dorian[8], "{dorian:?}");
        assert!(door[9] < 0.5 * dorian[9] && door[5] > 0.1, "{door:?}");
        assert!(still[0] + still[7] > 0.4, "{still:?}");
    }

    #[test]
    fn a_seed_invents_the_same_again_and_another_something_else() {
        let (a, b, c) = (listen(7), listen(7), listen(8));
        assert!(a == b && a != c);
    }

    #[test]
    fn when_the_game_is_silent_nobody_invents() {
        let mut two = Improviser::new(Clock::Pal, 7);
        for ms in 0..10_000 {
            two.hear(&game(ms));
        }
        let mut off = game(0);
        off.store(4, 0x20);
        let last: Vec<_> = (0..3_000).map(|_| two.hear(&off)).collect();
        assert!(last[1_000..].iter().all(|r| !r[0].gate(0) && !r[1].gate(1)));
    }
}
