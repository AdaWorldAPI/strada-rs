//! Who joins for the finale: two cellos and a kettledrum on a second chip's registers,
//! and the rest of every section.
//!
//! Five strings are bowed one by one. A section of them would be too much for a phone,
//! so the others at each stand are copies of their leader: each a little late, at a place
//! of its own, and slowly wandering, which bends their pitch by a few cents. That is a
//! studio's trick and not a simulation of many players.

use crate::RATE;
use crate::aperture::Air;
use crate::bow::{AHEAD, Bowing, Size, Touch};
use crate::motion::Rng;
use crate::sid::{Clock, Registers, Write};
use core::f64::consts::TAU;
use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};

/// Others at one stand.
const OTHERS: usize = 6;
const LINE: usize = 1 << 12;

/// Everybody at the stands behind one player.
#[derive(Clone)]
pub struct Section {
    line: Vec<f64>,
    at: usize,
    /// Delay, its slow and quick wandering in samples, their rates, and two levels.
    seats: [[f64; 7]; OTHERS],
    delay: [f64; OTHERS],
}

impl Section {
    /// A section around `place`, from -1 on the left to 1 on the right.
    pub fn new(place: f64, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let seats = core::array::from_fn(|i| {
            let k = i as f64;
            let p = (place + 0.5 * (k / (OTHERS - 1) as f64 - 0.5)).clamp(-1.0, 1.0);
            let turn = (p + 1.0) * core::f64::consts::FRAC_PI_4;
            [
                (0.010 + 0.0055 * k + 0.003 * rng.uniform()) * RATE,
                (0.5 + 0.5 * rng.uniform()) * 1e-3 * RATE,
                (0.02 + 0.03 * rng.uniform()) * 1e-3 * RATE,
                0.10 + 0.25 * rng.uniform(),
                4.8 + 1.4 * rng.uniform(),
                turn.cos(),
                turn.sin(),
            ]
        });
        Section { line: vec![0.0; LINE], at: 0, seats, delay: seats.map(|s| s[0]) }
    }

    /// Where everybody is in this millisecond: delays now, and their change per sample.
    fn wander(&mut self, ms: u64) -> [[f64; 2]; OTHERS] {
        let t = ms as f64 / 1000.0;
        core::array::from_fn(|i| {
            let [base, slow, quick, a, b, ..] = self.seats[i];
            let to = base + slow * (TAU * (a * t + i as f64 / 6.0)).sin() + quick * (TAU * b * t + i as f64).sin();
            let from = core::mem::replace(&mut self.delay[i], to);
            [from, (to - from) / FRAME as f64]
        })
    }

    fn run(&mut self, x: f64, walk: &[[f64; 2]; OTHERS], k: usize) -> [f64; 2] {
        self.at = (self.at + 1) & (LINE - 1);
        self.line[self.at] = x;
        let mut out = [0.0; 2];
        for (seat, [from, by]) in self.seats.iter().zip(walk) {
            let d = from + by * k as f64;
            let back = |n: usize| self.line[self.at.wrapping_sub(n) & (LINE - 1)];
            let y = back(d as usize) + d.fract() * (back(d as usize + 1) - back(d as usize));
            out[0] += seat[5] * y;
            out[1] += seat[6] * y;
        }
        // six who are not in step are 7.8 dB louder than one
        out.map(|o| 0.5 * o)
    }

    /// One millisecond of the whole section without its leader.
    pub fn play(&mut self, ms: u64, x: &[f64; FRAME]) -> [[f64; 2]; FRAME] {
        let walk = self.wander(ms);
        core::array::from_fn(|k| self.run(x[k], &walk, k))
    }
}

/// Tones of a kettledrum's skin against its main one, seconds they last, and strengths.
/// Textbook values for a tuned drum, where the air under the skin has pulled the tones
/// close to 2:3:4:5.
const SKIN: [[f64; 3]; 5] =
    [[1.0, 1.9, 1.0], [1.504, 2.3, 0.8], [1.742, 0.7, 0.3], [2.0, 1.9, 0.45], [2.494, 1.3, 0.25]];

/// A kettledrum. Every opening of the gate is a stroke.
#[derive(Clone, Default)]
struct Kettle {
    tones: [[f64; 2]; 5],
    turn: [[f64; 2]; 5],
    open: bool,
    // strength of the last stroke, and samples of felt left on the skin
    stroke: (f64, u32),
}

impl Kettle {
    const FELT: u32 = 190;

    fn hear(&mut self, regs: &Registers, clock: Clock) {
        let open = regs.gate(2);
        if open && !self.open {
            let hz = clock.pitch(regs.word(2));
            self.turn = SKIN.map(|[over, last, _]| {
                let (r, w) = (10f64.powf(-3.0 / (last * RATE)), TAU * hz * over / RATE);
                [r * w.cos(), r * w.sin()]
            });
            let level = f64::from(regs.0[20] >> 4) / 15.0;
            self.stroke = (level.powf(1.5) * regs.volume(), Self::FELT);
        }
        self.open = open;
    }

    fn sample(&mut self) -> f64 {
        let (size, left) = self.stroke;
        self.stroke.1 = left.saturating_sub(1);
        let push =
            size * (core::f64::consts::PI * f64::from(left) / f64::from(Self::FELT)).sin() / f64::from(Self::FELT);
        let mut y = 0.0;
        for ((z, t), skin) in self.tones.iter_mut().zip(&self.turn).zip(&SKIN) {
            *z = [z[0] * t[0] - z[1] * t[1] + skin[2] * push, z[0] * t[1] + z[1] * t[0]];
            y += z[1];
        }
        y
    }
}

struct Stand {
    hand: Bowing,
    cello: Violin,
    air: Air,
    section: Section,
}

/// The writes of one chip that is read and not heard.
pub struct Score {
    clock: Clock,
    writes: Vec<Write>,
    /// What the hands have read, a little ahead, and what is now.
    pub ahead: Registers,
    now: Registers,
    taken: [usize; 2],
}

impl Score {
    /// On the stand.
    pub fn new(clock: Clock, writes: Vec<Write>) -> Self {
        Score { clock, writes, ahead: Registers::default(), now: Registers::default(), taken: [0; 2] }
    }

    /// The writes, to begin anew with them.
    pub fn into_writes(self) -> Vec<Write> {
        self.writes
    }

    /// Continue from another place. Gates open with the next note.
    pub fn jump(&mut self, ms: u64) {
        let cycle = (ms as f64 * self.clock.hz() / 1000.0) as u64;
        let n = self.writes.partition_point(|w| w.cycle < cycle);
        for w in &self.writes[..n] {
            let value = if w.reg % 7 == 4 && w.reg < 21 { w.value & 0xFE } else { w.value };
            self.ahead.store(w.reg, value);
        }
        self.now = self.ahead;
        self.taken = [n; 2];
    }

    /// Read on to this millisecond.
    pub fn turn(&mut self, ms: u64) {
        let per_ms = self.clock.hz() / 1000.0;
        let [soon, now] = &mut self.taken;
        for (regs, taken, until) in [(&mut self.ahead, soon, ms + AHEAD + 1), (&mut self.now, now, ms + 1)] {
            let until = (until as f64 * per_ms) as u64;
            while let Some(w) = self.writes.get(*taken).filter(|w| w.cycle < until) {
                regs.store(w.reg, w.value);
                *taken += 1;
            }
        }
    }
}

/// Everybody who reads the second chip.
pub struct Pit {
    /// What they read.
    pub score: Score,
    stands: [Stand; 2],
    kettle: Kettle,
    /// Their part played beforehand, from a millisecond on, and whether they have begun
    /// to play themselves; then they go on.
    tape: (u64, Vec<[i16; 2]>),
    live: bool,
}

/// What 1.0 is on the tape. Everybody together stays below 8.
const TAPE: f64 = 4096.0;

impl Pit {
    /// Two cellos and a drum with these writes on their stands.
    pub fn new(clock: Clock, writes: Vec<Write>, seed: u64) -> Self {
        let whole = crate::stage::rooted(ViolinPreset::cello());
        let air = Air::of(&whole);
        let preset = ViolinPreset { f_holes: 0.0, open_strings: 0.0, room: 0.0, ..whole.with_rosin(0.82) };
        let stand = |v: usize, place: f64| {
            let mut hand = Bowing::new(clock, v, seed + 20 + v as u64);
            hand.size = Size::Cello;
            Stand {
                hand,
                cello: Violin::new(&preset, seed + 30 + v as u64),
                air: air.clone(),
                section: Section::new(place, seed + 40 + v as u64),
            }
        };
        Pit {
            score: Score::new(clock, writes),
            stands: [stand(0, 0.45), stand(1, 0.75)],
            kettle: Kettle::default(),
            tape: (0, Vec::new()),
            live: false,
        }
    }

    /// Play beforehand, without anybody listening, from one millisecond to another.
    pub fn rehearse(&mut self, from: u64, to: u64) -> Vec<[i16; 2]> {
        self.score.jump(from);
        (from..to)
            .flat_map(|ms| self.render(ms, true, &Touch::default()))
            .map(|o| o.map(|x| (x * TAPE).round() as i16))
            .collect()
    }

    /// Put more of a tape that begins at `from` on the machine. It is used where it is
    /// there in time; who has begun to play goes on playing.
    pub fn load(&mut self, from: u64, more: &[[i16; 2]]) {
        self.tape.0 = from;
        self.tape.1.extend_from_slice(more);
    }

    /// Play one millisecond, if anybody is to be heard. Reading goes on in any case.
    pub fn render(&mut self, ms: u64, heard: bool, touch: &Touch) -> [[f64; 2]; FRAME] {
        self.score.turn(ms);
        let mut out = [[0.0; 2]; FRAME];
        if !heard {
            return out;
        }
        let at = ms.checked_sub(self.tape.0).map_or(usize::MAX, |ms| ms as usize * FRAME);
        if let Some(tape) = self.tape.1.get(at..at.saturating_add(FRAME)).filter(|_| !self.live) {
            out.iter_mut().zip(tape).for_each(|(o, t)| *o = t.map(|x| f64::from(x) / TAPE));
            return out;
        }
        self.live = true;
        for s in &mut self.stands {
            let bow: BowFrame = s.hand.step(&self.score.ahead, s.cello.slips(), touch, None);
            let mut dry = [[0.0f32; 2]; FRAME];
            s.cello.render(bow, &mut dry);
            let x = dry.map(|d| {
                let wood = 0.5 * f64::from(d[0] + d[1]);
                wood + s.air.run(wood)
            });
            for ((o, x), rest) in out.iter_mut().zip(&x).zip(s.section.play(ms, &x)) {
                // the leader sits where the middle of the section is
                o[0] += 0.6 * (0.55 * x + rest[0]);
                o[1] += 0.6 * (0.85 * x + rest[1]);
            }
        }
        self.kettle.hear(&self.score.now, self.score.clock);
        for o in &mut out {
            let y = 0.8 * self.kettle.sample();
            *o = [o[0] + y, o[1] + 0.8 * y];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observe::{partial, rms};

    #[test]
    fn a_section_is_wider_than_its_leader_and_in_tune() {
        let mut s = Section::new(-0.6, 3);
        let mut out = Vec::new();
        for ms in 0..3_000u64 {
            let x = core::array::from_fn(|i| (TAU * 440.0 * (ms as f64 * 48.0 + i as f64) / RATE).sin());
            out.extend(s.play(ms, &x));
        }
        let [l, r] = [0, 1].map(|e| out[48_000..].iter().map(|o| o[e]).collect::<Vec<f64>>());
        assert!(rms(&l) > 1.3 * rms(&r), "sits on the left");
        // still an A: nearly everything lies within ten cents of it
        let near: f64 =
            (-10..=10).map(|c| partial(&l, 440.0 * 2f64.powf(f64::from(c) / 1200.0)).norm()).fold(0.0, f64::max);
        let off = partial(&l, 440.0 * 2f64.powf(40.0 / 1200.0)).norm();
        assert!(near > 10.0 * off, "{near} {off}");
    }

    #[test]
    fn the_drum_sounds_when_it_is_struck_and_then_fades() {
        let (mut k, mut regs) = (Kettle::default(), Registers::default());
        let [lo, hi] = Clock::Pal.word(110.0).to_le_bytes();
        for (r, v) in [(14, lo), (15, hi), (20, 0xF0), (24, 15)] {
            regs.store(r, v);
        }
        k.hear(&regs, Clock::Pal);
        assert_eq!(k.sample(), 0.0);
        regs.store(18, 0x11);
        k.hear(&regs, Clock::Pal);
        let x: Vec<f64> = (0..96_000).map(|_| k.sample()).collect();
        assert!(rms(&x[1_000..9_000]) > 20.0 * rms(&x[88_000..]) && rms(&x[1_000..9_000]) > 1e-3);
        assert!(partial(&x[1_000..30_000], 110.0).norm() > 5.0 * partial(&x[1_000..30_000], 130.0).norm());
    }
}
