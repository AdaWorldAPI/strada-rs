//! Three who joined the band later: a harp, electric guitars and a choir.
//!
//! - [`Harp`]: 47 open strings on one soundboard. What one of them does to the board the others
//!   feel, so those that share partials with it begin to ring, as in a real one.
//! - [`Guitars`]: one guitar for each of the upper lines, doubled, and each through an
//!   amplifier of its own. Distortion adds sums and differences of everything that goes through it,
//!   so a chord through one amplifier is mud and the same chord through three is a choir of
//!   guitars. The loudspeaker shakes the string again, and the player's ear keeps that at the level
//!   where the tone stands for ever.
//! - [`Choir`]: three singers a line. A voice is a sum of partials with exact pitch, as loud as
//!   [`crate::mouths`] has measured them for that sound. A mouth is three numbers: how far the jaw
//!   is open, how pursed and how wide the lips are. They are the same three with which a face
//!   elsewhere moves its lips when it speaks, so a face can lead the choir, and the choir can move a
//!   face.

use crate::motion::Rng;
use crate::mouths::{self, SOUNDS};
use crate::{FRAME, RATE};
use core::f64::consts::TAU;

/// A millisecond, left and right.
pub type Block = [[f32; FRAME]; 2];

/// What a line of the page does in this millisecond.
#[derive(Clone, Copy, Debug, Default)]
pub struct Voice {
    /// MIDI key.
    pub key: f64,
    /// Whether the note is held.
    pub open: bool,
    /// Milliseconds since it began.
    pub age: f64,
    /// Share of its sound that is wanted, at the beginning and at the end of this millisecond.
    pub share: [f32; 2],
    /// Milliseconds until the next note begins on this line, if that is soon.
    pub soon: Option<f64>,
    /// Number of the syllable, and of the one that comes with the next note.
    pub word: [usize; 2],
}

fn hertz(key: f64) -> f64 {
    440.0 * 2f64.powf((key - 69.0) / 12.0)
}

/// How much of a way is gone in one sample if most of it takes `seconds`.
fn rate(seconds: f64) -> f32 {
    (1.0 - (-1.0 / (seconds * RATE)).exp()) as f32
}

/// A string as a loop of delay: a wave runs round it, and loses a little each time.
struct Loop {
    line: Box<[f32; Loop::LONG]>,
    at: usize,
    whole: usize,
    /// The part of a sample left over, as an all-pass, and its state.
    part: f32,
    state: f32,
    /// What is kept each time round, and how much of it is smoothed.
    keep: f32,
    soft: f32,
    last: f32,
}

impl Loop {
    const LONG: usize = 2048;

    fn new() -> Self {
        Loop {
            line: Box::new([0.0; Self::LONG]),
            at: 0,
            whole: 100,
            part: 0.0,
            state: 0.0,
            keep: 0.0,
            soft: 0.3,
            last: 0.0,
        }
    }

    /// Sound at `hz` and fall by 60 dB in `seconds`; `soft` from 0 to 0.5 takes the high ones sooner.
    fn tune(&mut self, hz: f64, seconds: f64, soft: f64) {
        // smoothing delays by `soft` samples, the all-pass by between 0.3 and 1.3
        let long = RATE / hz - soft;
        let whole = (long - 0.3).floor();
        let d = long - whole;
        (self.whole, self.part) = ((whole as usize).min(Self::LONG - 2), ((1.0 - d) / (1.0 + d)) as f32);
        self.keep = (-6.9078 / (hz * seconds)).exp() as f32;
        self.soft = soft as f32;
    }

    /// One sample: what arrives, and `x` goes in with it.
    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        // what is put next stands one further on
        let y = self.line[(self.at + 1).wrapping_sub(self.whole) & (Self::LONG - 1)];
        let z = self.part * (y - self.state) + self.last;
        // `last` is the sample before at the all-pass's entrance, `state` the one at its exit
        (self.last, self.state) = (y, z);
        z * self.keep + x
    }

    #[inline]
    fn put(&mut self, y: f32) {
        self.at = (self.at + 1) & (Self::LONG - 1);
        self.line[self.at] = y;
    }

    /// What ran round `back` samples ago.
    #[inline]
    fn ago(&self, back: usize) -> f32 {
        self.line[self.at.wrapping_sub(back) & (Self::LONG - 1)]
    }
}

/// How a string is set swinging. Two directions with a share each and a delay between them are a
/// point on a sphere, as with polarised light: at the north pole it swings straight up and down
/// against the board, at the south pole along it, and round the axis one direction lags behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    /// -1 all along the board, 1 all against it.
    pub height: f64,
    /// How far along the board lags behind, in turns of the fundamental, 0 to 1.
    pub turn: f64,
}

impl Default for Plane {
    fn default() -> Self {
        Plane { height: 0.3, turn: 0.0 }
    }
}

/// A string that swings in both directions. Against the board it moves much wood, is loud and soon
/// spent; along it, it moves little and lasts. As the board holds it less stiffly in one
/// direction, the two are not quite at the same pitch, so what is left of them beats.
struct Pair {
    both: [Loop; 2],
    /// Sample before, for the smoothing.
    smooth: [f32; 2],
    /// Logarithm of what each is still to gain, and the part of it for each time round.
    rest: [f64; 2],
    step: [f32; 2],
    /// Peak of each.
    loud: [f32; 2],
    hz: f64,
    plane: Plane,
    /// The pluck that is on its way in: samples done, samples in all, strength.
    pluck: [f32; 3],
    /// Samples by which the second direction lags.
    lag: f32,
    /// Milliseconds since the pluck.
    age: f64,
}

impl Pair {
    fn new() -> Self {
        Pair {
            both: [Loop::new(), Loop::new()],
            smooth: [0.0; 2],
            rest: [0.0; 2],
            step: [1.0; 2],
            loud: [0.0; 2],
            hz: 100.0,
            plane: Plane::default(),
            pluck: [1.0, 1.0, 0.0],
            lag: 0.0,
            age: 0.0,
        }
    }

    /// Hertz by which the direction along the board is higher.
    fn apart(hz: f64) -> f64 {
        0.25 + 0.0008 * hz
    }

    fn tune(&mut self, hz: f64, seconds: [f64; 2], soft: f64) {
        self.hz = hz;
        self.both[0].tune(hz, seconds[0], soft);
        self.both[1].tune(hz + Self::apart(hz), seconds[1], soft);
    }

    fn pick(&mut self, plane: Plane, long: f32, strength: f32) {
        (self.plane, self.pluck, self.age, self.rest) = (plane, [0.0, long, strength], 0.0, [0.0; 2]);
        self.lag = (plane.turn.rem_euclid(1.0) * RATE / self.hz) as f32;
    }

    /// What the pluck gives to each direction in this sample; `shape` from its place and length.
    #[inline]
    fn hand(&mut self, shape: impl Fn(f32, f32) -> f32) -> [f32; 2] {
        let [done, long, strength] = self.pluck;
        if done >= long + self.lag {
            return [0.0; 2];
        }
        self.pluck[0] += 1.0;
        let h = self.plane.height.clamp(-1.0, 1.0) as f32;
        let part = |at: f32, share: f32| {
            if (0.0..long).contains(&at) { strength * share.sqrt() * shape(at, long) } else { 0.0 }
        };
        [part(done, 0.5 + 0.5 * h), part(done - self.lag, 0.5 - 0.5 * h)]
    }

    fn busy(&self) -> bool {
        self.pluck[0] < self.pluck[1] + self.lag
    }

    /// Before each millisecond.
    fn tick(&mut self) {
        self.age += 1.0;
        for ((step, rest), loud) in self.step.iter_mut().zip(&mut self.rest).zip(&mut self.loud) {
            // most of it within some 30 ms, in steps nobody hears as a click
            let rounds = self.hz / 1000.0;
            let part = (*rest * 0.03 / rounds).clamp(-0.3, 0.3);
            *rest -= part * rounds;
            *step = part.exp() as f32;
            *loud *= 0.97;
        }
    }

    /// One sample of both directions.
    #[inline]
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        core::array::from_fn(|i| {
            let s = &mut self.both[i];
            let y = s.run(x[i]);
            let now = (y + s.soft * (self.smooth[i] - y)) * self.step[i];
            self.smooth[i] = y;
            let now = now.clamp(-4.0, 4.0);
            s.put(now);
            self.loud[i] = self.loud[i].max(now.abs());
            now
        })
    }

    /// Where on the sphere it is by now: the height from what is left of both, the turn from how
    /// far they have run apart.
    fn now(&self) -> Plane {
        let [a, b] = self.loud.map(|l| f64::from(l).powi(2));
        let turn = (self.plane.turn - Self::apart(self.hz) * self.age / 1000.0).rem_euclid(1.0);
        Plane { height: (a - b) / (a + b).max(1e-30), turn }
    }

    /// Leave one direction with all there is. Which, is a draw; the odds are their energies.
    fn decide(&mut self, draw: f64) {
        let p = 0.5 + 0.5 * self.now().height;
        let first = draw < p;
        let gain = |kept: bool, p: f64| if kept { -0.5 * p.max(1e-3).ln() } else { -9.0 };
        self.rest = [gain(first, p), gain(!first, 1.0 - p)];
        self.pluck = [1.0, 1.0, 0.0];
        self.lag = 0.0;
    }
}

/// A resonance: two poles and zeros at either end.
#[derive(Clone, Copy, Default)]
struct Band {
    b: f32,
    a: [f32; 2],
    s: [f32; 2],
}

impl Band {
    fn new(hz: f64, q: f64, gain: f64) -> Self {
        let w = TAU * hz / RATE;
        let al = w.sin() / (2.0 * q);
        let n = 1.0 + al;
        Band { b: (gain * al / n) as f32, a: [(-2.0 * w.cos() / n) as f32, ((1.0 - al) / n) as f32], s: [0.0; 2] }
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b * x + self.s[0];
        self.s = [self.s[1] - self.a[0] * y, -self.b * x - self.a[1] * y];
        y
    }
}

// ---- harp

/// Steps of the strings above C.
const SCALE: [f64; 7] = [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0];

struct Gut {
    string: Pair,
    /// Milliseconds until the finger lets go.
    wait: u32,
    next: f32,
    place: usize,
    age: f64,
    damped: bool,
    loud: f32,
}

/// A concert harp.
pub struct Harp {
    strings: Vec<Gut>,
    board: [Band; 6],
    /// How the board moved in the millisecond before.
    felt: [f32; FRAME],
    /// Semitones the pedals add to each of the seven names.
    pedals: [f64; 7],
    plane: Plane,
    /// The string plucked last.
    latest: usize,
}

impl Harp {
    /// Strings of a concert harp, from the C below the bass staff's ledger lines to G7.
    pub const STRINGS: usize = 47;
    /// How much is heard of what swings along the board, and how much of it the board feels.
    const ALONG: f32 = 0.4;
    const GIVES: f32 = 0.1;

    /// A harp in C.
    pub fn new() -> Self {
        let mut harp = Harp {
            strings: (0..Self::STRINGS)
                .map(|_| Gut { string: Pair::new(), wait: 0, next: 0.0, place: 1, age: 1e9, damped: false, loud: 0.0 })
                .collect(),
            board: [
                Band::new(105.0, 5.0, 0.7),
                Band::new(178.0, 7.0, 0.9),
                Band::new(265.0, 8.0, 0.8),
                Band::new(410.0, 7.0, 0.7),
                Band::new(690.0, 5.0, 0.6),
                Band::new(1250.0, 3.0, 0.5),
            ],
            felt: [0.0; FRAME],
            pedals: [0.0; 7],
            plane: Plane::default(),
            latest: 0,
        };
        (0..Self::STRINGS).for_each(|i| harp.tighten(i, harp.key(i)));
        harp
    }

    /// The key string `i` sounds with the pedals as they stand.
    fn key(&self, i: usize) -> f64 {
        24.0 + 12.0 * (i / 7) as f64 + SCALE[i % 7] + self.pedals[i % 7]
    }

    fn tighten(&mut self, i: usize, key: f64) {
        let hz = hertz(key);
        let g = &mut self.strings[i];
        // the long ones are wound and ring for many seconds, the short ones are soon gone
        let long = 11.0 * (55.0 / hz).powf(0.5);
        g.string.tune(hz, [0.5 * long, 1.7 * long], (0.06 + 0.10 * (hz / 500.0).min(2.0)).min(0.30));
        // near the middle, where it sounds round
        g.place = ((RATE / hz) * (0.42 - 0.10 * (hz / 2000.0).min(1.0))) as usize;
    }

    /// Set the pedals so that the open strings are these seven tones above C.
    pub fn pedals(&mut self, home: usize, minor: bool) {
        const MAJOR: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
        const MINOR: [usize; 7] = [0, 2, 3, 5, 7, 8, 11];
        let tones = if minor { MINOR } else { MAJOR }.map(|s| (s + home) % 12);
        let mut to = [0.0; 7];
        for (name, p) in to.iter_mut().enumerate() {
            // every name is flat, natural or sharp; the nearest tone of the scale is its own
            let own = SCALE[name] as usize;
            *p = [0i32, -1, 1]
                .into_iter()
                .find(|d| tones.contains(&((own as i32 + d).rem_euclid(12) as usize)))
                .map_or(0.0, f64::from);
        }
        if to != self.pedals {
            self.pedals = to;
            for i in 0..Self::STRINGS {
                // a string that rings is left alone: nobody wants to hear the pedal
                if self.strings[i].loud < 1e-4 {
                    self.tighten(i, self.key(i));
                }
            }
        }
    }

    /// The string for a key, and how many there are below it.
    fn string(&self, key: f64) -> usize {
        let up = (key - 24.0).max(0.0);
        let near = (0..Self::STRINGS).min_by(|a, b| {
            let off = |i: usize| (self.key(i) - 24.0 - up).abs();
            off(*a).total_cmp(&off(*b))
        });
        near.unwrap_or(0)
    }

    /// Pluck `key` after `wait` milliseconds.
    pub fn pluck(&mut self, key: f64, strength: f64, wait: u32) {
        let i = self.string(key);
        self.tighten(i, key);
        self.release(i, strength, wait);
    }

    /// Pluck string `i` as it stands.
    pub fn brush(&mut self, i: usize, strength: f64) {
        if i < Self::STRINGS {
            self.tighten(i, self.key(i));
            self.release(i, strength, 0);
        }
    }

    fn release(&mut self, i: usize, strength: f64, wait: u32) {
        let g = &mut self.strings[i];
        (g.wait, g.next, g.age, g.damped) = (wait, strength as f32, -f64::from(wait), false);
        self.latest = i;
    }

    /// Lay the hands on the strings.
    pub fn hush(&mut self) {
        for g in &mut self.strings {
            g.string.both.iter_mut().for_each(|s| s.keep *= 0.985);
            g.damped = true;
        }
    }

    /// How the strings are plucked from now on.
    pub fn plane(&mut self, plane: Plane) {
        self.plane = plane;
    }

    /// Where on the sphere the string plucked last is by now.
    pub fn now(&self) -> Plane {
        self.strings[self.latest].string.now()
    }

    /// Every string that rings goes on in one direction only, see [`Plane`].
    pub fn decide(&mut self, rng: &mut Rng) {
        self.strings.iter_mut().filter(|g| g.loud > 1e-5).for_each(|g| g.string.decide(rng.uniform()));
    }

    /// Whether nothing is to be heard of it.
    pub fn silent(&self) -> bool {
        self.strings.iter().all(|g| g.loud < 1e-5 && g.next == 0.0 && !g.string.busy())
    }

    /// Add a millisecond to `out`. `share` is how much of a note is wanted so long after it began.
    pub fn play(&mut self, level: [f32; 2], share: impl Fn(f64) -> f32, out: &mut Block) {
        let mut felt = [0.0f32; FRAME];
        let moves = self.felt.iter().any(|y| y.abs() > 1e-5);
        for (i, g) in self.strings.iter_mut().enumerate() {
            if g.next > 0.0 {
                if g.wait > 0 {
                    g.wait -= 1;
                } else {
                    // the finger leaves over a few tenths of a millisecond, slower on thick strings
                    let long = 10.0 + 60.0 / (1.0 + i as f32 / 6.0);
                    g.string.pick(self.plane, long, g.next);
                    g.next = 0.0;
                }
            }
            g.age += 1.0;
            let part = [share(g.age.max(0.0)), share(g.age.max(0.0) + 1.0)];
            // low strings stand away from the player, on the left of who listens
            let at = (i as f32 / Self::STRINGS as f32 - 0.5) * 0.9;
            let sides = [1.0 - at.max(0.0), 1.0 + at.min(0.0)];
            let mut peak = 0.0f32;
            let quiet = g.loud < 1e-6 && !g.string.busy() && !moves;
            if quiet {
                continue;
            }
            // never more than a part of what the string loses itself, so that it cannot grow
            let shy = 0.16 * (1.0 - g.string.both[0].keep);
            g.string.tick();
            for (k, (felt, board)) in felt.iter_mut().zip(&self.felt).enumerate() {
                // pulled aside and let go
                let [up, along] =
                    g.string.hand(|done, long| 3.9 * (TAU as f32 * (done + 0.5) / long).sin() / long.sqrt());
                let y = g.string.run([up + shy * board, along]);
                // a pluck at a place has no partials that stand still there
                let [up, along] = core::array::from_fn(|i| y[i] - 0.9 * g.string.both[i].ago(g.place));
                let heard = up + Self::ALONG * along;
                peak = peak.max(y[0].abs()).max(y[1].abs());
                *felt += y[0] + Self::GIVES * y[1];
                let u = k as f32 / FRAME as f32;
                let gain = (level[0] + u * (level[1] - level[0])) * (part[0] + u * (part[1] - part[0]));
                out[0][k] += 0.55 * gain * sides[0] * heard;
                out[1][k] += 0.55 * gain * sides[1] * heard;
            }
            g.loud = peak.max(g.loud * 0.97);
        }
        for (k, (x, moved)) in felt.iter().zip(&mut self.felt).enumerate() {
            let mut y = 0.0;
            for b in &mut self.board {
                y += b.run(*x);
            }
            *moved = y;
            let u = k as f32 / FRAME as f32;
            let gain = 0.16 * (level[0] + u * (level[1] - level[0]));
            out[0][k] += gain * y;
            out[1][k] += gain * y;
        }
    }
}

impl Default for Harp {
    fn default() -> Self {
        Self::new()
    }
}

// ---- guitars

/// `ln(cosh(x))`, which bends like the softest of valves when it is differentiated.
fn bent(x: f32) -> f32 {
    let a = x.abs();
    a + (-2.0 * a).exp().ln_1p() - core::f32::consts::LN_2
}

struct Guitar {
    string: Pair,
    hz: f64,
    line: usize,
    cents: f64,
    at: f32,
    /// States of treble booster, valves and cabinet.
    thin: [f32; 2],
    was: f32,
    sag: f32,
    box_: [Band; 3],
    dull: [f32; 4],
    low: f32,
    /// What the loudspeaker gives back to the string each time round.
    back: f32,
    loud: f32,
    gate: f32,
}

/// Electric guitars, each through an amplifier of its own.
pub struct Guitars {
    all: Vec<Guitar>,
    plane: Plane,
}

impl Guitars {
    /// Lines they play.
    pub const LINES: usize = 3;

    /// Six of them: every line is played twice, never quite the same.
    pub fn new() -> Self {
        let one = |line: usize, cents: f64, at: f32| Guitar {
            string: Pair::new(),
            hz: 220.0,
            line,
            cents,
            at,
            thin: [0.0; 2],
            was: 0.0,
            sag: 0.0,
            // a closed speaker, and the nose of a treble booster
            box_: [Band::new(1150.0, 1.1, 1.0), Band::new(2600.0, 1.6, 0.9), Band::new(210.0, 1.2, 0.5)],
            dull: [0.0; 4],
            low: 0.0,
            back: 0.0,
            loud: 0.0,
            gate: 0.0,
        };
        Guitars {
            all: vec![
                one(0, -3.0, -0.25),
                one(0, 4.0, 0.25),
                one(1, 5.0, -0.85),
                one(1, -4.0, -0.55),
                one(2, -5.0, 0.85),
                one(2, 3.0, 0.55),
            ],
            plane: Plane::default(),
        }
    }

    /// How much of what swings along the coils they take up.
    const ALONG: f32 = 0.35;

    /// How the strings are picked from now on.
    pub fn plane(&mut self, plane: Plane) {
        self.plane = plane;
    }

    /// Where on the sphere the first string is by now.
    pub fn now(&self) -> Plane {
        self.all[0].string.now()
    }

    /// Every string that sounds goes on in one direction only, see [`Plane`].
    pub fn decide(&mut self, rng: &mut Rng) {
        // one that is silent has nothing to settle, and its next note shall be whole
        self.all.iter_mut().filter(|g| g.gate > 1e-4).for_each(|g| g.string.decide(rng.uniform()));
    }

    /// Whether nothing is to be heard of them.
    pub fn silent(&self) -> bool {
        self.all.iter().all(|g| g.gate < 1e-4)
    }

    /// Add a millisecond to `out`.
    pub fn play(&mut self, voices: &[Voice], level: [f32; 2], rng: &mut Rng, out: &mut Block) {
        for g in &mut self.all {
            let Some(v) = voices.get(g.line) else { continue };
            if v.open && v.age == 0.0 {
                // a coin, not a soft pick
                let hard = 0.8 + 0.3 * rng.uniform();
                g.string.hz = hertz(v.key);
                g.string.pick(self.plane, 14.0 + 6.0 * rng.uniform() as f32, hard as f32);
            }
            if !v.open && g.gate < 1e-5 {
                continue;
            }
            // the left hand sings: late, and wider the longer the tone stands
            let t = v.age / 1000.0;
            let sway = ((t - 0.25) / 0.5).clamp(0.0, 1.0) * (TAU * 5.4 * t + f64::from(g.at)).sin();
            if v.open {
                let hz = hertz(v.key.clamp(40.0, 88.0)) * 2f64.powf((g.cents + 22.0 * sway) / 1200.0);
                // a finger slides into the next tone in a few milliseconds
                g.hz += 0.35 * (hz - g.hz);
            }
            g.string.tune(g.hz, if v.open { [5.0, 14.0] } else { [0.12; 2] }, 0.16);
            g.string.tick();
            let pickup = ((RATE / g.hz) * 0.13) as usize + 1;
            // who wants a tone to stand for ever goes where the loudspeaker pushes the string in
            // time with itself, and the ear says how near
            let want = if v.open { 0.34 } else { 0.0 };
            g.back = (g.back + 0.00025 * (want - g.loud)).clamp(0.0, 0.03);
            // it pushes across the coils, and that is the direction they hear best
            g.string.both[0].keep *= 1.0 + g.back;
            let open = f32::from(u8::from(v.open));
            let sides = [0.5 - 0.5 * g.at, 0.5 + 0.5 * g.at];
            let mut peak = 0.0f32;
            for k in 0..FRAME {
                let x = g.string.hand(|done, long| (0.5 - done / long) * 6.0 / long);
                let y = g.string.run(x);
                peak = peak.max(y[0].abs());
                let [across, along] = core::array::from_fn(|i| y[i] - g.string.both[i].ago(pickup));
                let coil = across + Self::ALONG * along;
                // thin it before the valves, or the low partials bury the rest
                g.thin[0] += 0.055 * (coil - g.thin[0]);
                let bright = coil - 0.40 * g.thin[0];
                // a loud tone pulls the supply down, and the valves lean to one side
                g.sag += 0.0008 * (bright.abs() - g.sag);
                let drive = 15.0 * bright / (1.0 + 1.5 * g.sag) + 0.25;
                // mean of the curve between two samples: what would fold down mostly does not arise
                let step = drive - g.was;
                let valve =
                    if step.abs() > 1e-3 { (bent(drive) - bent(g.was)) / step } else { (0.5 * (drive + g.was)).tanh() };
                g.was = drive;
                let mut y = 0.0;
                for b in &mut g.box_ {
                    y += b.run(valve);
                }
                y += 0.75 * valve;
                for d in &mut g.dull {
                    *d += 0.46 * (y - *d);
                    y = *d;
                }
                g.low += 0.011 * (y - g.low);
                let y = y - g.low;
                g.gate += 0.0015 * (open - g.gate);
                let u = k as f32 / FRAME as f32;
                let gain = (level[0] + u * (level[1] - level[0])) * (v.share[0] + u * (v.share[1] - v.share[0]));
                out[0][k] += 0.20 * gain * g.gate * sides[0] * y;
                out[1][k] += 0.20 * gain * g.gate * sides[1] * y;
            }
            g.loud += 0.05 * (peak - g.loud);
        }
    }
}

impl Default for Guitars {
    fn default() -> Self {
        Self::new()
    }
}

// ---- choir

/// How far the jaw is open, how pursed and how wide the lips are, each 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouth {
    /// Open for "a".
    pub jaw: f64,
    /// Round for "u" and "o".
    pub pursed: f64,
    /// Wide for "i" and "e".
    pub wide: f64,
}

/// How much of each of [`SOUNDS`] is in a mouth.
pub type Shares = [f32; SOUNDS.len()];

const fn only(sound: usize) -> Shares {
    let mut s = [0.0; SOUNDS.len()];
    s[sound] = 1.0;
    s
}

impl Mouth {
    /// The vowels this mouth is near to. Corners of the map are the clear ones.
    pub fn shares(self) -> Shares {
        // a, e, i, o, u, ö, ü, schwa
        const PLACE: [[f64; 3]; 8] = [
            [1.0, 0.0, 0.1],
            [0.45, 0.0, 0.8],
            [0.05, 0.0, 1.0],
            [0.5, 0.75, 0.0],
            [0.05, 1.0, 0.0],
            [0.45, 0.8, 0.6],
            [0.05, 1.0, 0.8],
            [0.45, 0.25, 0.15],
        ];
        let mut s = [0.0; SOUNDS.len()];
        for (s, p) in s.iter_mut().zip(PLACE) {
            let far = (self.jaw - p[0]).powi(2) + (self.pursed - p[1]).powi(2) + (self.wide - p[2]).powi(2);
            *s = (1.0 / (far + 0.01).powi(3)) as f32;
        }
        let all: f32 = s.iter().sum();
        s.map(|x| x / all)
    }
}

/// Syllables without a meaning: with which sound they begin, if with any, and what is held.
const WORDS: [(Option<usize>, usize); 8] =
    [(None, 0), (Some(10), 0), (Some(9), 3), (Some(8), 2), (Some(10), 4), (Some(8), 1), (Some(10), 5), (Some(9), 0)];

const LANES: usize = 8;

/// Eight partials that turn.
#[derive(Clone, Copy)]
struct Eight {
    re: [f32; LANES],
    im: [f32; LANES],
    cos: [f32; LANES],
    sin: [f32; LANES],
    amp: [f32; LANES],
    goal: [f32; LANES],
}

struct Singer {
    line: usize,
    partials: [Eight; Singer::EIGHTS],
    /// How many of them are needed.
    used: usize,
    cents: f64,
    /// Which of the nine measured voices it has, and what it makes of every sound at the places of
    /// [`mouths::AT`].
    who: usize,
    shares: Shares,
    /// How fast and how far the voice sways, and where it is in that.
    sway: [f64; 3],
    at: f32,
    late: f64,
    /// Key the voice is at, on its way to the next.
    key: f64,
    drift: f64,
    gate: f64,
    breath: [f32; 3],
}

impl Singer {
    const EIGHTS: usize = 5;
}

/// A choir, three singers to a line.
pub struct Choir {
    singers: Vec<Singer>,
    /// The mouth all of them make, on its way to the one that is asked for.
    mouth: Mouth,
    /// How loud the first singer is, whose lips others can follow.
    first: f64,
    tick: u32,
    noise: u32,
}

impl Choir {
    /// Lines they sing.
    pub const LINES: usize = 8;
    const EACH: usize = 3;

    /// A choir that has not begun yet.
    pub fn new(rng: &mut Rng) -> Self {
        let singers = (0..Self::LINES * Self::EACH)
            .map(|i| {
                let (line, n) = (i / Self::EACH, i % Self::EACH);
                let mut partials =
                    [Eight { re: [1.0; 8], im: [0.0; 8], cos: [1.0; 8], sin: [0.0; 8], amp: [0.0; 8], goal: [0.0; 8] };
                        Singer::EIGHTS];
                // nobody begins where the neighbour does
                for p in partials.iter_mut().flat_map(|p| p.re.iter_mut().zip(&mut p.im)) {
                    let (s, c) = (TAU * rng.uniform()).sin_cos();
                    (*p.0, *p.1) = (c as f32, s as f32);
                }
                Singer {
                    line,
                    partials,
                    used: 1,
                    cents: [-7.0, 1.0, 8.0][n] + 3.0 * (rng.uniform() - 0.5),
                    sway: [4.9 + 1.1 * rng.uniform(), 16.0 + 14.0 * rng.uniform(), rng.uniform()],
                    at: (line as f32 / 7.0 * 1.5 - 0.75) * if line % 2 == 0 { -1.0 } else { 1.0 }
                        + 0.2 * (n as f32 - 1.0),
                    who: 0,
                    shares: only(7),
                    late: 4.0 + 26.0 * rng.uniform(),
                    key: 0.0,
                    drift: 0.0,
                    gate: 0.0,
                    breath: [0.0; 3],
                }
            })
            .collect();
        Choir { singers, mouth: Mouth::default(), first: 0.0, tick: 0, noise: 0x1234_5678 }
    }

    /// The lips of the first singer now.
    pub fn mouth(&self) -> Mouth {
        self.mouth
    }

    /// Whether nothing is to be heard of them.
    pub fn silent(&self) -> bool {
        self.singers.iter().all(|s| s.gate < 1e-4)
    }

    /// Level in dB of a partial at `hz`. The table is of speech, and singing is brighter: more of
    /// the high ones, and a hump near 2900 Hz that carries over an orchestra.
    fn colour(hz: f64, who: usize, shares: &Shares) -> f64 {
        let spoken: f32 = (shares.iter().enumerate())
            .filter(|(_, s)| **s > 0.01)
            .map(|(k, s)| s * (mouths::level(who, k, hz as f32) - [0.0, 7.0][usize::from((8..=9).contains(&k))]))
            .sum();
        let hump = if who < 4 { 7.0 } else { 11.0 };
        f64::from(spoken) + 5.0 * (hz.max(500.0) / 500.0).log2() + hump * (-((hz - 2900.0) / 650.0).powi(2)).exp()
    }

    /// Add a millisecond to `out`. With a `mouth` all hold that vowel; without one they sing
    /// syllables. `loud` is how loud it is meant, 0 to 1.
    pub fn sing(&mut self, voices: &[Voice], mouth: Option<Mouth>, loud: f64, level: [f32; 2], out: &mut Block) {
        self.tick = self.tick.wrapping_add(1);
        let led = mouth.map(Mouth::shares);
        for (i, s) in self.singers.iter_mut().enumerate() {
            let Some(v) = voices.get(s.line) else { continue };
            // a consonant comes before the beat, so that the vowel is on it
            let ahead = v.soon.filter(|ms| *ms < 90.0 - s.late);
            let sings = (v.open && v.age >= s.late) || ahead.is_some();
            if !sings && s.gate < 1e-4 {
                continue;
            }
            if s.gate < 1e-3 || (v.age == 0.0 && (v.key - s.key).abs() > 9.0) {
                let pair = [0, 0, 1][i % Self::EACH];
                s.who = match v.key {
                    k if k > 64.5 => pair,
                    k if k > 57.5 => 2 + pair,
                    k if k > 49.5 => 4 + pair,
                    _ => 6 + i % Self::EACH,
                };
            }
            if s.gate < 1e-3 {
                s.key = v.key;
            }
            let (starts, holds) = WORDS[v.word[usize::from(ahead.is_some())] % WORDS.len()];
            let goal = match (ahead.is_some(), starts) {
                (true, Some(c)) => only(c),
                _ if led.is_some() => led.unwrap_or_default(),
                // very softly they only hum
                _ if loud < 0.12 => only(8),
                _ => only(holds),
            };
            s.shares.iter_mut().zip(goal).for_each(|(s, g)| *s += (g - *s) / 22.0);
            let full = if ahead.is_some() { 0.55 } else { 1.0 };
            s.gate += (full * f64::from(u8::from(sings)) - s.gate) / if sings { 40.0 } else { 65.0 };
            if v.open && ahead.is_none() {
                s.key += (v.key - s.key) / 22.0;
            }
            if (self.tick as usize + i).is_multiple_of(4) {
                s.sway[2] = (s.sway[2] + 0.004 * s.sway[0]).fract();
                // no two vibratos agree, and no voice is ever quite still
                s.drift += 0.02 * ((i as f64 * 1.7 + f64::from(self.tick) * 0.0013).sin() * 5.0 - s.drift);
                let long = ((v.age - 200.0) / 500.0).clamp(0.0, 1.0);
                let cents = s.cents + s.drift + long * s.sway[1] * (TAU * s.sway[2]).sin();
                let hz = hertz(s.key) * 2f64.powf(cents / 1200.0);
                s.used = ((7000.0 / hz / 8.0).ceil() as usize).clamp(1, Singer::EIGHTS);
                let mut whole = 0.0;
                let mut strength = [[0.0f64; LANES]; Singer::EIGHTS];
                for (e, row) in strength.iter_mut().enumerate().take(s.used) {
                    for (k, a) in row.iter_mut().enumerate() {
                        let f = hz * (8 * e + k + 1) as f64;
                        if f < 7600.0 {
                            *a = 10f64.powf(Self::colour(f, s.who, &s.shares) / 20.0);
                        }
                        whole += *a * *a;
                    }
                }
                // lips that are closed let less out
                let shut = f64::from(s.shares[8] + s.shares[9]);
                let level = s.gate * (1.0 - 0.45 * shut) / whole.sqrt().max(1e-9);
                for (e, p) in s.partials.iter_mut().enumerate() {
                    for k in 0..LANES {
                        let (sn, c) = (TAU * hz * (8 * e + k + 1) as f64 / RATE).sin_cos();
                        (p.cos[k], p.sin[k]) = (c as f32, sn as f32);
                        let long = p.re[k].hypot(p.im[k]).max(1e-9);
                        (p.re[k], p.im[k]) = (p.re[k] / long, p.im[k] / long);
                        p.goal[k] = (level * strength[e][k]) as f32;
                    }
                }
            }
            let sides = [0.5 - 0.42 * s.at, 0.5 + 0.42 * s.at];
            let fast = rate(0.004);
            let air = 0.010 * s.gate as f32;
            for k in 0..FRAME {
                let mut y = 0.0;
                for p in &mut s.partials[..s.used] {
                    for n in 0..LANES {
                        p.amp[n] += fast * (p.goal[n] - p.amp[n]);
                        let re = p.re[n] * p.cos[n] - p.im[n] * p.sin[n];
                        p.im[n] = p.re[n] * p.sin[n] + p.im[n] * p.cos[n];
                        p.re[n] = re;
                    }
                    for n in 0..LANES {
                        y += p.amp[n] * p.im[n];
                    }
                }
                self.noise ^= self.noise << 13;
                self.noise ^= self.noise >> 17;
                self.noise ^= self.noise << 5;
                let n = self.noise as i32 as f32 / 2_147_483_648.0;
                s.breath[0] += 0.35 * (n - s.breath[0]);
                s.breath[1] += 0.12 * (s.breath[0] - s.breath[1]);
                y += air * (s.breath[0] - s.breath[1]);
                let u = k as f32 / FRAME as f32;
                let gain = (level[0] + u * (level[1] - level[0])) * (v.share[0] + u * (v.share[1] - v.share[0]));
                out[0][k] += 0.13 * gain * sides[0] * y;
                out[1][k] += 0.13 * gain * sides[1] * y;
            }
        }
        let first = &self.singers[0];
        self.first = first.gate;
        let lips = mouths::lips(&first.shares, first.gate as f32).map(f64::from);
        self.mouth = match mouth {
            // who leads sees what was asked for
            Some(m) if first.gate > 0.1 => m,
            _ => Mouth { jaw: lips[0], pursed: lips[1], wide: lips[2] },
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observe::{partial, rms};

    fn mono(b: &Block) -> impl Iterator<Item = f64> {
        b[0].iter().zip(&b[1]).map(|(l, r)| f64::from(l + r))
    }

    /// Share of the strongest of many near frequencies, in cents from `hz`.
    fn off(x: &[f64], hz: f64) -> f64 {
        let at = |c: f64| partial(x, hz * 2f64.powf(c / 1200.0)).norm();
        (-40..=40).map(f64::from).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap()
    }

    #[test]
    fn a_harp_is_in_tune_rings_along_and_falls_silent() {
        let mut h = Harp::new();
        let play = |h: &mut Harp, ms: usize| -> Vec<f64> {
            (0..ms)
                .flat_map(|_| {
                    let mut b = [[0.0; FRAME]; 2];
                    h.play([1.0; 2], |_| 1.0, &mut b);
                    mono(&b).collect::<Vec<_>>()
                })
                .collect()
        };
        h.pluck(57.0, 1.0, 0);
        let x = play(&mut h, 1_000);
        assert!(off(&x[4_800..], 220.0).abs() < 4.0, "{}", off(&x[4_800..], 220.0));
        // nobody touched the A above, whose partials are among its own; the B flat stays nearly still
        let ring = |h: &Harp, key: f64| h.strings[h.string(key)].loud;
        assert!(
            ring(&h, 69.0) > 1e-4 && ring(&h, 69.0) > 4.0 * ring(&h, 71.0),
            "{} {}",
            ring(&h, 69.0),
            ring(&h, 71.0)
        );
        // all at once, and it must not grow
        (0..Harp::STRINGS).for_each(|i| h.brush(i, 1.0));
        let first = rms(&play(&mut h, 500));
        play(&mut h, 4_000);
        let later = rms(&play(&mut h, 500));
        assert!(later < 0.5 * first, "{first} {later}");
    }

    /// Loudness of a harp string plucked like this, in dB, every 100 ms.
    fn fall(h: &mut Harp, ms: usize) -> Vec<f64> {
        let mut x = Vec::new();
        for _ in 0..ms {
            let mut b = [[0.0; FRAME]; 2];
            h.play([1.0; 2], |_| 1.0, &mut b);
            x.extend(mono(&b));
        }
        x.chunks(4_800).map(|c| 20.0 * rms(c).log10()).collect()
    }

    #[test]
    fn a_string_falls_quickly_first_and_then_lingers() {
        let slopes = |height: f64| {
            let mut h = Harp::new();
            h.plane(Plane { height, turn: 0.0 });
            h.pluck(69.0, 1.0, 0);
            let x = fall(&mut h, 8_000);
            // dB a second, early and late, and what is left in the end
            [x[2] - x[12], (x[40] - x[75]) / 3.5, x[75] - x[2]]
        };
        let [early, late, left] = slopes(0.3);
        assert!(early > 1.8 * late, "{early} {late}");
        // against the board alone nothing remains but the strings that ring along
        let [_, _, alone] = slopes(1.0);
        assert!(left > alone + 20.0, "{left} {alone}");
    }

    #[test]
    fn a_string_that_has_to_decide_keeps_one_direction() {
        let all = |h: &Harp| h.strings[h.latest].string.loud.iter().map(|l| l * l).sum::<f32>();
        // what is left of a string 300 ms later, and where it is then
        let later = |height: f64, rng: Option<&mut Rng>| {
            let mut h = Harp::new();
            h.plane(Plane { height, turn: 0.25 });
            h.pluck(69.0, 1.0, 0);
            fall(&mut h, 100);
            let before = all(&h);
            if let Some(rng) = rng {
                h.decide(rng);
            }
            fall(&mut h, 300);
            (all(&h) / before, h.now().height)
        };
        // time takes its part also of one that swung in this direction alone
        let time = [later(1.0, None).0, later(-1.0, None).0];
        let mut rng = Rng::new(5);
        let mut kept = [0usize; 2];
        for _ in 0..60 {
            let (left, height) = later(0.5, Some(&mut rng));
            let which = usize::from(height < 0.0);
            assert!(height.abs() > 0.99, "{height}");
            assert!((0.6..1.7).contains(&(left / time[which])), "{which} {left} {time:?}");
            kept[which] += 1;
        }
        // three to one is what the heights say, a little less after a tenth of a second
        assert!(kept[1] > 6 && kept[0] > 32, "{kept:?}");
    }

    #[test]
    fn a_pluck_that_lags_is_waited_for() {
        let mut h = Harp::new();
        h.plane(Plane { height: -1.0, turn: 0.5 });
        h.pluck(33.0, 1.0, 0);
        // as the band does: who is silent is not played
        let mut heard = 0.0f32;
        for _ in 0..200 {
            let mut b = [[0.0; FRAME]; 2];
            if !h.silent() {
                h.play([1.0; 2], |_| 1.0, &mut b);
            }
            heard = b[0].iter().fold(heard, |m, x| m.max(x.abs()));
        }
        assert!(heard > 0.01, "{heard}");
    }

    #[test]
    fn a_guitar_that_was_silent_has_nothing_to_settle() {
        let play = |decide: bool| {
            let (mut g, mut rng) = (Guitars::new(), Rng::new(1));
            if decide {
                g.decide(&mut Rng::new(2));
            }
            let mut b = [[0.0; FRAME]; 2];
            (0..100).for_each(|ms| g.play(&[voice(57.0, f64::from(ms))], [1.0; 2], &mut rng, &mut b));
            b
        };
        assert_eq!(play(true), play(false));
    }

    #[test]
    fn pedals_make_the_open_strings_the_key() {
        let mut h = Harp::new();
        for (home, minor) in (0..12).flat_map(|k| [(k, false), (k, true)]) {
            h.pedals(home, minor);
            let scale = if minor { [0, 2, 3, 5, 7, 8, 11] } else { [0, 2, 4, 5, 7, 9, 11] };
            let mine = (0..7).filter(|i| scale.contains(&((h.key(*i) as usize + 12 - home) % 12))).count();
            assert!(mine >= 6, "{home} {minor} {mine}");
        }
    }

    fn voice(key: f64, age: f64) -> Voice {
        Voice { key, open: true, age, share: [1.0; 2], ..Voice::default() }
    }

    #[test]
    fn a_guitar_stands_for_as_long_as_it_is_asked_to() {
        let (mut g, mut rng) = (Guitars::new(), Rng::new(1));
        let mut x = Vec::new();
        for ms in 0..6_000 {
            let mut b = [[0.0; FRAME]; 2];
            g.play(&[voice(69.0, f64::from(ms))], [1.0; 2], &mut rng, &mut b);
            x.extend(mono(&b));
        }
        let level = |s: usize| rms(&x[s * 48_000..][..24_000]);
        assert!(level(5) > 0.7 * level(1) && level(5) < 1.4 * level(1), "{} {}", level(1), level(5));
        // the finger sways, so it is measured before it begins to
        assert!(off(&x[2_400..12_000], 440.0).abs() < 15.0);
        for _ in 0..1_500 {
            g.play(&[Voice { open: false, ..voice(69.0, 7e3) }], [1.0; 2], &mut rng, &mut [[0.0; FRAME]; 2]);
        }
        assert!(g.silent());
    }

    #[test]
    fn a_mouth_is_heard_as_its_vowel() {
        let sing = |mouth: Mouth| -> Vec<f64> {
            let mut c = Choir::new(&mut Rng::new(2));
            let mut x = Vec::new();
            for ms in 0..1_500 {
                let mut b = [[0.0; FRAME]; 2];
                c.sing(&[voice(45.0, f64::from(ms))], Some(mouth), 1.0, [1.0; 2], &mut b);
                x.extend(mono(&b));
            }
            x.split_off(36_000)
        };
        // power between two frequencies, over the partials of an A at 110 Hz
        let power = |x: &[f64], from: f64, to: f64| -> f64 {
            (1..60)
                .map(|n| 110.0 * f64::from(n))
                .filter(|f| (from..to).contains(f))
                .flat_map(|f| (-4..=4).map(move |c| f * (1.0 + 0.0025 * f64::from(c))))
                .map(|f| partial(x, f).norm().powi(2))
                .sum()
        };
        let (a, i, u) = (
            sing(Mouth { jaw: 1.0, pursed: 0.0, wide: 0.0 }),
            sing(Mouth { jaw: 0.0, pursed: 0.0, wide: 1.0 }),
            sing(Mouth { jaw: 0.0, pursed: 1.0, wide: 0.0 }),
        );
        // against the strength of all: an "a" is strong around 900, an "i" has a gap there and is
        // strong again above 2000, where a "u" is not
        let part = |x: &[f64], from: f64, to: f64| power(x, from, to) / power(x, 80.0, 6_000.0);
        assert!(part(&a, 600.0, 1_250.0) > 4.0 * part(&i, 600.0, 1_250.0));
        assert!(part(&i, 2_000.0, 3_400.0) > 4.0 * part(&u, 2_000.0, 3_400.0));
    }
}
