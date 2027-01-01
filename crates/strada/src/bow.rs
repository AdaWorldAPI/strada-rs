//! From register writes to an arm: the bow reads what the chip is told.
//!
//! Nothing is transcribed into notes. Every millisecond the hand looks at the
//! registers and moves, so vibrato, slides, arpeggios and pulse-width sweeps arrive
//! as what they are: motion.
//!
//! | register | hand |
//! |---|---|
//! | gate opens | a new stroke, the bow turns round |
//! | frequency changes by a small step | the finger rolls or slides |
//! | frequency jumps | another finger drops |
//! | envelope and volume | bow speed, and weight with it |
//! | pulse width | the contact point wanders |
//! | filter cutoff (if the voice is filtered) | towards the bridge |
//! | noise | more rosin texture: a faster, lighter bow |
//! | gate closes | the bow slows and lifts, the string rings |
//!
//! The pressure law (force measured against the point where the string starts to
//! flow) and the shape of a détaché stroke follow ndarray's `Player`, whose own
//! version works on finished phrases only.

use crate::ear::Heard;
use crate::motion::{Drift, Limb, Rng};
use crate::sid::{Clock, Envelope, Registers};
use ndarray::hpc::audio::bowed::BowFrame;

/// How far ahead the hand reads the registers, in milliseconds. A stroke has to be
/// prepared before it speaks.
pub const AHEAD: u64 = 30;
/// Bow drawn before the arm turns round inside a held note, in metres. A real bow
/// has about 0.62; this arm is allowed a longer one, because every turn costs the
/// string a few periods to settle.
const HAIR: f64 = 1.1;

/// Cents per second that the finger moves for every cent it is off.
const FINGER: f64 = 3.0;
/// What a listener may change while the performance stays the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Factor on the bow force.
    pub force: f64,
    /// Factor on the bow speed. The force follows it.
    pub speed: f64,
    /// Shift of the contact point, positive away from the bridge.
    pub contact: f64,
    /// Unsteadiness of hand and arm: 1 is a person, 0 a machine.
    pub sway: f64,
    /// Drive of the arm: how far strokes open after the attack and how wide the range
    /// between soft and loud is. 1 is the hand as written, 0 an even one.
    pub verve: f64,
}

impl Default for Touch {
    fn default() -> Self {
        Touch { force: 1.0, speed: 1.0, contact: 0.0, sway: 1.0, verve: 1.0 }
    }
}

/// How long a [`Bowing::bear`] carries its bow through silence, in ms, and how many notes
/// it adds to the first on one bow.
const GAP: u64 = 70;
const WALK: u32 = 3;

/// Semitones above A1 that a hand keeps apart.
const TONES: usize = 72;
/// By how much the bow weighs more at the frog, and less at the tip.
const FROG: f64 = 0.10;

/// The least and the most a hand tries, as a share of the usual force.
const LIGHT: f64 = 0.55;
const HEAVY: f64 = 1.3;
/// How far above the edge a hand stays.
const CLEAR: f64 = 1.18;

/// What a hand knows about tones it has played, by bow direction.
#[derive(Clone, Debug)]
pub struct Muscle {
    found: [[f64; 2]; TONES],
    /// The force at which a tone broke loose.
    edge: [[f64; 2]; TONES],
    now: f64,
    tone: usize,
    since: u64,
    felt: u64,
}

impl Default for Muscle {
    fn default() -> Self {
        Muscle { found: [[1.0; 2]; TONES], edge: [[0.0; 2]; TONES], now: 1.0, tone: 0, since: 0, felt: 0 }
    }
}

impl Muscle {
    /// Bytes for a tone in [`Muscle::to_bytes`].
    pub const EACH: usize = 4;
    /// All of them.
    pub const BYTES: usize = Self::EACH * TONES;

    /// Place of a tone, a MIDI number.
    pub fn place(midi: f64) -> usize {
        (midi - 33.0).round().clamp(0.0, TONES as f64 - 1.0) as usize
    }

    /// What it knows, to be kept: for every tone up and down bow, and for each the force
    /// it found and where the tone broke loose, in 180ths of the usual force. Two zeros
    /// say that it does not know.
    pub fn to_bytes(&self) -> [u8; Self::BYTES] {
        let mut out = [0; Self::BYTES];
        for (b, (found, edge)) in out.as_chunks_mut::<4>().0.iter_mut().zip(self.found.iter().zip(&self.edge)) {
            for way in 0..2 {
                if found[way] != 1.0 || edge[way] > 0.0 {
                    b[2 * way] = (180.0 * found[way]).round() as u8;
                    b[2 * way + 1] = (180.0 * edge[way]).round() as u8;
                }
            }
        }
        out
    }

    /// Learn what was kept. What the bytes do not know stays as it is.
    pub fn learn(&mut self, kept: &[u8; Self::BYTES]) {
        for (tone, b) in kept.as_chunks::<4>().0.iter().enumerate() {
            for way in 0..2 {
                if b[2 * way] > 0 {
                    self.found[tone][way] = (f64::from(b[2 * way]) / 180.0).clamp(LIGHT, HEAVY);
                    self.edge[tone][way] = (f64::from(b[2 * way + 1]) / 180.0).min(HEAVY);
                }
            }
        }
    }
}

/// A later movement of one joint.
#[derive(Clone, Copy, Debug)]
struct Plan {
    at: u64,
    limb: Joint,
    value: f64,
    rise: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Joint {
    Speed,
    Force,
}

/// The arm and hand of one player.
#[derive(Clone, Debug)]
pub struct Bowing {
    /// The instrument in this hand.
    pub size: Size,
    clock: Clock,
    voice: usize,
    env: Envelope,
    gate: bool,
    ms: u64,
    /// When the present stroke speaks, in the hand's own milliseconds.
    stroke: u64,
    dir: f64,
    used: f64,
    word: u16,
    finger: Limb,
    /// Where the finger is meant to be, log2 Hz.
    aim: f64,
    speed: Limb,
    force: Limb,
    level: Limb,
    place: Limb,
    plans: Vec<Plan>,
    pushing: f64,
    gave: u64,
    /// What it has learnt, see [`Bowing::ease`].
    knows: Muscle,
    /// Plays a quick bass as a heavy animal walks: four notes on one long bow that stays
    /// on the string through the gaps between them, light, without a bite, and far from the bridge. A thick
    /// string needs longer to fall into its swing than such notes last.
    pub bear: bool,
    /// Milliseconds since the chip closed the note, and notes on this bow after the first.
    gap: (u64, u32),
    /// Whether it learns, and feels the weight of its bow. Without, every tone gets the
    /// same force for its speed.
    pub learns: bool,
    string: f64,
    /// The string this player stays on, or the one that suits the pitch.
    pub on: Option<OneString>,
    drift: [Drift; 3],
    rng: Rng,
    /// What the ear has asked of the finger, in cents, and how far it has followed.
    wish: f64,
    trim: Limb,
}

/// What a hand holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    /// From G3.
    #[default]
    Violin,
    /// From C3.
    Viola,
    /// From C2.
    Cello,
}

impl Size {
    /// A chip has no lowest tone, a string instrument has: what lies under its lowest
    /// string it plays an octave or more higher. Bowed below that the model only
    /// scratches.
    pub fn playable(self, hz: f64) -> f64 {
        let lowest = match self {
            Size::Violin => 190.0,
            Size::Viola => 126.8,
            Size::Cello => 63.4,
        };
        hz * 2f64.powf((lowest / hz.max(1.0)).log2().ceil().max(0.0))
    }

    /// Wave impedance of the string on which this pitch is usually played, in kg/s.
    pub fn string(self, hz: f64) -> f64 {
        match self {
            Size::Violin => string_weight(hz),
            Size::Viola => match hz {
                f if f < 194.0 => 0.52,
                f if f < 291.0 => 0.44,
                f if f < 437.0 => 0.39,
                _ => 0.35,
            },
            Size::Cello => match hz {
                f if f < 97.0 => 1.1,
                f if f < 146.0 => 0.9,
                f if f < 219.0 => 0.7,
                _ => 0.55,
            },
        }
    }
}

/// One string of the violin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OneString {
    /// Pitch without a finger.
    pub open: f64,
    /// Wave impedance in kg/s: heavier and tighter strings have more.
    pub weight: f64,
}

/// The G string, and the D string beside it.
pub const G: OneString = OneString { open: 196.0, weight: 0.37 };
/// See [`G`].
pub const D: OneString = OneString { open: 293.66, weight: 0.34 };

/// Wave impedance of the string a pitch is played on, as in ndarray's player.
pub fn string_weight(hz: f64) -> f64 {
    match hz {
        f if f < 293.0 => 0.37,
        f if f < 440.0 => 0.34,
        f if f < 659.0 => 0.30,
        _ => 0.25,
    }
}

/// Force at which a string of this impedance flows once per period.
pub fn flowing_force(hz: f64, string: f64, speed: f64, contact: f64) -> f64 {
    0.36 * (440.0 / hz).powf(0.3) * 2.0 * string * speed.abs() / (0.52 * contact)
}

/// Share of the usual force at which a cello's string holds its swing far from the
/// bridge, measured: less than all of it on the lowest, a little more from D3 on.
fn light(hz: f64) -> f64 {
    (0.8 + 0.4 * (hz / 75.0).log2()).clamp(0.8, 1.2)
}

impl Bowing {
    /// A player for one voice of the chip. The seed is the player's character.
    pub fn new(clock: Clock, voice: usize, seed: u64) -> Self {
        Bowing {
            clock,
            voice,
            size: Size::default(),
            env: Envelope::default(),
            gate: false,
            ms: 0,
            stroke: 0,
            dir: -1.0,
            used: 0.0,
            word: 0,
            finger: Limb::new(220f64.log2()),
            aim: 220f64.log2(),
            speed: Limb::new(0.0),
            force: Limb::new(0.0),
            level: Limb::new(0.0),
            place: Limb::new(0.165),
            plans: Vec::new(),
            pushing: 0.0,
            gave: 0,
            knows: Muscle::default(),
            bear: false,
            gap: (0, 0),
            learns: true,
            string: 0.37,
            on: None,
            drift: [Drift::new(0.5, 0.05), Drift::new(0.06, 0.03), Drift::new(0.5, 1.6 / 1200.0)],
            rng: Rng::new(seed),
            trim: Limb::new(0.0),
            wish: 0.0,
        }
    }

    fn plan(&mut self, after: u64, limb: Joint, value: f64, rise: f64) {
        self.plans.push(Plan { at: self.ms + after, limb, value, rise });
    }

    /// What the hand has learnt so far.
    pub fn knows(&self) -> &Muscle {
        &self.knows
    }

    /// Another violin is put under the bow, whose string is at rest and has not
    /// slipped yet: it has to be caught as with a new stroke. What the hand knows it keeps.
    pub fn exchange(&mut self) {
        self.gave = 0;
        (self.stroke, self.pushing) = (self.ms, 1.0);
        (self.knows.since, self.knows.felt) = (self.ms, 0);
    }

    /// Begin with what was learnt before.
    pub fn recall(&mut self, kept: &[u8; Muscle::BYTES]) {
        self.knows.learn(kept);
    }

    /// How much of the usual force this note needs here, learnt while it sounds.
    ///
    /// A string locks into one standing wave just above the lightest bow that still holds
    /// it. So as long as it slips once a period the hand gives way a little, and presses
    /// again when it breaks loose twice; too heavy, it slips too rarely and the hand gives
    /// way at once. What it found it remembers, for this tone and this direction: a bow is
    /// heavier at the frog, where a down stroke begins, than at the tip.
    fn ease(&mut self, hz: f64, slips: u64) -> f64 {
        let tone = Muscle::place(69.0 + 12.0 * (hz / 440.0).log2());
        let way = usize::from(self.dir > 0.0);
        let m = &mut self.knows;
        let held = self.gate && self.ms > self.stroke + 120;
        if !held || tone != m.tone {
            (m.tone, m.since, m.felt) = (tone, self.ms, slips);
        }
        let periods = (self.ms - m.since) as f64 * 1e-3 * hz;
        if periods >= 10.0 {
            let once = (slips - m.felt) as f64 / periods;
            let (known, edge) = (&mut m.found[tone][way], &mut m.edge[tone][way]);
            if once > 1.07 {
                // over the edge: from now on it stays clear of this place
                *edge = edge.max(*known);
                *known = (*known * 1.10).max(CLEAR * *edge).min(HEAVY);
            } else if once < 0.93 {
                *known *= 0.94;
            } else {
                *known = (*known * 0.985).max(CLEAR * *edge).max(LIGHT).min(*known);
            }
            (m.since, m.felt) = (self.ms, slips);
        }
        m.now += 0.03 * (m.found[tone][way] - m.now);
        m.now
    }

    /// A new stroke. `spoken` is false for a turn in the middle of a note, which
    /// nobody should notice.
    fn strike(&mut self, spoken: bool) {
        // only an arm that is still moving swings through the turn
        let turning = if self.speed.goal().abs() > 0.3 { 0.10 } else { 0.0 };
        self.plans.clear();
        self.dir = -self.dir;
        self.used = 0.0;
        self.stroke = self.ms + AHEAD;
        self.pushing = 1.0;
        let d = self.dir;
        use Joint::{Force, Speed};
        // the hair sits down while the arm turns
        self.plan(0, Force, 1.05, 0.030);
        self.plan(0, Speed, -d * turning, 0.022);
        self.plan(AHEAD - 15, Speed, d * 1.08, 0.020);
        self.plan(AHEAD + 30, Force, 1.0, 0.050);
        if spoken {
            // and then the stroke opens
            self.plan(AHEAD + 90, Speed, d * 1.25, 0.22);
            self.plan(AHEAD + 90, Force, 1.10, 0.22);
            self.plan(AHEAD + 330, Force, 1.0, 0.35);
            self.plan(AHEAD + 330, Speed, d, 0.35);
        } else {
            self.plan(AHEAD + 60, Speed, d, 0.10);
        }
    }

    /// The pitch the finger is aiming for, without its unsteadiness and without
    /// corrections: the copy of the command that the ear compares with.
    pub fn meant(&self) -> f64 {
        2f64.powf(self.aim)
    }

    /// Move the finger by what was heard. Called once a millisecond. An arm that
    /// answered loudness in the same way was tried and steadied nothing.
    fn obey(&mut self, heard: Option<Heard>) {
        match heard {
            Some(h) if self.gate && h.sure => {
                self.wish = (self.wish - FINGER * 1e-3 * h.cents).clamp(-60.0, 60.0);
                self.trim.go(self.wish, 0.050);
            }
            Some(_) => {}
            None => {
                self.wish = 0.0;
                self.trim.go(0.0, 0.050);
            }
        }
    }

    /// Turn the bow now, if it is drawing.
    pub fn turn(&mut self) {
        if self.gate && self.ms > self.stroke + 60 {
            self.strike(true);
        }
    }

    /// Hear the registers of `AHEAD` milliseconds from now and move for one
    /// millisecond. `slips` is how often the string has slipped so far.
    pub fn step(&mut self, regs: &Registers, slips: u64, touch: &Touch, heard: Option<Heard>) -> BowFrame {
        let v = self.voice;
        let control = regs.control(v);
        // a voice that is told to be silent in other ways is silent here too
        let gate = regs.gate(v) && control & 0xF0 != 0 && control & 8 == 0;
        let (ad, sr) = (regs.0[7 * v + 5], regs.0[7 * v + 6]);
        let cycles = (self.clock.hz() / 1000.0) as u32;
        self.env.advance(cycles, gate, ad, sr);
        let word = regs.word(v);
        let mut gate = gate;
        if self.bear {
            if gate {
                self.gap.1 += u32::from(self.gate && self.gap.0 > 0);
                self.gap.0 = 0;
            } else {
                self.gap.0 += 1;
                gate = self.gate && self.gap.0 < GAP && self.gap.1 < WALK;
            }
        }
        if gate && !self.gate {
            self.gap.1 = 0;
            self.strike(true);
        }
        if !gate && self.gate {
            self.plans.clear();
            // the chip's release, as far as an arm can follow it
            let release = [6, 24, 48, 72, 114, 168, 204, 240, 300, 750][usize::from(sr & 15).min(9)];
            let fade = (f64::from(release) * 1e-3).clamp(0.05, 0.45);
            self.plan(AHEAD, Joint::Speed, 0.0, fade);
            self.plan(AHEAD, Joint::Force, 0.0, 0.8 * fade);
        }
        self.gate = gate;
        if word != self.word && word != 0 {
            let (to, from) = (self.size.playable(self.clock.pitch(word)).log2(), self.finger.goal());
            // one 50 Hz step of a vibrato is small: the finger rolls through the steps
            let rise = if (to - from).abs() < 0.8 / 12.0 { 0.022 } else { 0.003 };
            self.finger.go(to, rise);
            self.word = word;
        }
        let noise = control & 0x80 != 0;
        // an arm knows where a fast attack will end and does not overshoot with it: the
        // chip's peak becomes an accent of a third of its height
        let sustain = f64::from(sr >> 4) / 15.0;
        let env = if self.env.rising() && ad >> 4 < 5 { 1.0 } else { self.env.level() };
        let wish = (env.min(sustain) + 0.3 * (env - sustain).max(0.0)) * regs.volume();
        // before the stroke speaks the weight is already there
        // heavier strings answer later
        let slow = match self.size {
            Size::Violin => 1.0,
            Size::Viola => 1.25,
            Size::Cello => 1.8,
        };
        self.level.go(wish, slow * if self.ms < self.stroke { 0.008 } else { 0.035 });
        let level = self.level.step().max(0.0);
        // about 20 dB from a whisper to full force, and a real end at the bottom
        let pace =
            0.9016 * 0.5 * (2.3 * touch.verve * (level - 0.5)).exp() * 1.2 * (level / 0.06).min(1.0) * touch.speed;
        let pace = if noise { pace * 1.5 } else { pace };

        let ms = self.ms;
        let (speed, force) = (&mut self.speed, &mut self.force);
        self.plans.retain(|p| {
            if p.at <= ms {
                match p.limb {
                    Joint::Speed => speed.go(p.value, p.rise),
                    Joint::Force => force.go(p.value, p.rise),
                }
            }
            p.at > ms
        });
        let hz_log = self.finger.step();
        let d = [0, 1, 2].map(|i| touch.sway * self.drift[i].step(&mut self.rng));
        self.aim = hz_log;
        self.obey(heard);
        // how much of the string the finger leaves. Nothing holds an open one: no
        // finger that trembles, and none that could correct what the ear hears
        let stop = self.on.map_or(1.0, |s| (2f64.powf(hz_log) / s.open).max(1.0));
        let free = self.on.is_some() && stop < 1.02;
        let trim = self.trim.step() / 1200.0;
        let hz = 2f64.powf(if free { hz_log } else { hz_log + d[2] + trim });
        // an even arm keeps its speed where a driven one opens up
        let swing = self.speed.step();
        let swing = swing.signum() * (swing.abs().min(1.0) + touch.verve * (swing.abs() - 1.0).max(0.0));
        let drawn = swing * pace * (1.0 + d[0] + d[1]);
        let weight = self.force.step().max(0.0);

        self.used += drawn.abs() * 1e-3;
        if self.used > HAIR && self.gate && ms > self.stroke + 400 {
            self.strike(false);
        }

        let pulse = if control & 0x40 != 0 { 0.05 * (regs.width(v) - 0.5) } else { 0.0 };
        let bright = if regs.0[23] & (1 << v) != 0 { 0.030 * (regs.cutoff() - 0.5) } else { 0.0 };
        let far = if self.bear { 0.035 } else { 0.0 };
        self.place.go(0.165 + far - 0.030 * (level - 0.5) + pulse - bright + touch.contact, 0.060);
        // the bow stays where it is on the violin; of a stopped string that is a larger part
        let contact = (self.place.step().clamp(0.08, 0.22) * stop).min(0.28);

        // pushed until the string gives, then eased off at once
        if ms < self.stroke {
            self.gave = slips;
        } else if slips >= self.gave + 3 && (ms - self.stroke) as f64 * 1e-3 > 6.0 / hz {
            self.pushing *= 0.94;
        }
        self.string += 0.12 * (self.on.map_or_else(|| self.size.string(hz), |s| s.weight) - self.string);
        let paced = drawn.abs().max(0.6 * pace);
        let knows = if self.learns { self.ease(hz, slips) } else { 1.0 };
        // the bow's own weight: at the frog with the arm, at the tip against it
        let along = (self.used / HAIR).clamp(0.0, 1.0);
        let frog = if self.dir > 0.0 { 1.0 - 2.0 * along } else { 2.0 * along - 1.0 };
        let own = if self.learns { FROG * frog } else { 0.0 };
        let press = knows
            * (1.0 + own)
            * weight
            * flowing_force(hz, self.string, paced, contact)
            * if self.bear { light(hz) } else { 1.0 + self.pushing };
        self.ms += 1;
        BowFrame {
            pitch_hz: hz as f32,
            speed: drawn as f32,
            force: (press * touch.force * (1.0 + 0.5 * d[0] - 0.2 * d[1])) as f32,
            contact: contact as f32,
            string: self.string as f32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FRAME;
    use crate::observe::{cents, pitch, rms};
    use ndarray::hpc::audio::bowed::{Violin, ViolinPreset};

    /// Plays writes of `(millisecond, register, value)` and returns frames and sound.
    fn play(writes: &[(u64, u8, u8)], ms: u64) -> (Vec<BowFrame>, Vec<f64>, u64) {
        let mut regs = Registers::default();
        let mut hand = Bowing::new(Clock::Pal, 0, 11);
        let mut violin = Violin::new(&ViolinPreset { room: 0.0, ..ViolinPreset::golden() }, 3);
        let (mut frames, mut sound) = (vec![], vec![]);
        let mut out = [[0.0; 2]; FRAME];
        for t in 0..ms {
            for w in writes.iter().filter(|w| w.0 == t) {
                regs.store(w.1, w.2);
            }
            let f = hand.step(&regs, violin.slips(), &Touch::default(), None);
            violin.render(f, &mut out);
            frames.push(f);
            sound.extend(out.iter().map(|s| f64::from(s[0] + s[1]) * 0.5));
        }
        (frames, sound, violin.slips())
    }

    fn note(hz: f64) -> Vec<(u64, u8, u8)> {
        let [lo, hi] = Clock::Pal.word(hz).to_le_bytes();
        vec![(0, 0, lo), (0, 1, hi), (0, 5, 0x22), (0, 6, 0xA9), (0, 24, 15), (0, 4, 0x21)]
    }

    #[test]
    fn strokes_speak_in_tune_and_slip_once_a_period() {
        for hz in [196.5, 220.0, 330.0, 440.0, 594.7, 880.0] {
            let (_, y, slips) = play(&note(hz), 1500);
            let want = Clock::Pal.pitch(Clock::Pal.word(hz));
            let got = pitch(&y[36_000..], want);
            assert!(cents(got, want).abs() < 12.0, "{hz}: {:.1} cents", cents(got, want));
            let per = slips as f64 / (1.47 * want);
            assert!((0.8..1.35).contains(&per), "{hz}: {per:.2} slips a period");
            assert!(rms(&y[36_000..]) > 1e-3);
        }
    }

    #[test]
    fn what_happens_inside_a_note_reaches_the_string() {
        // a vibrato written as one step per frame, gate held all the time
        let mut w = note(440.0);
        for f in 20..70u64 {
            let hz = 440.0 * 2f64.powf(30.0 / 1200.0 * (f as f64 * 0.7).sin());
            let [lo, hi] = Clock::Pal.word(hz).to_le_bytes();
            w.extend([(f * 20, 0, lo), (f * 20, 1, hi)]);
        }
        let swing = |w: &[(u64, u8, u8)]| {
            let (f, ..) = play(w, 1400);
            let c: Vec<f64> = f[600..1300].iter().map(|f| cents(f64::from(f.pitch_hz), 440.0)).collect();
            c.iter().fold(f64::MIN, |a, &b| a.max(b)) - c.iter().fold(f64::MAX, |a, &b| a.min(b))
        };
        assert!(swing(&w) > 35.0 && swing(&note(440.0)) < 12.0, "{} {}", swing(&w), swing(&note(440.0)));
    }

    #[test]
    fn the_bow_turns_at_every_gate_and_lifts_at_the_end() {
        let mut w = note(330.0);
        w.extend([(300, 4, 0x20), (320, 4, 0x21), (800, 4, 0x20)]);
        let (f, y, _) = play(&w, 2600);
        assert!(f[250].speed * f[500].speed < 0.0);
        assert!(f[1400].force < 0.01);
        let tail = rms(&y[48 * 2400..]);
        assert!(tail < 0.05 * rms(&y[48 * 500..48 * 700]));
    }

    #[test]
    fn a_bear_walks_on_one_bow_where_a_hummingbird_turns_at_every_note() {
        // eight notes of 200 ms with 40 ms between them, as the game writes its bass
        let turns = |bear: bool| {
            let mut regs = Registers::default();
            let mut hand = Bowing::new(Clock::Pal, 0, 11);
            (hand.size, hand.bear) = (Size::Cello, bear);
            for (r, v) in [(5, 0x12), (6, 0x89), (24, 13)] {
                regs.store(r, v);
            }
            let (mut turns, mut rests, mut was) = (0, 0, 0.0);
            for ms in 0..8 * 240 {
                if ms % 240 == 0 {
                    let word = Clock::Pal.word([110.0, 146.8][ms / 240 % 2]);
                    regs.store(0, word as u8);
                    regs.store(1, (word >> 8) as u8);
                }
                regs.store(4, if ms % 240 < 200 { 0x11 } else { 0x10 });
                let speed = f64::from(hand.step(&regs, 0, &Touch { sway: 0.0, ..Touch::default() }, None).speed);
                turns += usize::from(speed * was < 0.0);
                rests += usize::from(ms > 400 && speed.abs() < 0.1);
                was = speed;
            }
            (turns, rests)
        };
        let (bird, bear) = (turns(false), turns(true));
        assert!(bird.0 >= 6 && bear.0 == 1 && bear.1 * 3 < bird.1, "{bird:?} {bear:?}");
    }

    #[test]
    fn a_hand_learns_how_little_a_tone_needs() {
        // one long tone, twice: pressed as always, and with a hand that learns
        let hold = |learns: bool| {
            let mut regs = Registers::default();
            let mut hand = Bowing::new(Clock::Pal, 0, 11);
            hand.learns = learns;
            let word = Clock::Pal.word(415.0);
            for (r, v) in [(0, word as u8), (1, (word >> 8) as u8), (5, 0x19), (6, 0xA8), (24, 15), (4, 0x21)] {
                regs.store(r, v);
            }
            let preset = ViolinPreset { room: 0.0, f_holes: 0.0, open_strings: 0.0, ..ViolinPreset::golden() };
            let mut violin = Violin::new(&preset, 3);
            let mut out = [[0.0; 2]; FRAME];
            let (mut force, mut slips) = (0.0, 0);
            for ms in 0..5_000 {
                let frame = hand.step(&regs, violin.slips(), &Touch { sway: 0.0, ..Touch::default() }, None);
                violin.render(frame, &mut out);
                if ms == 4_000 {
                    slips = violin.slips();
                }
                if ms >= 4_000 {
                    force += f64::from(frame.force) / 1_000.0;
                }
            }
            (force, (violin.slips() - slips) as f64 / 415.0, hand.knows.found)
        };
        let (pressed, learnt) = (hold(false), hold(true));
        assert!(learnt.0 < 0.9 * pressed.0, "{} N after {} N", learnt.0, pressed.0);
        assert!((learnt.1 - 1.0).abs() < 0.05, "and still one slip a period: {}", learnt.1);
        // it knows this tone now, and nothing about the others
        assert!(pressed.2.iter().flatten().all(|f| *f == 1.0));
        assert!((1..3).contains(&learnt.2.iter().filter(|f| **f != [1.0; 2]).count()));
    }

    #[test]
    fn a_violin_plays_no_bass() {
        for (hz, violin, viola, cello) in [
            (55.0, 220.0, 220.0, 110.0),
            (98.0, 196.0, 196.0, 98.0),
            (131.0, 262.0, 131.0, 131.0),
            (440.0, 440.0, 440.0, 440.0),
        ] {
            let got = [Size::Violin, Size::Viola, Size::Cello].map(|s| s.playable(hz));
            assert!(got.iter().zip([violin, viola, cello]).all(|(a, b)| (a - b).abs() < 1e-9), "{hz} {got:?}");
        }
    }
}
