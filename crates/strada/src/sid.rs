//! The sound chip as seen from its registers.
//!
//! An approximation written from the published register description of the
//! 6581/8580: 24-bit phase accumulators, the four waveforms, ring modulation, hard
//! sync, the envelope counter with its stepped exponential, and a linear
//! two-pole filter. Not modelled: the analogue waveform mixing of combined
//! waveforms, filter distortion, the volume-register sample trick, and readback of
//! OSC3/ENV3. It is a chip voice, not an emulator to compare others against.

use crate::RATE;

/// Chip clock in Hz. The same register word is a different pitch on each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// 985 248 Hz, 50 frames a second.
    Pal,
    /// 1 022 727 Hz, 60 frames a second.
    Ntsc,
}

impl Clock {
    /// Cycles per second.
    pub fn hz(self) -> f64 {
        match self {
            Clock::Pal => 985_248.0,
            Clock::Ntsc => 1_022_727.0,
        }
    }

    /// Cycles per video frame.
    pub fn frame(self) -> u64 {
        match self {
            Clock::Pal => 312 * 63,
            Clock::Ntsc => 263 * 65,
        }
    }

    /// Pitch of a frequency word: `word * clock / 2^24`.
    pub fn pitch(self, word: u16) -> f64 {
        f64::from(word) * self.hz() / 16_777_216.0
    }

    /// Nearest frequency word to a pitch.
    pub fn word(self, hz: f64) -> u16 {
        (hz * 16_777_216.0 / self.hz()).round().clamp(0.0, 65535.0) as u16
    }
}

/// One byte written to one register at one cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Write {
    /// Chip cycle counted from the start of the tune.
    pub cycle: u64,
    /// Register 0..=24, the offset from $D400.
    pub reg: u8,
    /// The byte.
    pub value: u8,
}

/// The 25 writable registers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Registers(pub [u8; 25]);

impl Registers {
    /// Store one byte. Addresses outside the chip are ignored.
    pub fn store(&mut self, reg: u8, value: u8) {
        if let Some(r) = self.0.get_mut(usize::from(reg)) {
            *r = value;
        }
    }

    /// Frequency word of voice 0..3.
    pub fn word(&self, v: usize) -> u16 {
        u16::from_le_bytes([self.0[7 * v], self.0[7 * v + 1]])
    }

    /// Pulse width of a voice, 0..1.
    pub fn width(&self, v: usize) -> f64 {
        f64::from(u16::from_le_bytes([self.0[7 * v + 2], self.0[7 * v + 3] & 15])) / 4096.0
    }

    /// Control byte of a voice.
    pub fn control(&self, v: usize) -> u8 {
        self.0[7 * v + 4]
    }

    /// Whether the gate is open.
    pub fn gate(&self, v: usize) -> bool {
        self.control(v) & 1 != 0
    }

    /// Filter cutoff, 0..1.
    pub fn cutoff(&self) -> f64 {
        f64::from((u16::from(self.0[22]) << 3) | u16::from(self.0[21] & 7)) / 2047.0
    }

    /// Master volume, 0..1.
    pub fn volume(&self) -> f64 {
        f64::from(self.0[24] & 15) / 15.0
    }
}

/// Cycles per envelope step for each rate nibble.
const PERIOD: [u32; 16] = [9, 32, 63, 95, 149, 220, 267, 313, 392, 977, 1954, 3126, 3907, 11720, 19532, 31251];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Attack,
    Decay,
    Release,
}

/// The envelope counter of one voice.
#[derive(Clone, Debug)]
pub struct Envelope {
    phase: Phase,
    level: u8,
    wait: u32,
    divide: u32,
    gate: bool,
}

impl Default for Envelope {
    fn default() -> Self {
        Envelope { phase: Phase::Release, level: 0, wait: 0, divide: 0, gate: false }
    }
}

impl Envelope {
    /// Level, 0..1.
    pub fn level(&self) -> f64 {
        f64::from(self.level) / 255.0
    }

    /// Whether the envelope is still climbing.
    pub fn rising(&self) -> bool {
        self.phase == Phase::Attack
    }

    /// Advance by `cycles` under these settings.
    pub fn advance(&mut self, mut cycles: u32, gate: bool, ad: u8, sr: u8) {
        if gate != self.gate {
            self.gate = gate;
            self.phase = if gate { Phase::Attack } else { Phase::Release };
        }
        loop {
            let rate = match self.phase {
                Phase::Attack => ad >> 4,
                Phase::Decay => ad & 15,
                Phase::Release => sr & 15,
            };
            let left = PERIOD[usize::from(rate)].saturating_sub(self.wait).max(1);
            if cycles < left {
                self.wait += cycles;
                return;
            }
            cycles -= left;
            self.wait = 0;
            self.tick(sr >> 4);
        }
    }

    fn tick(&mut self, sustain: u8) {
        if self.phase == Phase::Attack {
            self.level = self.level.saturating_add(1);
            self.divide = 0;
            if self.level == 255 {
                self.phase = Phase::Decay;
            }
            return;
        }
        // the falling slopes bend by dividing the clock further at low levels
        self.divide += 1;
        let by = match self.level {
            94.. => 1,
            55..=93 => 2,
            27..=54 => 4,
            15..=26 => 8,
            7..=14 => 16,
            _ => 30,
        };
        if self.divide < by {
            return;
        }
        self.divide = 0;
        if self.phase == Phase::Release || self.level > sustain * 17 {
            self.level = self.level.saturating_sub(1);
        }
    }
}

#[derive(Clone, Debug)]
struct Voice {
    acc: u32,
    noise: u32,
    env: Envelope,
}

/// What one output sample of the chip consists of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChipSample {
    /// Each voice after its envelope, before filter and volume, -1..1.
    pub voice: [f64; 3],
    /// The chip's own output: filter, routing and volume applied.
    pub mix: f64,
}

/// The chip, rendering at 48 kHz from single cycles.
#[derive(Clone, Debug)]
pub struct Chip {
    /// Current register contents.
    pub regs: Registers,
    clock: Clock,
    voices: [Voice; 3],
    cycle: u64,
    half: u64,
    // the last two averages at 96 kHz, for the decimation
    past: [[f64; 3]; 2],
    svf: [f64; 2],
}

impl Chip {
    /// A silent chip.
    pub fn new(clock: Clock) -> Self {
        let voice = || Voice { acc: 0, noise: 0x7F_FFF8, env: Envelope::default() };
        Chip {
            regs: Registers::default(),
            clock,
            voices: [voice(), voice(), voice()],
            cycle: 0,
            half: 0,
            past: [[0.0; 3]; 2],
            svf: [0.0; 2],
        }
    }

    /// Cycles rendered so far.
    pub fn cycle(&self) -> u64 {
        self.cycle
    }

    /// Set the chip's clock to an output sample without sounding what lies between.
    pub fn skip(&mut self, samples: u64) {
        self.half = 2 * samples;
        self.cycle = (self.half as f64 * self.clock.hz() / (2.0 * RATE)) as u64;
    }

    /// Envelope level of a voice.
    pub fn level(&self, v: usize) -> f64 {
        self.voices[v].env.level()
    }

    fn step(&mut self, sum: &mut [f64; 3]) {
        let before = [0, 1, 2].map(|v| self.voices[v].acc);
        for v in 0..3 {
            let c = self.regs.control(v);
            let word = u32::from(self.regs.word(v));
            let x = &mut self.voices[v];
            x.acc = if c & 8 != 0 { 0 } else { (x.acc + word) & 0xFF_FFFF };
            if !before[v] & x.acc & 0x08_0000 != 0 {
                let bit = ((x.noise >> 22) ^ (x.noise >> 17)) & 1;
                x.noise = ((x.noise << 1) | bit) & 0x7F_FFFF;
            }
        }
        // hard sync: a voice restarts when its neighbour's top bit rises
        for v in 0..3 {
            let n = (v + 2) % 3;
            if self.regs.control(v) & 2 != 0 && !before[n] & self.voices[n].acc & 0x80_0000 != 0 {
                self.voices[v].acc = 0;
            }
        }
        for (v, s) in sum.iter_mut().enumerate() {
            let c = self.regs.control(v);
            if c & 0xF0 == 0 {
                continue;
            }
            let acc = self.voices[v].acc;
            let mut wave = 0xFFFu32;
            if c & 0x10 != 0 {
                let ring = if c & 4 != 0 { self.voices[(v + 2) % 3].acc } else { 0 };
                let fold = (acc ^ ring) & 0x80_0000 != 0;
                let a = if fold { !acc } else { acc };
                wave &= (a >> 11) & 0xFFF;
            }
            if c & 0x20 != 0 {
                wave &= acc >> 12;
            }
            if c & 0x40 != 0 {
                let w = &self.regs.0[7 * v + 2..];
                let width = u32::from(w[0]) | (u32::from(w[1] & 15) << 8);
                wave &= if acc >> 12 >= width { 0xFFF } else { 0 };
            }
            if c & 0x80 != 0 {
                let n = self.voices[v].noise;
                let pick = |from: u32, to: u32| ((n >> from) & 1) << to;
                wave &= pick(20, 11)
                    | pick(18, 10)
                    | pick(14, 9)
                    | pick(11, 8)
                    | pick(9, 7)
                    | pick(5, 6)
                    | pick(2, 5)
                    | pick(0, 4);
            }
            *s += (f64::from(wave) - 2047.5) / 2047.5;
        }
    }

    /// `n` cycles of a chip on which no voice listens to its neighbour: the same sums
    /// as [`step`](Self::step), voice by voice with the waveform decided once.
    fn stride(&mut self, n: u64, sum: &mut [f64; 3]) {
        for (v, s) in sum.iter_mut().enumerate() {
            let c = self.regs.control(v);
            let word = u32::from(self.regs.word(v));
            let w = &self.regs.0[7 * v + 2..];
            let width = u32::from(w[0]) | (u32::from(w[1] & 15) << 8);
            let acc = &mut self.voices[v].acc;
            let mut add = |shape: fn(u32, u32) -> u32| {
                let mut total = 0u32;
                for _ in 0..n {
                    *acc = (*acc + word) & 0xFF_FFFF;
                    total += shape(*acc, width);
                }
                total
            };
            let total = match c >> 4 {
                0 => {
                    *acc = ((u64::from(*acc) + n * u64::from(word)) & 0xFF_FFFF) as u32;
                    continue;
                }
                1 => add(|a, _| ((if a & 0x80_0000 != 0 { !a } else { a }) >> 11) & 0xFFF),
                2 => add(|a, _| a >> 12),
                4 => add(|a, w| if a >> 12 >= w { 0xFFF } else { 0 }),
                _ => unreachable!("only plain waveforms come here"),
            };
            *s = (f64::from(total) - 2047.5 * n as f64) / 2047.5;
        }
    }

    /// Render one sample at 48 kHz.
    ///
    /// Writes falling inside the sample must have been stored before the call, so
    /// timing is exact to one sample, 21 cycles.
    pub fn sample(&mut self) -> ChipSample {
        let mut halves = [[0.0; 3]; 2];
        // no test bit, ring or sync, and at most one of the three smooth waveforms
        let plain = (0..3).all(|v| {
            let c = self.regs.control(v);
            c & 0x0E == 0 && matches!(c >> 4, 0 | 1 | 2 | 4)
        });
        for h in &mut halves {
            self.half += 1;
            let to = (self.half as f64 * self.clock.hz() / (2.0 * RATE)) as u64;
            let n = to - self.cycle;
            if plain {
                self.stride(n, h);
            } else {
                for _ in 0..n {
                    self.step(h);
                }
            }
            self.cycle = to;
            for (v, s) in h.iter_mut().enumerate() {
                let (ad, sr) = (self.regs.0[7 * v + 5], self.regs.0[7 * v + 6]);
                let gate = self.regs.gate(v);
                let env = &mut self.voices[v].env;
                env.advance(n as u32, gate, ad, sr);
                *s *= env.level() / n as f64;
            }
        }
        // 1-3-3-1 over four averages: zeros where the 96 kHz stream would fold
        let mut voice = [0.0; 3];
        for (v, y) in voice.iter_mut().enumerate() {
            *y = 0.125 * (self.past[0][v] + 3.0 * self.past[1][v] + 3.0 * halves[0][v] + halves[1][v]);
        }
        self.past = halves;
        let route = self.regs.0[23];
        let mode = self.regs.0[24];
        let (mut dry, mut wet) = (0.0, 0.0);
        for (v, y) in voice.iter().enumerate() {
            if route & (1 << v) != 0 {
                wet += y;
            } else if v != 2 || mode & 0x80 == 0 {
                dry += y;
            }
        }
        let fc = 30.0 + 11_900.0 * self.regs.cutoff();
        let g = (core::f64::consts::PI * fc / RATE).tan();
        let k = 1.0 / (0.707 + 1.1 * f64::from(route >> 4) / 15.0);
        let high = (wet - (k + g) * self.svf[0] - self.svf[1]) / (1.0 + g * (g + k));
        let band = g * high + self.svf[0];
        let low = g * band + self.svf[1];
        self.svf = [g * high + band, g * band + low];
        for (bit, y) in [(0x10, low), (0x20, band), (0x40, high)] {
            if mode & bit != 0 {
                dry += y;
            }
        }
        ChipSample { voice, mix: dry * self.regs.volume() / 3.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observe::{partial, pitch};

    fn tone(clock: Clock, word: u16, control: u8) -> Vec<f64> {
        let mut c = Chip::new(clock);
        for (r, v) in
            [(0, word as u8), (1, (word >> 8) as u8), (2, 0), (3, 8), (4, control | 1), (5, 0), (6, 0xF0), (24, 15)]
        {
            c.regs.store(r, v);
        }
        (0..48_000).map(|_| c.sample().voice[0]).skip(4800).collect()
    }

    #[test]
    fn a_word_is_a_pitch_and_the_clock_matters() {
        for clock in [Clock::Pal, Clock::Ntsc] {
            let want = clock.pitch(7493);
            let got = pitch(&tone(clock, 7493, 0x20), want);
            assert!((got - want).abs() < 0.01, "{clock:?} {got} {want}");
        }
        assert!((Clock::Pal.pitch(7493) - 440.0).abs() < 0.05);
        assert!(Clock::Ntsc.pitch(7493) - Clock::Pal.pitch(7493) > 16.0);
    }

    #[test]
    fn waveforms_have_their_own_harmonics() {
        let hz = Clock::Pal.pitch(3746);
        let rel = |c: u8, k: f64| {
            let t = tone(Clock::Pal, 3746, c);
            partial(&t, hz * k).norm() / partial(&t, hz).norm()
        };
        assert!((rel(0x20, 2.0) - 0.5).abs() < 0.01); // saw 1/n
        assert!((rel(0x20, 5.0) - 0.2).abs() < 0.01);
        assert!(rel(0x10, 2.0) < 1e-3 && (rel(0x10, 3.0) - 1.0 / 9.0).abs() < 0.01); // triangle
        assert!(rel(0x40, 2.0) < 1e-2 && (rel(0x40, 3.0) - 1.0 / 3.0).abs() < 0.01); // square
    }

    #[test]
    fn envelope_times_are_the_documented_ones() {
        // attack 8 is 100 ms, decay and release three times the attack figure
        let mut e = Envelope::default();
        let mut ms = 0;
        while e.phase != Phase::Decay {
            e.advance(985, true, 0x80, 0x88);
            ms += 1;
        }
        assert!((95..=106).contains(&ms), "{ms}");
        for _ in 0..1000 {
            e.advance(985, true, 0x80, 0x88);
        }
        assert_eq!(e.level, 8 * 17);
        let mut fall = 0;
        while e.level > 0 {
            e.advance(985, false, 0x80, 0x88);
            fall += 1;
        }
        assert!((200..=330).contains(&fall), "{fall}");
    }

    #[test]
    fn the_short_way_is_the_long_way() {
        for c in [0x01, 0x11, 0x21, 0x41] {
            let mut a = Chip::new(Clock::Pal);
            for v in 0..3 {
                for (r, x) in [(0, 0x37), (1, 29 + 11 * v), (2, 0x80), (3, 5), (4, c)] {
                    a.regs.store(7 * v + r, x);
                }
            }
            let mut b = a.clone();
            for n in [10, 11, 10, 300] {
                let (mut x, mut y) = ([0.0; 3], [0.0; 3]);
                a.stride(n, &mut x);
                (0..n).for_each(|_| b.step(&mut y));
                for v in 0..3 {
                    assert!((x[v] - y[v]).abs() < 1e-9, "{c:#x}");
                    assert_eq!(a.voices[v].acc, b.voices[v].acc);
                }
            }
        }
    }

    #[test]
    fn sync_and_ring_need_their_neighbour() {
        let run = |c0: u8, other: u16| {
            let mut c = Chip::new(Clock::Pal);
            for (r, v) in [(1, 20), (4, c0), (6, 0xF0), (14, other as u8), (15, (other >> 8) as u8)] {
                c.regs.store(r, v);
            }
            (0..4800).map(|_| c.sample().voice[0]).collect::<Vec<_>>()
        };
        let off = |a: Vec<f64>, b: Vec<f64>| a.iter().zip(&b).fold(0.0f64, |m, (a, b)| m.max((a - b).abs()));
        assert!(off(run(0x21, 0), run(0x21, 7000)) < 1e-9); // plain: the neighbour is not heard
        assert!(off(run(0x23, 0), run(0x21, 0)) < 1e-9); // silent neighbour: sync does nothing
        assert!(off(run(0x23, 7000), run(0x21, 7000)) > 0.1);
        assert!(off(run(0x15, 7000), run(0x11, 7000)) > 0.1);
    }
}
