//! Electric guitars, and what hands do to their strings.
//!
//! One guitar for each of the upper lines, doubled, and each through an amplifier of its own.
//! Distortion adds sums and differences of everything that goes through it, so a chord through one
//! amplifier is mud and the same chord through three is a choir of guitars. The loudspeaker shakes
//! the string again, and the player's ear keeps that at the level where the tone stands for ever.
//!
//! A [`Way`] is what is done for a note. None of them is a sound of its own: a pick or a fingertip
//! moves the string at a place, a finger rests on it at a place, and the other hand sets how long
//! it is. The rest the string does.

use crate::company::{Band, Block, Pair, Plane, Voice, hertz};
use crate::motion::Rng;
use crate::{FRAME, RATE};
use core::f64::consts::TAU;

/// What is done for a note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    /// A pick, near the middle pickup.
    #[default]
    Pick,
    /// A fingertip comes down on the fret, or goes, while the string sounds; on a silent one it is a tap.
    Hammer,
    /// The finger runs along the string, over every fret on its way.
    Slide,
    /// Picked a whole tone lower and pushed aside until it is there.
    Bend,
    /// The edge of the hand lies on the strings at the bridge.
    Mute,
    /// The thumb brushes the string right behind the pick.
    Pinch,
    /// A finger rests on a node while the string is picked.
    Harmonic,
    /// The bar lets all strings down.
    Dive,
    /// The pick goes to and fro as fast as it can.
    Tremolo,
    /// The edge of the pick runs along the winding of the string.
    Scrape,
    /// So near to the loudspeaker that a higher partial takes over.
    Feedback,
    /// The pick is not heard, as the knob is opened after it.
    Swell,
}

impl Way {
    /// All of them, in the order of their numbers.
    pub const ALL: [Way; 12] = [
        Way::Pick,
        Way::Hammer,
        Way::Slide,
        Way::Bend,
        Way::Mute,
        Way::Pinch,
        Way::Harmonic,
        Way::Dive,
        Way::Tremolo,
        Way::Scrape,
        Way::Feedback,
        Way::Swell,
    ];
}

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
    /// Where the string is struck, where a finger rests, and how firmly, 0 to 1.
    place: f32,
    rest: f32,
    firm: f32,
    /// Hertz before this note, and the partial a finger looks for.
    from: f64,
    node: f64,
    /// Which way the pick goes, and where in the winding it is.
    down: f32,
    wound: f64,
    /// The volume knob.
    knob: f32,
}

/// Electric guitars, each through an amplifier of its own.
pub struct Guitars {
    all: Vec<Guitar>,
    plane: Plane,
}

impl Guitar {
    /// What the hands do when a note begins.
    fn begin(&mut self, v: &Voice, plane: Plane, rng: &mut Rng) {
        self.from = self.hz;
        let sounds = self.loud > 0.04;
        let hard = (0.8 + 0.3 * rng.uniform()) as f32;
        let long = 14.0 + 6.0 * rng.uniform() as f32;
        (self.down, self.firm, self.knob, self.node) = (1.0, 0.0, 1.0, 1.0);
        self.place = 0.17 + 0.02 * rng.uniform() as f32;
        let aim = hertz(v.key);
        let pick = |g: &mut Self, hz: f64, long: f32, hard: f32| {
            g.hz = hz;
            g.string.hz = hz;
            g.string.pick(plane, long, hard);
        };
        match v.way {
            Way::Pick | Way::Tremolo | Way::Dive | Way::Feedback => pick(self, aim, long, hard),
            // flesh is soft and wide, and it lands at the far end of what sounds
            Way::Hammer => {
                self.place = 0.92;
                pick(self, aim, 2.5 * long, if sounds { 0.5 } else { 1.0 } * hard);
            }
            Way::Slide if sounds => {}
            Way::Slide => {
                self.from = aim * 2f64.powf(-5.0 / 12.0);
                pick(self, self.from, long, hard);
            }
            Way::Bend => pick(self, aim * 2f64.powf(-2.0 / 12.0), long, hard),
            Way::Mute => {
                (self.rest, self.firm) = (0.035, 0.5);
                pick(self, aim, long, 2.0 * hard);
            }
            Way::Pinch => {
                // low strings have room for higher ones
                self.node = if aim < 110.0 {
                    6.0
                } else if aim < 220.0 {
                    5.0
                } else {
                    4.0
                };
                self.rest = (1.0 / self.node) as f32;
                (self.place, self.firm) = (self.rest + 0.07, 0.6);
                pick(self, aim, 0.7 * long, 1.7 * hard);
            }
            Way::Harmonic => {
                self.node = (2..8).map(f64::from).find(|n| aim / n < 300.0).unwrap_or(8.0);
                (self.rest, self.firm, self.place) = ((1.0 / self.node) as f32, 0.5, (0.5 / self.node) as f32);
                pick(self, aim / self.node, long, 1.2 * hard);
            }
            Way::Scrape => {
                (self.rest, self.firm) = (0.5, 0.05);
                self.hz = aim;
            }
            Way::Swell => {
                self.knob = 0.0;
                pick(self, aim, 2.0 * long, hard);
            }
        }
    }

    /// What the hands do in this millisecond.
    fn hands(&mut self, v: &Voice, plane: Plane, rng: &mut Rng) {
        let t = v.age / 1000.0;
        // from one pitch to another, in semitones
        let smooth = |from: f64, long: f64| {
            let u = ((t - from) / long).clamp(0.0, 1.0);
            u * u * (3.0 - 2.0 * u)
        };
        let mut aim = v.key.clamp(28.0, 96.0);
        // where nothing moves the finger sways, later and wider; a string can only be pushed sharp
        let mut sways = [0.25, 0.5, 35.0];
        let mut life = [5.0, 14.0];
        match v.way {
            Way::Pick | Way::Hammer => {}
            Way::Slide => {
                let whole = 12.0 * (hertz(aim) / self.from).log2();
                // a fret after another
                let gone = (t / 0.013).floor().min(whole.abs().ceil());
                aim -= whole - whole.signum() * gone.min(whole.abs());
            }
            // a little too far, as the finger needs to feel where it is
            Way::Bend => {
                aim += -2.0 + 2.15 * smooth(0.07, 0.17) - 0.15 * smooth(0.24, 0.1);
                sways = [0.38, 0.3, 45.0];
            }
            Way::Mute => life = [0.9, 0.9],
            Way::Pinch => {
                if t > 0.02 {
                    self.firm = 0.0;
                }
                sways = [0.1, 0.3, 80.0];
            }
            Way::Harmonic => {
                if t > 0.06 {
                    self.firm = 0.0;
                }
                aim -= 12.0 * self.node.log2();
                sways[2] = 0.0;
            }
            Way::Dive => {
                aim -= 14.0 * smooth(0.25, 1.1);
                sways[2] = 0.0;
            }
            Way::Tremolo => {
                sways[2] = 0.0;
                if v.open && v.age > 0.0 && v.age % 62.0 < 1.0 {
                    self.down = -self.down;
                    self.place = 0.13 + 0.06 * rng.uniform() as f32;
                    self.string.pick(plane, 12.0, 0.6 + 0.2 * rng.uniform() as f32);
                }
            }
            Way::Scrape => {
                life = [0.25, 0.25];
                sways[2] = 0.0;
            }
            Way::Feedback => {
                self.node = if v.key < 60.0 { 2.0 } else { 3.0 };
                (self.rest, self.firm) = ((1.0 / self.node) as f32, 0.02 * smooth(0.5, 1.5) as f32);
            }
            Way::Swell => self.knob = smooth(0.0, 0.45) as f32,
        }
        if v.open {
            let [late, grows, wide] = sways;
            let sway = ((t - late) / grows).clamp(0.0, 1.0)
                * (0.5 - 0.5 * (TAU * 5.4 * (t - late) + f64::from(self.at)).cos());
            let hz = hertz(aim) * 2f64.powf((self.cents + wide * sway) / 1200.0);
            // a finger that is put down is there at once
            self.hz += if matches!(v.way, Way::Hammer | Way::Slide) { 1.0 } else { 0.35 } * (hz - self.hz);
        }
        self.string.tune(self.hz, if v.open { life } else { [0.12; 2] }, 0.16);
        self.string.tick();
    }

    /// Turns of the winding that pass under the edge of the pick, ever faster, towards the nut.
    fn winding(&mut self, t: f64, k: usize, rng: &mut Rng) -> f32 {
        let gone = ((t + k as f64 / RATE) / 0.9).min(1.0);
        self.place = (0.08 + 0.6 * gone * gone) as f32;
        self.wound += (500.0 + 2_200.0 * gone) * (0.9 + 0.2 * rng.uniform()) / RATE;
        if self.wound < 1.0 {
            return 0.0;
        }
        self.wound -= 1.0;
        (0.10 + 0.12 * rng.uniform()) as f32
    }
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
            place: 0.17,
            rest: 0.5,
            firm: 0.0,
            from: 220.0,
            node: 1.0,
            down: 1.0,
            wound: 0.0,
            knob: 1.0,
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
                g.begin(v, self.plane, rng);
            }
            if !v.open && g.gate < 1e-5 {
                continue;
            }
            g.hands(v, self.plane, rng);
            let pickup = ((RATE / g.hz) * 0.13) as usize + 1;
            // who wants a tone to stand for ever goes where the loudspeaker pushes the string in
            // time with itself, and the ear says how near
            let short = matches!(v.way, Way::Mute | Way::Scrape);
            let want = if v.open && !short { 0.34 } else { 0.0 };
            g.back = (g.back + 0.00025 * (want - g.loud)).clamp(0.0, 0.03);
            // it pushes across the coils, and that is the direction they hear best
            g.string.both[0].keep *= 1.0 + g.back;
            let t = v.age / 1000.0;
            let open = f32::from(u8::from(v.open));
            let sides = [0.5 - 0.5 * g.at, 0.5 + 0.5 * g.at];
            let mut peak = 0.0f32;
            for k in 0..FRAME {
                let mut x = g.string.hand(|done, long| (0.5 - done / long) * 6.0 / long);
                if v.way == Way::Scrape && v.open {
                    x[0] += g.winding(t, k, rng);
                }
                for (s, x) in g.string.both.iter_mut().zip(x) {
                    if x != 0.0 {
                        s.strike(g.place, g.down * x);
                    }
                    if g.firm > 0.0 {
                        s.touch(g.rest, g.firm);
                    }
                }
                let y = g.string.run([0.0; 2]);
                peak = peak.max(y[0].abs());
                let [across, along] = core::array::from_fn(|i| y[i] - g.string.both[i].ago(pickup));
                let coil = g.knob * (across + Self::ALONG * along);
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
        (-60..=60).map(f64::from).max_by(|a, b| at(*a).total_cmp(&at(*b))).unwrap()
    }

    fn voice(key: f64, age: f64) -> Voice {
        Voice { key, open: true, age, share: [1.0; 2], ..Voice::default() }
    }

    #[test]
    fn a_tone_stands_for_as_long_as_it_is_asked_to() {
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

    /// One note this way, after another one if `after`, and the string as it is at the end.
    fn note(way: Way, key: f64, ms: u32, after: Option<f64>) -> (Vec<f64>, Guitars) {
        let (mut g, mut rng) = (Guitars::new(), Rng::new(3));
        let mut x = Vec::new();
        for (key, way, ms, keep) in after.map(|k| (k, Way::Pick, 400, false)).into_iter().chain([(key, way, ms, true)])
        {
            for age in 0..ms {
                let mut b = [[0.0; FRAME]; 2];
                g.play(&[Voice { way, ..voice(key, f64::from(age)) }], [1.0; 2], &mut rng, &mut b);
                if keep {
                    x.extend(mono(&b));
                }
            }
        }
        (x, g)
    }

    fn at(x: &[f64], from: usize, ms: usize) -> &[f64] {
        &x[from * FRAME..][..ms * FRAME]
    }

    /// How loud `hz` is in there, in dB.
    fn loud(x: &[f64], hz: f64) -> f64 {
        20.0 * partial(x, hz).norm().max(1e-9).log10()
    }

    #[test]
    fn a_finger_on_a_node_leaves_its_partials() {
        // the string is an octave, or an octave and a fifth, below what is heard
        let (x, g) = note(Way::Harmonic, 76.0, 900, None);
        let hz = hertz(76.0);
        let low = g.all[0].hz;
        assert!(low < 0.6 * hz, "{low}");
        let late = at(&x, 300, 400);
        assert!(loud(late, hz) > loud(late, low) + 30.0, "{} {}", loud(late, hz), loud(late, low));
        // the thumb that brushes the string behind the pick does the same higher up
        let (x, g) = note(Way::Pinch, 52.0, 900, None);
        let (late, hz) = (at(&x, 60, 120), hertz(52.0));
        let n = g.all[0].node;
        assert!(
            n >= 4.0 && loud(late, n * hz) > loud(late, hz) + 12.0,
            "{n} {} {}",
            loud(late, n * hz),
            loud(late, hz)
        );
        let (plain, _) = note(Way::Pick, 52.0, 900, None);
        let plain = at(&plain, 60, 120);
        assert!(loud(plain, n * hz) < loud(plain, hz) + 6.0);
    }

    #[test]
    fn a_hand_changes_the_length_of_a_string_that_sounds() {
        let hz = hertz(64.0);
        // without a pick, and there at once
        let (x, _) = note(Way::Hammer, 64.0, 400, Some(60.0));
        assert!(off(at(&x, 40, 150), hz).abs() < 25.0);
        // pushed up over a whole tone
        let (x, _) = note(Way::Bend, 64.0, 700, None);
        assert!(loud(at(&x, 5, 50), hertz(62.0)) > loud(at(&x, 5, 50), hz) + 6.0);
        assert!(loud(at(&x, 300, 100), hz) > loud(at(&x, 300, 100), hertz(62.0)) + 12.0);
        // fret by fret
        let (x, _) = note(Way::Slide, 64.0, 500, Some(59.0));
        assert!(loud(at(&x, 120, 100), hz) > loud(at(&x, 120, 100), hertz(59.0)) + 12.0);
        // the bar lets all strings down
        let (_, g) = note(Way::Dive, 64.0, 1600, None);
        assert!(g.all[0].hz < 0.6 * hz, "{}", g.all[0].hz);
    }

    #[test]
    fn a_hand_changes_how_a_tone_goes_on() {
        let level = |way: Way, from: usize| 20.0 * rms(at(&note(way, 52.0, 2_000, None).0, from, 80)).max(1e-9).log10();
        // the edge of the hand on the bridge
        assert!(level(Way::Mute, 500) < level(Way::Pick, 500) - 15.0);
        // the little finger on the volume knob
        assert!(level(Way::Swell, 0) < level(Way::Swell, 700) - 15.0);
        // again and again
        assert!(level(Way::Tremolo, 1_500) > level(Way::Pick, 1_500) - 6.0);
        // before the loudspeaker long enough, and it is the octave that stands
        let (x, _) = note(Way::Feedback, 57.0, 4_000, None);
        let over = |from: usize| loud(at(&x, from, 300), 440.0) - loud(at(&x, from, 300), 220.0);
        assert!(over(3_600) > over(50) + 15.0, "{} {}", over(50), over(3_600));
    }

    #[test]
    fn whatever_the_hands_do_the_amplifier_lives() {
        for way in Way::ALL {
            for key in [40.0, 64.0, 88.0] {
                let (x, mut g) = note(way, key, 1_500, Some(key));
                let peak = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
                assert!(peak > 0.02 && peak < 1.6, "{way:?} {key} {peak}");
                for _ in 0..1_500 {
                    g.play(
                        &[Voice { open: false, ..voice(key, 9e3) }],
                        [1.0; 2],
                        &mut Rng::new(1),
                        &mut [[0.0; FRAME]; 2],
                    );
                }
                assert!(g.silent(), "{way:?}");
            }
        }
    }
}
