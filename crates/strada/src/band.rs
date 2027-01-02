//! Piano, organ, flute, bowed strings, harp, electric guitars and a choir, played by a step sequencer in a room that can
//! grow into a cathedral.
//!
//! The notes stand in one fixed page of memory: [`LINES`] lines of [`STEPS`] bytes, read
//! in place while it plays. A byte is silence, "go on", or a key. Everything else a
//! listener changes is a few numbers. While it plays nothing is allocated.
//!
//! Pipes, flute and piano are sums of partials ([`Tones`]), the strings are ndarray's
//! bowed ones. Two things are left to the listener's ear. A fifth above the 16′ makes it
//! hear a 32′ nobody plays, as in real organs. And it names an instrument by its first
//! moments, so an instrument can give only its beginning, or only what follows, and two
//! can be joined into one that does not exist, as Yamaha's workstations did around 1990.

use crate::bow::{Size, flowing_force};
use crate::company::{Choir, Harp, Mouth, Plane, Voice};
use crate::guitar::{Guitars, Way};
use crate::impromptu::Mood;
use crate::insight::{self, Ear, Touch};
use crate::motion::Rng;
use crate::score::{CONCERTS, Score, Turn};
use crate::stage::{LOOK, LOOK_PLAYER, rooted};
use crate::{FRAME, RATE, SOUND};
use core::f64::consts::TAU;
use ndarray::hpc::audio::bowed::{BowFrame, Violin, ViolinPreset};

/// Lines of the sequencer: the first is the melody, the last the bass.
pub const LINES: usize = 8;
/// Steps of a line: nearly ten minutes of the finest notes here, 24 to a beat.
pub const STEPS: usize = 13_824;
/// A step that goes on with the note before it. Zero is silence, more are MIDI keys.
pub const HOLD: u8 = 1;

/// The notes: one page, never moved.
pub type Page = [[u8; STEPS]; LINES];

/// A page with nothing on it.
pub fn empty() -> Box<Page> {
    vec![[0; STEPS]; LINES].into_boxed_slice().try_into().expect("as many lines as asked for")
}

const BASS: usize = LINES - 1;
const LANES: usize = 8;
type Lanes = [f32; LANES];

/// Eight partials that turn, and a breath of noise around one of them.
#[derive(Clone, Copy)]
struct Tones {
    re: Lanes,
    im: Lanes,
    cos: Lanes,
    sin: Lanes,
    amp: Lanes,
    goal: Lanes,
    /// Share of the way to the goal in one sample.
    rate: Lanes,
    /// Noise: level, share it keeps per sample, resonance and its two states.
    air: [f32; 6],
}

impl Tones {
    const STILL: Tones = Tones {
        re: [1.0; LANES],
        im: [0.0; LANES],
        cos: [1.0; LANES],
        sin: [0.0; LANES],
        amp: [0.0; LANES],
        goal: [0.0; LANES],
        rate: [0.0; LANES],
        air: [0.0; 6],
    };

    /// Turn at these frequencies from now on.
    fn tune(&mut self, hz: impl Fn(usize) -> f64) {
        for k in 0..LANES {
            let (s, c) = (TAU * hz(k) / RATE).sin_cos();
            (self.cos[k], self.sin[k]) = (c as f32, s as f32);
            // rounding would let them grow or fade
            let size = self.re[k].hypot(self.im[k]).max(1e-9);
            self.re[k] /= size;
            self.im[k] /= size;
        }
    }

    /// A breath of noise at `hz` that dies away in `seconds`.
    fn breathe(&mut self, level: f64, seconds: f64, hz: f64, wide: f64) {
        let r = (-core::f64::consts::PI * wide / RATE).exp();
        self.air[0] = level as f32;
        self.air[1] = (-1.0 / (seconds * RATE)).exp() as f32;
        self.air[2] = (2.0 * r * (TAU * hz.min(15_000.0) / RATE).cos()) as f32;
        self.air[3] = (-r * r) as f32;
    }

    fn silent(&self) -> bool {
        self.air[0] < 1e-6 && self.amp.iter().zip(&self.goal).all(|(a, g)| *g == 0.0 && *a < 1e-6)
    }

    /// One sample; `noise` is white.
    #[inline]
    fn sound(&mut self, noise: f32) -> f32 {
        let mut y = 0.0;
        for k in 0..LANES {
            self.amp[k] += self.rate[k] * (self.goal[k] - self.amp[k]);
            let re = self.re[k] * self.cos[k] - self.im[k] * self.sin[k];
            self.im[k] = self.re[k] * self.sin[k] + self.im[k] * self.cos[k];
            self.re[k] = re;
        }
        for k in 0..LANES {
            y += self.amp[k] * self.im[k];
        }
        let a = &mut self.air;
        let n = noise * a[0] + a[2] * a[4] + a[3] * a[5];
        (a[5], a[4]) = (a[4], n);
        a[0] *= a[1];
        y + n
    }
}

/// How much of a way is gone in one sample if most of it takes `seconds`.
fn rate(seconds: f64) -> f32 {
    (1.0 - (-1.0 / (seconds * RATE)).exp()) as f32
}

/// How a pipe is built, which makes its colour.
#[derive(Clone, Copy)]
enum Build {
    /// A flue pipe whose partials fall with this power.
    Flue(f64),
    /// A narrow flue pipe, nearly a bowed string.
    Narrow,
    /// A brass tongue in a horn that is open up to about this frequency. It has all its
    /// partials, and the lower it is the more of them lie where the ear is sharp: that is
    /// the roar of a big organ.
    Reed(f64),
}

/// One rank of pipes: what a key sounds at, its level, its build, the stop it belongs to,
/// where it stands from -1 to 1, and how many cents it is off on purpose.
struct Rank {
    ratio: f64,
    level: f64,
    build: Build,
    stop: u16,
    at: f32,
    off: f64,
}

impl Rank {
    /// Eights of partials it is made of.
    const fn eights(&self) -> usize {
        match self.build {
            Build::Flue(_) => 1,
            Build::Narrow => 2,
            Build::Reed(_) => 4,
        }
    }

    /// Strength of partial `n` of a pipe at `hz`, before it is brought to its level.
    fn partial(&self, n: f64, hz: f64) -> f64 {
        if n * hz > 14_000.0 {
            return 0.0;
        }
        match self.build {
            Build::Flue(dull) => n.powf(-dull),
            Build::Narrow => n.powf(-0.9) * if n < 2.0 { 0.7 } else { 1.0 },
            // a short horn lets the lowest go by
            Build::Reed(open) => n.powf(-0.25) * (n * hz / (n * hz + 130.0)) / (1.0 + (n * hz / open).powi(2)),
        }
    }
}

const fn flue(ratio: f64, level: f64, dull: f64, stop: u16, at: f32) -> Rank {
    Rank { ratio, level, build: Build::Flue(dull), stop, at, off: 0.0 }
}
const fn reed(ratio: f64, level: f64, open: f64, stop: u16, at: f32) -> Rank {
    Rank { ratio, level, build: Build::Reed(open), stop, at, off: 0.0 }
}
const fn off(mut r: Rank, cents: f64) -> Rank {
    r.off = cents;
    r
}

/// Number of stops.
pub const STOPS: usize = 15;
/// The fifth over the 16′ whose 32′ only the ear adds.
pub const IMAGINED: u16 = 1;
/// Principals from the bottom up.
pub const SIXTEEN: u16 = 1 << 1;
/// The principal at the pitch of the key.
pub const EIGHT: u16 = 1 << 2;
/// An octave above it.
pub const FOUR: u16 = 1 << 3;
/// The twelfth.
pub const TWELFTH: u16 = 1 << 4;
/// Two octaves above.
pub const TWO: u16 = 1 << 5;
/// A pure third, two octaves above.
pub const TIERCE: u16 = 1 << 6;
/// Four ranks at once, high up.
pub const MIXTURE: u16 = 1 << 7;
/// A reed at the pitch of the key.
pub const TRUMPET: u16 = 1 << 8;
/// A reed two octaves below the bass.
pub const BOMBARDE: u16 = 1 << 9;
/// A reed an octave below.
pub const TROMBONE: u16 = 1 << 10;
/// A reed an octave above.
pub const CLARION: u16 = 1 << 11;
/// Two narrow ranks that beat against each other.
pub const CELESTE: u16 = 1 << 12;
/// A second organ on the other side of the nave.
pub const GALLERY: u16 = 1 << 13;
/// The smallest pipes, three octaves up, fluttering like a hummingbird.
pub const HUMMINGBIRD: u16 = 1 << 14;
const EVERY: u16 = (1 << STOPS) - 1;
/// Everything that roars.
pub const TUTTI: u16 = EVERY & !CELESTE & !HUMMINGBIRD;
/// The principals and the mixture, without reeds.
pub const PLENUM: u16 = IMAGINED | SIXTEEN | EIGHT | FOUR | TWELFTH | TWO | MIXTURE;

const RANKS: [Rank; 23] = [
    flue(0.75, 0.55, 2.2, IMAGINED, -0.9),
    flue(0.5, 0.75, 1.7, SIXTEEN, -0.7),
    flue(1.0, 1.00, 1.4, EIGHT, -0.2),
    flue(2.0, 0.70, 1.4, FOUR, 0.3),
    flue(3.0, 0.40, 1.7, TWELFTH, -0.4),
    flue(4.0, 0.48, 1.5, TWO, 0.5),
    flue(5.0, 0.24, 1.9, TIERCE, -0.5),
    flue(6.0, 0.32, 1.6, MIXTURE, -0.6),
    flue(8.0, 0.32, 1.6, MIXTURE, 0.6),
    flue(12.0, 0.26, 1.8, MIXTURE, 0.1),
    flue(16.0, 0.22, 1.8, MIXTURE, -0.1),
    reed(1.0, 1.45, 2800.0, TRUMPET, 0.4),
    reed(0.25, 2.30, 1000.0, BOMBARDE, 0.9),
    flue(0.25, 0.50, 1.2, BOMBARDE, -0.9),
    reed(0.5, 1.75, 1700.0, TROMBONE, -0.5),
    reed(2.0, 0.95, 3800.0, CLARION, -0.3),
    off(Rank { ratio: 1.0, level: 0.55, build: Build::Narrow, stop: CELESTE, at: -0.8, off: 0.0 }, -4.0),
    off(Rank { ratio: 1.0, level: 0.55, build: Build::Narrow, stop: CELESTE, at: 0.8, off: 0.0 }, 9.0),
    off(flue(1.0, 0.75, 1.3, GALLERY, 0.9), 4.0),
    off(flue(2.0, 0.60, 1.3, GALLERY, -0.9), 3.0),
    off(reed(1.0, 0.60, 3000.0, GALLERY, 0.7), 5.0),
    off(flue(8.0, 0.30, 2.6, HUMMINGBIRD, 0.6), 3.0),
    off(flue(6.0, 0.14, 2.6, HUMMINGBIRD, -0.7), -3.0),
];

/// Eight partials of a pipe.
struct Pipe {
    tones: Tones,
    line: usize,
    rank: usize,
    /// Partials below these eight.
    below: usize,
    speaks: bool,
    /// Whether something is still to be heard of it.
    heard: bool,
}

impl Pipe {
    /// All pipes there are. The deepest stand only behind the last line, the pedal.
    fn all() -> Vec<Pipe> {
        let of = |line: usize, rank: usize| {
            (0..RANKS[rank].eights()).map(move |e| Pipe {
                tones: Tones::STILL,
                line,
                rank,
                below: 8 * e,
                speaks: false,
                heard: false,
            })
        };
        (0..LINES)
            .flat_map(|l| (0..RANKS.len()).map(move |r| (l, r)))
            .filter(|(l, r)| *l == BASS || RANKS[*r].stop & (IMAGINED | BOMBARDE) == 0)
            .flat_map(|(l, r)| of(l, r))
            .collect()
    }

    /// Where it sounds for this key. Where the pipes end a rank begins again lower, no two
    /// agree to the cent, and the wind trembles.
    fn hertz(&self, key: f64, seconds: f64) -> f64 {
        let (rank, i) = (&RANKS[self.rank], self.line * 7 + self.rank * 11);
        let own = 1.8 * ((i % 13) as f64 / 6.0 - 1.0);
        let wind = 0.9 * (TAU * (0.11 + 0.017 * (i % 17) as f64) * seconds + i as f64).sin();
        let mut hz = hertz(key) * rank.ratio * 2f64.powf((rank.off + own + wind) / 1200.0);
        while hz > if rank.stop == HUMMINGBIRD { 8_500.0 } else { 5_000.0 } {
            hz *= 0.5;
        }
        hz
    }
}

/// The stops an organist would have drawn by this quarter of a piece.
pub fn drawn(quarter: usize) -> u16 {
    [EIGHT | FOUR, SIXTEEN | EIGHT | FOUR | TWO, PLENUM | TRUMPET, TUTTI][quarter.min(3)]
}

/// Who plays, in the order of their numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    /// Bowed strings on the first two lines and the last.
    Strings,
    /// A flute on the melody.
    Flute,
    /// A piano on all lines.
    Piano,
    /// An organ on all lines.
    Organ,
    /// A harp on all lines.
    Harp,
    /// Electric guitars on the first three lines.
    Guitars,
    /// A choir on all lines.
    Choir,
}

/// How many players there are.
pub const PLAYERS: usize = 7;

/// Which part of each note an instrument gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// All of it.
    #[default]
    Whole,
    /// Only its beginning.
    Beginning,
    /// Only what follows.
    Rest,
}

impl Part {
    fn at(n: usize) -> Part {
        [Part::Whole, Part::Beginning, Part::Rest][n.min(2)]
    }

    /// Share of the sound this many milliseconds into a note.
    fn share(self, ms: f64) -> f32 {
        // the beginning hands over between 50 and 110 ms
        let after = ((ms - 50.0) / 60.0).clamp(0.0, 1.0);
        match self {
            Part::Whole => 1.0,
            Part::Beginning => (1.0 - after) as f32,
            Part::Rest => after as f32,
        }
    }
}

const HAMMERS: usize = 16;

#[derive(Clone, Copy)]
struct Hammer {
    /// Partials 1 to 16 of one string, and 1 to 8 of its neighbour, a little out of tune.
    strings: [Tones; 3],
    line: usize,
    down: bool,
    age: u32,
}

struct Bow {
    line: usize,
    size: Size,
    violin: Violin,
    dir: f64,
    out: [[f32; 2]; FRAME],
    e: f64,
    /// Milliseconds without bow and without sound.
    still: u32,
}

/// What one line does now.
#[derive(Clone, Copy, Default)]
struct Line {
    key: f64,
    open: bool,
    /// Milliseconds since the note began.
    age: f64,
    /// Milliseconds until the next note, if it is the next step that brings one, and the
    /// syllables of this note and that.
    soon: Option<f64>,
    word: [usize; 2],
    /// What a guitarist does for it.
    way: Way,
    loud: f64,
    turns: f64,
}

/// A tank of sixteen echoes that feed each other, and before it the first few walls.
struct Hall {
    lines: Box<[[f32; Hall::LONG]; 16]>,
    at: usize,
    dark: [f32; 16],
    keep: [f32; 16],
    open: f32,
    /// What was sung into it, left and right.
    first: Box<[[f32; Hall::LONG]; 2]>,
    diffuse: Box<[[[f32; 1024]; 3]; 2]>,
    late: usize,
    /// The nearest walls: how late and how strong.
    walls: [(usize, f32); Hall::WALLS.len()],
    size: f64,
    wet: f32,
    /// Share that comes straight from the instruments.
    dry: f32,
    /// What the stone gives to the deep tones, and their state at either ear.
    deep: f32,
    low: [[f32; 2]; 2],
}

impl Hall {
    const LONG: usize = 8192;
    const ECHO: [usize; 16] =
        [1559, 1753, 1979, 2203, 2423, 2671, 2939, 3217, 3527, 3847, 4177, 4549, 4937, 5347, 5783, 6229];
    const SMALL: [[usize; 3]; 2] = [[149, 373, 823], [167, 401, 787]];
    /// Seconds to pillars, walls, vault and the far end of a cathedral, and back.
    const WALLS: [f64; 7] = [0.019, 0.031, 0.043, 0.059, 0.078, 0.103, 0.141];

    fn new() -> Self {
        let mut h = Hall {
            lines: Box::new([[0.0; Self::LONG]; 16]),
            at: 0,
            dark: [0.0; 16],
            keep: [0.0; 16],
            open: 0.3,
            first: Box::new([[0.0; Self::LONG]; 2]),
            diffuse: Box::new([[[0.0; 1024]; 3]; 2]),
            late: 0,
            walls: [(0, 0.0); 7],
            size: -1.0,
            wet: 0.0,
            dry: 1.0,
            deep: 0.0,
            low: [[0.0; 2]; 2],
        };
        h.resize(0.85);
        h
    }

    /// From a parlour at 0 to a cathedral at 1.
    fn resize(&mut self, size: f64) {
        self.size = size;
        let seconds = Self::seconds(size);
        self.keep = Self::ECHO.map(|d| (-6.9078 * d as f64 / RATE / seconds).exp() as f32);
        // stone keeps the low tones, air and plaster eat the high ones
        self.open = (0.62 - 0.16 * size) as f32;
        self.late = ((0.008 + 0.037 * size) * RATE) as usize;
        self.wet = (0.10 + 0.56 * size * size) as f32;
        self.deep = (1.1 * size * size) as f32;
        self.dry = (1.0 - 0.25 * size) as f32;
        self.walls = Self::WALLS.map(|t| {
            let t = t * (0.25 + 0.75 * size);
            ((t * RATE) as usize, ((0.10 + 0.32 * size) * (-t / 0.09).exp()) as f32)
        });
    }

    /// How long it takes to fall by 60 dB.
    fn seconds(size: f64) -> f64 {
        0.8 * 9f64.powf(size)
    }

    #[inline]
    fn run(&mut self, x: [f32; 2]) -> [f32; 2] {
        const MASK: usize = Hall::LONG - 1;
        self.at = (self.at + 1) & MASK;
        let mut early = [0.0f32; 2];
        let mut into = [0.0f32; 2];
        for side in 0..2 {
            self.first[side][self.at] = x[side];
        }
        for (k, (d, g)) in self.walls.iter().enumerate() {
            // every other wall lies across the nave
            for side in 0..2 {
                early[side] += g * self.first[side ^ (k & 1)][self.at.wrapping_sub(d + 23 * side * k) & MASK];
            }
        }
        for side in 0..2 {
            let mut x = self.first[side][self.at.wrapping_sub(self.late) & MASK];
            for (line, d) in self.diffuse[side].iter_mut().zip(Self::SMALL[side]) {
                let old = line[self.at.wrapping_sub(d) & 1023];
                let y = x + 0.62 * old;
                line[self.at & 1023] = y;
                x = old - 0.62 * y;
            }
            into[side] = x;
        }
        let mut v: [f32; 16] = core::array::from_fn(|i| {
            let y = self.lines[i][self.at.wrapping_sub(Self::ECHO[i]) & MASK];
            self.dark[i] += self.open * (y - self.dark[i]);
            // most of it low, a share as bright as it came
            self.keep[i] * (0.14 * y + 0.86 * self.dark[i])
        });
        let out = [
            v[0] - v[3] + v[5] - v[6] + v[8] - v[11] + v[13] - v[14],
            v[1] - v[2] + v[4] - v[7] + v[9] - v[10] + v[12] - v[15],
        ];
        // every wall throws to every other
        for half in [1, 2, 4, 8] {
            for i in (0..16).filter(|i| i & half == 0) {
                (v[i], v[i + half]) = (v[i] + v[i + half], v[i] - v[i + half]);
            }
        }
        for (i, y) in v.iter().enumerate() {
            let x = if i & 2 == 0 { into[i & 1] } else { -into[i & 1] };
            self.lines[i][self.at] = 0.25 * y + x;
        }
        [0, 1].map(|e| {
            let y = self.wet * out[e] + early[e];
            // below about 130 Hz the walls give more back than they get from the middle
            let low = &mut self.low[e];
            low[0] += 0.017 * (y - low[0]);
            low[1] += 0.017 * (low[0] - low[1]);
            y + self.deep * low[1]
        })
    }
}

/// The band, its sequencer and its room.
pub struct Band {
    page: Box<Page>,
    /// Beats a minute, and how many times faster at the end.
    tempo: [f64; 2],
    /// Steps in a beat.
    split: usize,
    /// Where tempo and stops change, see [`Turn`].
    turns: &'static [Turn],
    /// How every beat is played, if she plays by what she understands.
    touches: Vec<Touch>,
    understands: bool,
    /// The concert on the stand, if it is one.
    piece: Option<usize>,
    /// Loudness she gives now.
    swell: f32,
    ear: Ear,
    /// How many dB the ear may add to the plan or take from it.
    nuance: f64,
    /// First step, the one after the last, and steps of silence before it begins again.
    span: [usize; 3],
    place: f64,
    step: Option<usize>,
    ms: u64,
    lines: [Line; LINES],
    level: [f64; PLAYERS],
    now: [f64; PLAYERS],
    /// Share of its sound each player gives on each line.
    share: [[f32; PLAYERS]; LINES],
    part: [Part; PLAYERS],
    stops: u16,
    /// Whether the stops are drawn bar by bar.
    alone: bool,
    /// How far the wind gives way when many pipes speak.
    wind: f64,
    pipes: Vec<Pipe>,
    flute: Tones,
    hammers: [Hammer; HAMMERS],
    bows: [Bow; 3],
    harp: Harp,
    /// The string a sweep has come to.
    swept: usize,
    guitars: Guitars,
    /// What the guitarists do for single notes, step, line and way, and what they do for all if they are told.
    ways: Vec<(usize, usize, Way)>,
    way: Option<Way>,
    choir: Choir,
    /// The mouth somebody makes for the choir; without it the music opens theirs.
    mouth: Option<Mouth>,
    hall: Hall,
    rng: Rng,
    noise: u32,
    low: [f64; 2],
    /// Energy that reached the ear within the last millisecond.
    hears: f64,
}

fn hertz(key: f64) -> f64 {
    440.0 * 2f64.powf((key - 69.0) / 12.0)
}

impl Band {
    /// The band with the first concert on the stand.
    pub fn new(seed: u64) -> Self {
        let bow = |line: usize, size: Size, n: u64| {
            let p = if size == Size::Cello { ViolinPreset::cello() } else { ViolinPreset::golden_earth() };
            let p = ViolinPreset { room: 0.0, ..rooted(p) }.with_rosin(0.82);
            Bow { line, size, violin: Violin::new(&p, seed + n), dir: 1.0, out: [[0.0; 2]; FRAME], e: 0.0, still: 0 }
        };
        let mut band = Band {
            page: empty(),
            turns: &[],
            touches: Vec::new(),
            understands: true,
            piece: None,
            swell: 1.0,
            ear: Ear::default(),
            nuance: 2.5,
            tempo: [92.0, 1.0],
            split: 4,
            span: [0, STEPS, 0],
            place: 0.0,
            step: None,
            ms: 0,
            lines: [Line::default(); LINES],
            level: [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            now: [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            share: [[1.0; PLAYERS]; LINES],
            part: [Part::Whole; PLAYERS],
            stops: drawn(0),
            alone: true,
            wind: 0.0,
            pipes: Pipe::all(),
            flute: Tones::STILL,
            hammers: [Hammer { strings: [Tones::STILL; 3], line: 0, down: false, age: u32::MAX }; HAMMERS],
            bows: [bow(0, Size::Violin, 1), bow(1, Size::Violin, 2), bow(BASS, Size::Cello, 3)],
            harp: Harp::new(),
            swept: 0,
            guitars: Guitars::new(),
            ways: Vec::new(),
            way: None,
            choir: Choir::new(&mut Rng::new(seed ^ 0xC_401)),
            mouth: None,
            hall: Hall::new(),
            rng: Rng::new(seed ^ 0xB_A2D),
            noise: 0x2545_F491 ^ seed as u32 | 1,
            hears: 0.0,
            low: [0.0; 2],
        };
        band.concert(0);
        band.now = band.level;
        band
    }

    /// Milliseconds played.
    pub fn now(&self) -> u64 {
        self.ms
    }

    /// Go to where the sequencer stands after `ms`, a day at most.
    pub fn jump(&mut self, ms: u64) {
        (self.place, self.step) = (0.0, None);
        (0..ms.min(86_400_000)).for_each(|_| self.read());
        self.ms = ms;
    }

    /// Put a note on the page: a key, [`HOLD`] or 0. Other places and keys are refused.
    pub fn write(&mut self, line: usize, step: usize, key: u8) -> bool {
        let Some(cell) = self.page.get_mut(line).and_then(|l| l.get_mut(step)) else { return false };
        if key > HOLD && !(24..=96).contains(&key) {
            return false;
        }
        *cell = key;
        true
    }

    /// The notes.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// Put a score on the stand and begin with it.
    pub fn stand(&mut self, s: Score) {
        (self.page, self.split, self.tempo, self.turns) = (s.page, s.split, [s.tempo, 1.0], &[]);
        // four seconds or so for the walls
        self.span = [0, s.steps, (s.tempo / 15.0).ceil() as usize * s.split];
        (self.place, self.step) = (0.0, None);
        self.lines.iter_mut().for_each(|l| l.open = false);
        self.piece = None;
        self.ways.clear();
        self.think();
    }

    /// What is on the stand.
    fn score(&self) -> Score {
        Score { page: self.page.clone(), steps: self.span[1], split: self.split, tempo: self.tempo[0] }
    }

    /// What the piece on the stand says to who hears it, see [`crate::resonance::heard`].
    pub fn heard(&self) -> crate::resonance::Resonance64 {
        crate::resonance::heard(&self.score())
    }

    /// What there is to say about the piece, see [`insight::told`].
    pub fn told(&self) -> String {
        insight::told(&crate::reason::think(&self.score()), &insight::known(self.piece))
    }

    /// Think the piece through, or forget it.
    fn think(&mut self) {
        self.touches = if self.understands {
            insight::touches(&crate::reason::think(&self.score()), &insight::known(self.piece))
        } else {
            Vec::new()
        };
    }

    /// Play by what she understands, or as it is written.
    pub fn understand(&mut self, on: bool) {
        self.understands = on;
        self.think();
    }

    /// Whether she does.
    pub fn understands(&self) -> bool {
        self.understands
    }

    /// Lead the choir with a mouth, or leave it to the music.
    pub fn mouth(&mut self, mouth: Option<Mouth>) {
        self.mouth = mouth;
    }

    /// How the strings of harp and guitars are plucked from now on.
    pub fn plane(&mut self, plane: Plane) {
        self.harp.plane(plane);
        self.guitars.plane(plane);
    }

    /// Strings that swing in both directions have to settle for one.
    pub fn decide(&mut self) {
        self.harp.decide(&mut self.rng);
        self.guitars.decide(&mut self.rng);
    }

    /// The mouth the choir makes now, and whether it sings. A face can move with it.
    pub fn sings(&self) -> (Mouth, bool) {
        (self.choir.mouth(), !self.choir.silent())
    }

    /// How this place is played, in steps from the start of the piece.
    fn touch(&self, at: f64) -> Touch {
        insight::along(&self.touches, at / self.split as f64)
    }

    /// Concert `n` of [`CONCERTS`], in the way it is meant to be played.
    pub fn concert(&mut self, n: usize) {
        let n = n.min(CONCERTS.len() - 1);
        let c = &CONCERTS[n];
        let thinks = core::mem::replace(&mut self.understands, false);
        self.stand(c.score());
        (self.turns, self.piece, self.understands) = (c.turns, Some(n), thinks);
        self.think();
        (self.tempo, self.level, self.alone) = (c.tempo, c.levels, c.stops.1);
        self.part = c.parts.map(Part::at);
        self.stops = if self.alone { drawn(0) } else { c.stops.0 };
        self.room(c.room);
    }

    /// A piece nobody wrote, for the choir alone, see [`crate::impromptu`].
    pub fn impromptu(&mut self, seed: u64, mood: Mood) {
        self.stand(crate::impromptu::compose(seed, mood));
        for who in 0..PLAYERS {
            self.level(who, f64::from(u8::from(who == Player::Choir as usize)), 0);
        }
        self.room(0.75);
    }

    /// A solo nobody wrote, see [`crate::solo`].
    pub fn solo(&mut self, seed: u64, daring: f64) {
        let (score, ways) = crate::solo::compose(seed, daring);
        self.stand(score);
        self.ways = ways;
        for who in 0..PLAYERS {
            self.level(who, f64::from(u8::from(who == Player::Guitars as usize)), 0);
        }
        self.room(0.5);
    }

    /// Every note of the guitars is played this way from now on, or as the piece wants it.
    pub fn way(&mut self, way: Option<Way>) {
        self.way = way;
    }

    /// Go on from this step.
    pub fn place(&mut self, step: usize) {
        (self.place, self.step) = (step.clamp(self.span[0], self.span[1] - 1) as f64 - self.span[0] as f64, None);
        self.lines.iter_mut().for_each(|l| l.open = false);
    }

    /// What the score says about this step.
    fn turn(&self, step: usize) -> Option<&'static Turn> {
        self.turns.iter().take_while(|t| t.beat * self.split <= step).last()
    }

    /// An empty page of four bars that go round without a pause.
    pub fn clear(&mut self) {
        self.stand(Score { page: empty(), steps: 64, split: 4, tempo: 120.0 });
        self.span[2] = 0;
    }

    /// Steps in a beat.
    pub fn split(&self) -> usize {
        self.split
    }

    /// First step, the one after the last, and steps of silence.
    pub fn round(&self) -> [usize; 3] {
        self.span
    }

    /// Beats a minute, and how many times faster at the end.
    pub fn pace(&self) -> [f64; 2] {
        self.tempo
    }

    /// Levels of the players and the number of the part each gives.
    pub fn players(&self) -> [(f64, usize); PLAYERS] {
        core::array::from_fn(|i| (self.level[i], self.part[i] as usize))
    }

    /// Stops that are drawn, and whether that goes by itself.
    pub fn drawn(&self) -> (u16, bool) {
        (self.stops, self.alone)
    }

    /// How long the room takes to fall by 60 dB.
    pub fn seconds(&self) -> f64 {
        Hall::seconds(self.hall.size)
    }

    /// Size of the room, 0 to 1.
    pub fn size(&self) -> f64 {
        self.hall.size
    }

    /// Level of a player, 0 to 1, and which part of its notes is heard.
    pub fn level(&mut self, who: usize, level: f64, part: usize) {
        let who = who.min(PLAYERS - 1);
        self.level[who] = level.clamp(0.0, 1.0);
        self.part[who] = Part::at(part);
    }

    /// Draw stops: a bit each. `alone` leaves it to [`drawn`].
    pub fn stops(&mut self, which: u16, alone: bool) {
        self.alone = alone;
        self.stops = which & EVERY;
    }

    /// Beats a minute.
    pub fn tempo(&mut self, bpm: f64) {
        self.tempo[0] = bpm.clamp(30.0, 240.0);
    }

    /// Repeat these steps, with a silence before they begin again.
    pub fn span(&mut self, from: usize, to: usize, rest: usize) {
        let from = from.min(STEPS - 1);
        self.span = [from, to.clamp(from + 1, STEPS), rest.min(STEPS)];
        let long = (self.span[1] - from + self.span[2]) as f64;
        self.place %= long;
    }

    /// From a parlour at 0 to a cathedral at 1.
    pub fn room(&mut self, size: f64) {
        let size = size.clamp(0.0, 1.0);
        if size != self.hall.size {
            self.hall.resize(size);
        }
    }

    /// Read the page for this millisecond.
    fn read(&mut self) {
        let [from, to, rest] = self.span;
        let whole = self.place as usize;
        let step = (from + whole < to).then_some(from + whole);
        let begins = step != self.step;
        self.step = step;
        if let (true, true, Some(s)) = (begins, self.alone, step) {
            self.stops = match self.turn(s) {
                Some(t) => t.stops,
                None if self.touches.is_empty() => drawn(4 * (s - from) / (to - from)),
                None => self.touch(s as f64).stops,
            };
        }
        let left = 1.0 - self.place.fract();
        // slowly faster, most of it late
        let gone = (self.place / (to - from) as f64).min(1.0);
        let faster = 1.0 + (self.tempo[1] - 1.0) * gone * gone;
        let pace = self.turn(from + whole).map_or(1.0, |t| t.pace)
            * f64::from(self.touch((from as f64 + self.place).min(to as f64 - 0.5)).pace);
        // steps in a millisecond
        let goes = self.tempo[0] * pace * faster * self.split as f64 / 60_000.0;
        // all who begin together say the same
        let says = |s: usize| (s as u32).wrapping_mul(0x9E37_79B1) as usize >> 9;
        for (v, l) in self.lines.iter_mut().enumerate() {
            l.age += 1.0;
            l.soon = None;
            // the last chord stands a little into the silence
            let Some(s) = step else {
                l.open &= whole < to - from + self.split;
                continue;
            };
            match self.page[v][s] {
                0 => l.open = false,
                HOLD => {}
                key if begins => {
                    *l = Line {
                        key: f64::from(key),
                        open: true,
                        age: 0.0,
                        soon: None,
                        word: [says(s), 0],
                        way: self.way.unwrap_or_else(|| {
                            self.ways.iter().rfind(|w| w.0 == s && w.1 == v).map_or(Way::Pick, |w| w.2)
                        }),
                        ..*l
                    }
                }
                _ => {}
            }
            // a note ends a little before the next one
            let next = if s + 1 < to {
                self.page[v][s + 1]
            } else if rest > 0 {
                HOLD
            } else {
                0
            };
            l.word[1] = says(s + 1);
            l.soon = (next > HOLD).then_some(left / goes);
            if next != HOLD && left < 0.16 {
                l.open = false;
            }
        }
        self.place += goes;
        let long = (to - from + rest) as f64;
        if self.place >= long {
            self.place -= long;
            self.step = None;
        }
    }

    fn blow(&mut self) {
        // many pipes at once pull the wind down, and the pitch with it
        let open = self.lines.iter().filter(|l| l.open).count() as f64;
        let pull = open * f64::from(self.stops.count_ones()) / (5 * STOPS) as f64;
        self.wind += 0.012 * (pull - self.wind);
        let flat = 1.0 - 0.0016 * self.wind;
        let plays = self.now[Player::Organ as usize] > 0.0;
        let seconds = self.ms as f64 / 1000.0;
        for (i, p) in self.pipes.iter_mut().enumerate() {
            let (l, rank) = (&self.lines[p.line], &RANKS[p.rank]);
            let on = plays && l.open && self.stops & rank.stop != 0;
            if on && (l.age == 0.0 || !p.speaks) {
                (p.speaks, p.heard) = (true, true);
                let hz = p.hertz(l.key, seconds);
                // all pipes of a rank are equally strong, whatever their partials
                let whole: f64 = (1..=8 * rank.eights()).map(|n| rank.partial(n as f64, hz).powi(2)).sum();
                // the pedal has the biggest pipes of the house
                let pedal = if p.line == BASS { 1.35 } else { 1.0 };
                let level = pedal * rank.level / whole.sqrt();
                // big pipes speak late, and their upper partials come first; a tongue is quick
                let quick = if matches!(rank.build, Build::Reed(_)) { 0.5 } else { 1.0 };
                let speak = quick * (0.010 + 1.4 / hz).min(0.060);
                for k in 0..LANES {
                    let n = (p.below + k + 1) as f64;
                    p.tones.goal[k] = (level * rank.partial(n, hz)) as f32;
                    p.tones.rate[k] = rate(speak / (1.0 + 0.4 * (n - 1.0).min(7.0)));
                }
                if p.below == 0 {
                    p.tones.breathe(0.010 * rank.level, 0.025, (2.9 * hz).min(6_000.0), 0.5 * hz);
                }
                p.tones.tune(|k| hz * flat * (p.below + k + 1) as f64);
            } else if !on && p.speaks {
                p.speaks = false;
                p.tones.goal = [0.0; LANES];
                p.tones.rate = [rate(0.022); LANES];
            } else if on && self.ms % 8 == i as u64 % 8 {
                let hz = p.hertz(l.key, seconds);
                p.tones.tune(|k| hz * flat * (p.below + k + 1) as f64);
                if rank.stop == HUMMINGBIRD {
                    // one partial is nearly all of it, so it is the level
                    let wings = 1.0 + 0.45 * (TAU * 8.5 * seconds + i as f64).sin();
                    p.tones.goal[0] = (rank.level * wings) as f32;
                }
            }
        }
    }

    fn whistle(&mut self) {
        let l = self.lines[0];
        let f = &mut self.flute;
        if !(l.open && self.now[Player::Flute as usize] > 0.0) {
            f.goal = [0.0; LANES];
            f.rate = [rate(0.030); LANES];
            f.air[1] = 0.999;
            return;
        }
        let hz = hertz(l.key);
        let t = l.age / 1000.0;
        // the vibrato comes once the tone stands, and moves colour more than pitch
        let sway = ((t - 0.18) / 0.35).clamp(0.0, 1.0) * (TAU * 5.3 * t).sin();
        let breath = 1.0 + 0.16 * sway + 0.10 * (-t / 0.05).exp();
        const COLOUR: [f64; LANES] = [1.0, 0.55, 0.30, 0.10, 0.06, 0.03, 0.015, 0.008];
        for k in 0..LANES {
            f.goal[k] =
                (0.9 * COLOUR[k] * breath.powi(k as i32 + 1) * f64::from(u8::from((k + 1) as f64 * hz < 15_000.0)))
                    as f32;
            f.rate[k] = rate(if k == 1 { 0.012 } else { 0.028 });
        }
        if l.age == 0.0 {
            f.breathe(0.05, 0.030, 2.0 * hz, 0.4 * hz);
        } else if l.age == 60.0 {
            // the air that misses the edge
            f.breathe(0.007, 1e3, hz, 0.5 * hz);
        }
        f.tune(|k| hz * 2f64.powf(0.05 * sway / 12.0) * (k + 1) as f64);
    }

    fn strike(&mut self) {
        let on = self.now[Player::Piano as usize] > 0.0;
        for h in &mut self.hammers {
            h.age = h.age.saturating_add(1);
            let l = &self.lines[h.line];
            // the damper falls when the key goes up or the same line strikes again
            if h.down && (!l.open || l.age == 0.0 || !on) {
                h.down = false;
                for s in &mut h.strings {
                    s.rate = s.rate.map(|r| r.max(rate(0.090)));
                }
            }
        }
        for v in (0..LINES).filter(|v| on && self.lines[*v].open && self.lines[*v].age == 0.0) {
            // the one that has been silent longest
            let Some(h) = self.hammers.iter_mut().max_by_key(|h| (!h.down, h.age)) else { return };
            let key = self.lines[v].key;
            let hz = hertz(key);
            // short thick strings are stiff: their partials lie too high
            let stiff = 1.2e-4 * 2f64.powf((key - 49.0).abs() / 11.0);
            let hit = 0.80 + 0.25 * self.rng.uniform();
            let partial = |n: f64| n * hz * (1.0 + stiff * n * n).sqrt();
            for (i, s) in h.strings.iter_mut().enumerate() {
                let (first, off) = [(1.0, 1.0), (9.0, 1.0), (1.0, 1.0004)][i];
                *s = Tones::STILL;
                for k in 0..LANES {
                    let n = first + k as f64;
                    // the hammer is soft, and strikes at an eighth of the string
                    let felt = (-partial(n) / (1500.0 * hit + 2.0 * hz)).exp();
                    let place = (core::f64::consts::PI * n / 8.3).sin().abs();
                    let own = if i == 2 { 0.45 } else { 0.75 };
                    s.amp[k] =
                        if partial(n) < 15_000.0 { (1.5 * own * hit * felt * place / n.sqrt()) as f32 } else { 0.0 };
                    let long = (5.5 * (110.0 / hz).powf(0.55)) / (1.0 + 0.16 * (n - 1.0));
                    s.rate[k] = rate(if i == 2 { 1.6 * long } else { 0.45 * long });
                }
                s.tune(|k| off * partial(first + k as f64));
            }
            h.strings[0].breathe(0.012 * hit, 0.012, 190.0 + 0.4 * hz, 260.0);
            (h.line, h.down, h.age) = (v, true, 0);
        }
    }

    /// Pluck what begins, from the bottom up as hands do, and sweep into what was planned.
    fn harp(&mut self) {
        if self.now[Player::Harp as usize] <= 0.0 {
            return;
        }
        let Some(step) = self.step else { return };
        let touch = self.touch(self.span[0] as f64 + self.place);
        let begins = || self.lines.iter().filter(|l| l.open && l.age == 0.0);
        let many = begins().count();
        if many > 0 {
            self.harp.pedals(touch.home.0, touch.home.1);
        }
        for l in begins() {
            let below = begins().filter(|o| o.key < l.key).count();
            let wait = if many > 2 { 15 * below as u32 } else { 0 };
            self.harp.pluck(l.key, 0.75 + 0.15 * self.rng.uniform(), wait);
        }
        if touch.sweep {
            // over four octaves, and the last string comes just before the beat
            let u = ((self.span[0] as f64 + self.place) / self.split as f64).fract();
            let to = 10 + (30.0 * (0.25 * u + 0.75 * u * u)) as usize;
            if step.is_multiple_of(self.split) && u < 0.02 {
                self.swept = 9;
            }
            while self.swept < to {
                self.swept += 1;
                self.harp.brush(self.swept, 0.18 + 0.22 * u);
            }
        }
    }

    fn bow(&mut self) {
        let on = self.now[Player::Strings as usize] > 0.0;
        for b in &mut self.bows {
            if !on {
                b.out = [[0.0; 2]; FRAME];
                b.e = 0.0;
                continue;
            }
            let l = &self.lines[b.line];
            if l.open && l.age == 0.0 {
                b.dir = -b.dir;
            }
            b.e += if l.open { 0.05 } else { 0.035 } * (f64::from(u8::from(l.open)) - b.e);
            // a string that has died away costs nothing
            let heard = b.out.as_flattened().iter().any(|y| y.abs() > 1e-5);
            b.still = if l.open || heard { 0 } else { b.still.saturating_add(1) };
            if b.still > 100 {
                b.out = [[0.0; 2]; FRAME];
                continue;
            }
            let hz = hertz(if l.key > 0.0 { l.key } else { 60.0 });
            let (z, contact) = (b.size.string(hz), 0.15);
            let sway = ((l.age - 250.0) / 400.0).clamp(0.0, 1.0) * (TAU * 5.6 * l.age / 1000.0).sin();
            // a stroke opens with a little more weight
            let bite = 1.0 + 0.25 * (-l.age / 40.0).exp();
            let force = bite * flowing_force(hz, z, 0.42, contact) * if b.e > 0.02 { b.e.max(0.35) } else { 0.0 };
            let frame = BowFrame {
                pitch_hz: (hz * 2f64.powf(0.10 * sway / 12.0)) as f32,
                speed: (b.dir * 0.42 * b.e) as f32,
                force: force as f32,
                contact: contact as f32,
                string: z as f32,
            };
            b.violin.render(frame, &mut b.out);
        }
    }

    /// Play one millisecond.
    pub fn render(&mut self, out: &mut [[f32; 2]; FRAME]) {
        self.read();
        let was = self.now;
        for (n, to) in self.now.iter_mut().zip(self.level) {
            *n += (to - *n) / 25.0;
            if to == 0.0 && *n < 1e-4 {
                *n = 0.0;
            }
        }
        self.blow();
        self.whistle();
        self.strike();
        self.bow();
        self.harp();
        // where the stops are written down already, loudness is mostly theirs
        let own = if self.turns.is_empty() { 1.0 } else { 0.3 };
        let planned = self.step.map_or(1.0, |_| self.touch(self.span[0] as f64 + self.place).swell.powf(own));
        let power = core::mem::take(&mut self.hears) / FRAME as f64;
        let asks = match self.touches.is_empty() || self.step.is_none() {
            true => 1.0,
            false => self.ear.listen(power, f64::from(planned), self.nuance * f64::from(own)),
        };
        let (was_swell, to) = (self.swell, planned * asks as f32);
        self.swell += 0.012 * (to - self.swell);
        let swell = [was_swell, self.swell];
        let level: [[f32; 2]; PLAYERS] = core::array::from_fn(|w| [was[w] as f32, self.now[w] as f32]);
        // what still sounds from the note before hands over within 4 ms and not at once
        let before = self.share;
        for (row, l) in self.share.iter_mut().zip(&self.lines) {
            for (s, part) in row.iter_mut().zip(self.part) {
                *s += (part.share(l.age) - *s).clamp(-0.25, 0.25);
            }
        }
        // a hammer has a beginning of its own, and two milliseconds to rise
        let felt: [[f32; 2]; HAMMERS] = self.hammers.map(|h| {
            let part = self.part[Player::Piano as usize];
            [0, 1].map(|k| {
                let age = h.age.saturating_add(k);
                part.share(f64::from(age)) * (age as f32 / 2.0).min(1.0)
            })
        });
        // melody left of the middle, bass right of it, as they sit
        const SEAT: [f32; LINES] = [-0.35, 0.3, 0.0, 0.5, -0.2, 0.2, 0.4, 0.15];
        let hammers = self.hammers.map(|h| h.strings.iter().any(|s| !s.silent()));
        let flute = !self.flute.silent();
        // more stops, more sound, but not as many times more
        let organ = 0.041f32;
        let mut power = [0.0f32; LINES];
        let hiss: [f32; FRAME] = core::array::from_fn(|_| {
            self.noise ^= self.noise << 13;
            self.noise ^= self.noise >> 17;
            self.noise ^= self.noise << 5;
            self.noise as i32 as f32 / 2_147_483_648.0
        });
        // the pipes one after another, each for the whole millisecond
        let (mut near, mut far) = ([[0.0f32; FRAME]; 2], [[0.0f32; FRAME]; 2]);
        for p in self.pipes.iter_mut().filter(|p| p.heard) {
            let rank = &RANKS[p.rank];
            let of = |k: usize| {
                let share = [before, self.share][k][p.line][Player::Organ as usize];
                organ * share * level[Player::Organ as usize][k]
            };
            let (a, b) = (of(0), (of(1) - of(0)) / FRAME as f32);
            // from the gallery it comes mostly by way of the walls
            let (direct, walls) = if rank.stop == GALLERY { (0.3, 0.9) } else { (1.0, 0.0) };
            let sides = [1.0 - rank.at, 1.0 + rank.at];
            for i in 0..FRAME {
                let y = (a + b * i as f32) * p.tones.sound(hiss[i]);
                power[p.line] += y * y;
                for side in 0..2 {
                    near[side][i] += direct * sides[side] * y;
                    far[side][i] += walls * sides[side] * y;
                }
            }
            p.heard = !p.tones.silent();
        }
        // the three who came later bring a whole millisecond each
        let voices = |w: Player| -> [Voice; LINES] {
            core::array::from_fn(|v| {
                let (l, w) = (&self.lines[v], w as usize);
                let share = [before[v][w], self.share[v][w]];
                Voice { key: l.key, open: l.open, age: l.age, share, soon: l.soon, word: l.word, way: l.way }
            })
        };
        let loud = level[Player::Harp as usize];
        if loud != [0.0; 2] && !self.harp.silent() {
            let part = self.part[Player::Harp as usize];
            self.harp.play(loud, |ms| part.share(ms), &mut near);
        }
        let loud = level[Player::Guitars as usize];
        if loud != [0.0; 2] {
            let voices = voices(Player::Guitars);
            self.guitars.play(&voices, loud, &mut self.rng, &mut near);
        }
        let loud = level[Player::Choir as usize];
        if loud != [0.0; 2] {
            let voices = voices(Player::Choir);
            let meant = (f64::from(self.swell) - 0.5) / 0.95;
            self.choir.sing(&voices, self.mouth, meant, loud, &mut near);
        }
        for (w, lines) in [(Player::Harp, LINES), (Player::Guitars, Guitars::LINES), (Player::Choir, LINES)] {
            // they are heard together, and who watches the lines sees who sounds
            for (v, p) in power.iter_mut().enumerate().take(lines) {
                let l = &self.lines[v];
                let fades = if w == Player::Harp { (-l.age / 500.0).exp() as f32 } else { f32::from(u8::from(l.open)) };
                *p += FRAME as f32 * (0.10 * fades * level[w as usize][1]).powi(2);
            }
        }
        for (i, o) in out.iter_mut().enumerate() {
            let u = i as f32 / FRAME as f32;
            let on = |[a, b]: [f32; 2]| a + u * (b - a);
            let share =
                |v: usize, w: Player| on([before[v][w as usize], self.share[v][w as usize]]) * on(level[w as usize]);
            let noise = hiss[i];
            let far = [far[0][i], far[1][i]];
            let mut sum = [near[0][i], near[1][i]];
            let mut add = |v: usize, y: f32, at: f32| {
                power[v] += y * y;
                sum[0] += y * (1.0 - at);
                sum[1] += y * (1.0 + at);
            };
            if flute {
                add(0, 0.22 * share(0, Player::Flute) * self.flute.sound(noise), -0.1);
            }
            for ((h, _), f) in self.hammers.iter_mut().zip(hammers).zip(felt).filter(|h| h.0.1) {
                let y: f32 = h.strings.iter_mut().map(|s| s.sound(noise)).sum();
                // low strings lie left
                add(h.line, 0.34 * on(level[Player::Piano as usize]) * on(f) * y, 0.4 - 0.1 * h.line as f32);
            }
            for b in &self.bows {
                add(b.line, 0.55 * share(b.line, Player::Strings) * (b.out[i][0] + b.out[i][1]), SEAT[b.line]);
            }
            let swell = on(swell);
            let (sum, far) = (sum.map(|y| swell * y), far.map(|y| swell * y));
            let back = self.hall.run([0, 1].map(|e| 0.7 * sum[e] + 0.3 * sum[1 - e] + far[e]));
            let dry = self.hall.dry;
            for (o, y) in o.iter_mut().zip([dry * sum[0] + back[0], dry * sum[1] + back[1]]) {
                // nothing is cut off: what would be too loud leans against the ceiling
                let y = 0.36 * y;
                let over = (y.abs() - 0.7).max(0.0);
                *o = if over > 0.0 { y.signum() * (0.7 + 0.29 * over / (0.29 + over)) } else { y };
            }
            // an ear makes less of the deep than a microphone does
            self.hears += (f64::from(o[0] + o[1]) - self.low[0]).powi(2);
            self.low[0] += 0.02 * (f64::from(o[0] + o[1]) - self.low[0]);
            self.low[1] += 0.0016 * (self.low[0] * self.low[0] - self.low[1]);
        }
        for (l, p) in self.lines.iter_mut().zip(power) {
            l.loud += 0.06 * (f64::from(p / FRAME as f32).sqrt() - l.loud);
            l.turns += hertz(l.key) / 1000.0;
        }
        self.ms += 1;
    }

    /// For the picture, in the places of [`crate::stage::Stage::look`]: melody, the line
    /// below and bass as its three players. In place of the chip's envelopes stand the step
    /// (−1 in the silence), the stops that are drawn, and the seconds of the room.
    pub fn look(&self, out: &mut [f32; LOOK]) {
        *out = [0.0; LOOK];
        let step = self.step.map_or(-1.0, |s| s as f32);
        let head = [
            self.ms as f32 / 1000.0,
            1.0,
            1.0,
            1.0,
            0.0,
            0.5 + 1.5 * self.hall.size as f32,
            0.0,
            2.0,
            self.low[1].sqrt() as f32,
            step,
            f32::from(self.stops),
            Hall::seconds(self.hall.size) as f32,
            0.0,
            SOUND as f32,
        ];
        out[..head.len()].copy_from_slice(&head);
        let (mouth, _) = self.sings();
        out[LOOK - 5..LOOK - 2].copy_from_slice(&[mouth.jaw, mouth.pursed, mouth.wide].map(|v| v as f32));
        let plane = if self.now[Player::Harp as usize] > 0.0 { self.harp.now() } else { self.guitars.now() };
        out[LOOK - 2..].copy_from_slice(&[plane.height as f32, plane.turn as f32]);
        for (v, o) in [0, 1, BASS].into_iter().zip(out[16..].as_chunks_mut::<LOOK_PLAYER>().0) {
            let l = &self.lines[v];
            let speed = if l.open { 0.4 } else { 0.0 };
            o[..8].copy_from_slice(&[
                hertz(l.key) as f32,
                speed,
                1.0,
                0.15,
                0.0,
                l.loud as f32,
                l.turns.trunc() as f32,
                l.turns.fract() as f32,
            ]);
            for k in 0..(LOOK_PLAYER - 8) / 2 {
                o[8 + 2 * k] = (l.loud / (k + 1) as f64) as f32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observe::{db, partial, rms};

    fn play(b: &mut Band, ms: usize) -> Vec<f64> {
        let mut out = [[0.0; 2]; FRAME];
        let mut x = Vec::with_capacity(ms * FRAME);
        for _ in 0..ms {
            b.render(&mut out);
            x.extend(out.iter().map(|s| 0.5 * f64::from(s[0] + s[1])));
        }
        x
    }

    /// One long note on a line, in a small dry room.
    fn one(who: Player, line: usize, key: u8, part: usize) -> Band {
        let mut b = Band::new(1);
        b.clear();
        b.write(line, 0, key);
        (1..64).for_each(|s| assert!(b.write(line, s, HOLD)));
        for w in 0..PLAYERS {
            b.level(w, f64::from(u8::from(w == who as usize)), part);
        }
        b.now = b.level;
        b.share = [b.part.map(|p| p.share(1e9)); LINES];
        b.room(0.0);
        b.hall.wet = 0.0;
        b.hall.walls = [(0, 0.0); 7];
        b.stops(0b100, false);
        b
    }

    #[test]
    fn everybody_plays_the_key_that_is_written() {
        for who in [Player::Strings, Player::Flute, Player::Piano, Player::Organ] {
            let x = play(&mut one(who, 0, 69, 0), 900);
            let x = &x[14_400..];
            let at = |hz: f64| partial(x, hz).norm();
            assert!(at(440.0) > 0.01, "{who:?} {}", at(440.0));
            assert!(at(440.0) > 10.0 * at(415.3) && at(440.0) > 10.0 * at(466.2), "{who:?}");
        }
    }

    #[test]
    fn a_page_is_read_in_time() {
        let mut b = one(Player::Organ, 0, 69, 0);
        b.clear();
        b.write(0, 8, 69); // the third beat, after one second
        let x = play(&mut b, 1_300);
        let loud = |a: usize, z: usize| rms(&x[a * FRAME..z * FRAME]);
        assert_eq!(loud(0, 999), 0.0);
        assert!(loud(1_030, 1_100) > 0.01);
        // a sixteenth is 125 ms, and no longer
        assert!(loud(1_230, 1_300) < 0.02 * loud(1_030, 1_100));
    }

    #[test]
    fn stops_add_what_they_are_called_and_the_32_foot_is_in_nobodys_sound() {
        let at = |stops: u16, hz: f64| {
            let mut b = one(Player::Organ, BASS, 45, 0);
            b.stops(stops, false);
            partial(&play(&mut b, 1_200)[24_000..], hz).norm()
        };
        // on A2, 110 Hz: 16 foot an octave below, 10 2/3 its pure fifth
        assert!(at(0b10, 55.0) > 0.004 && at(0b100, 55.0) < 1e-4);
        assert!(at(0b1, 82.5) > 0.004);
        // the ear hears 27.5 Hz in this, and it is not there
        assert!(at(0b11, 27.5) < 0.02 * at(0b11, 55.0));
        // mixture
        assert!(at(0b1000_0000, 660.0) > 0.001);
    }

    #[test]
    fn beginning_and_rest_make_the_whole() {
        for who in [Player::Flute, Player::Piano] {
            let [whole, first, rest] = [0, 1, 2].map(|part| {
                let mut b = one(who, 0, 72, part);
                // an ear would hear three different things and ask for three
                b.nuance = 0.0;
                play(&mut b, 400)
            });
            for ((w, f), r) in whole.iter().zip(&first).zip(&rest) {
                assert!((w - f - r).abs() < 1e-5);
            }
            // once the line is handed over, which takes 4 ms
            assert!(rms(&first[240..1_900]) > 100.0 * rms(&rest[240..1_900]).max(1e-9));
            assert!(rms(&first[7_000..]) < 1e-9 && rms(&rest[7_000..]) > 1e-3);
        }
    }

    #[test]
    fn a_cathedral_answers_for_seconds_and_a_parlour_does_not() {
        let fall = |size: f64| {
            let mut h = Hall::new();
            h.resize(size);
            let y: Vec<f64> =
                (0..240_000).map(|i| f64::from(h.run(if i == 0 { [1.0; 2] } else { [0.0; 2] })[0])).collect();
            assert!(y.iter().all(|v| v.is_finite()));
            let level = |s: f64| db(rms(&y[(s * RATE) as usize..][..9_600]));
            // seconds for 60 dB, from the fall between two places
            let (a, b) = if size > 0.5 { (0.5, 3.5) } else { (0.1, 0.4) };
            60.0 * (b - a) / (level(a) - level(b))
        };
        let (small, big) = (fall(0.0), fall(1.0));
        assert!((0.3..1.0).contains(&small), "{small}");
        assert!((4.5..8.0).contains(&big), "{big}");
    }

    #[test]
    fn a_full_organ_roars_and_nothing_is_cut_off() {
        // a chord over a deep bass
        let chord = |stops: u16| {
            let mut b = one(Player::Organ, BASS, 38, 0);
            for (v, k) in [74, 69, 65, 62, 57].into_iter().enumerate() {
                b.write(v, 0, k);
                (1..64).for_each(|s| assert!(b.write(v, s, HOLD)));
            }
            b.stops(stops, false);
            play(&mut b, 1_200)[24_000..].to_vec()
        };
        let (small, full) = (chord(EIGHT | FOUR), chord(TUTTI));
        assert!(db(rms(&full)) > db(rms(&small)) + 8.0);
        assert!(full.iter().all(|y| y.abs() < 1.0));
        // a low reed speaks where the ear is sharp, and a flue pipe of the same pitch does not
        let high = |stops: u16| {
            let mut b = one(Player::Organ, BASS, 38, 0);
            b.stops(stops, false);
            let x = play(&mut b, 1_200);
            let hz = hertz(38.0) * 0.5;
            (24..32).map(|n| partial(&x[24_000..], f64::from(n) * hz).norm()).sum::<f64>()
        };
        assert!(high(TROMBONE) > 20.0 * high(SIXTEEN), "{} {}", high(TROMBONE), high(SIXTEEN));
    }

    #[test]
    fn every_concert_stays_under_the_ceiling() {
        for n in 0..CONCERTS.len() {
            let mut b = Band::new(7);
            b.concert(n);
            (0..PLAYERS).for_each(|w| b.level(w, 1.0, 0));
            b.stops(TUTTI, false);
            assert!(play(&mut b, 1_500).iter().all(|v| v.abs() < 1.0));
        }
    }

    #[test]
    fn the_mountain_king_runs_and_a_jump_lands_in_the_same_place() {
        let mut b = Band::new(1);
        b.concert(2);
        let steps = |b: &mut Band, ms: usize| {
            let from = b.place;
            (0..ms).for_each(|_| b.read());
            b.place - from
        };
        let first = steps(&mut b, 2_000);
        assert!(steps(&mut b, 100_000) > 0.0);
        let late = steps(&mut b, 2_000);
        assert!(late > 1.3 * first, "{first} {late}");
        let mut c = Band::new(1);
        c.concert(2);
        c.jump(104_000);
        assert_eq!((b.place, b.step), (c.place, c.step));
    }

    #[test]
    fn places_and_keys_that_do_not_exist_are_refused() {
        let mut b = Band::new(1);
        assert!(!b.write(LINES, 0, 60) && !b.write(0, STEPS, 60) && !b.write(0, 0, 5) && !b.write(0, 0, 120));
        assert!(*b.page() == *CONCERTS[0].score().page);
        b.place(99_999);
        b.span(50_000, 0, 99_999);
        b.tempo(1e9);
        play(&mut b, 300);
    }

    /// Correlation of the planned loudness with the one that is heard, in dB.
    fn lands(concert: usize, nuance: f64, seconds: usize) -> f64 {
        let mut b = Band::new(7);
        b.concert(concert);
        b.nuance = nuance;
        let (mut x, mut y) = (vec![], vec![]);
        let (mut mean, mut out) = ([0.0f64; 2], [[0.0f32; 2]; FRAME]);
        for ms in 0..1000 * seconds {
            let planned = f64::from(b.touch(b.span[0] as f64 + b.place).swell);
            b.render(&mut out);
            for (m, p) in mean.iter_mut().zip([planned * planned, b.hears / FRAME as f64]) {
                *m += 0.004 * (p - *m);
            }
            if ms > 2000 && ms % 50 == 0 && mean[1] > 1e-6 {
                x.push(10.0 * mean[0].log10());
                y.push(10.0 * mean[1].log10());
            }
        }
        let of = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let (a, c) = (of(&x), of(&y));
        let sum = |f: &dyn Fn(f64, f64) -> f64| x.iter().zip(&y).map(|(p, q)| f(p - a, q - c)).sum::<f64>();
        sum(&|p, q| p * q) / (sum(&|p, _| p * p) * sum(&|_, q| q * q)).sqrt()
    }

    #[test]
    fn the_ear_makes_the_plan_heard() {
        let (deaf, hearing) = std::thread::scope(|s| {
            let deaf = s.spawn(|| lands(4, 0.0, 20));
            let hearing = lands(4, 2.5, 20);
            (deaf.join().unwrap(), hearing)
        });
        assert!(hearing > deaf + 0.05, "{deaf:.2} {hearing:.2}");
    }

    #[test]
    fn somebody_can_lead_the_choir_and_the_harp_sweeps_into_arrivals() {
        let mut b = Band::new(7);
        b.concert(10);
        assert_eq!(b.players().iter().filter(|p| p.0 > 0.0).count(), 1);
        play(&mut b, 2_000);
        let (own, sings) = b.sings();
        assert!(sings);
        b.mouth(Some(Mouth { jaw: 0.1, pursed: 0.0, wide: 1.0 }));
        play(&mut b, 500);
        let (led, _) = b.sings();
        assert!(led.wide > 0.95 && own.wide < 0.2, "{own:?} {led:?}");
        b.mouth(None);
        play(&mut b, 500);
        assert!(b.sings().0.wide < 0.2);
        // on the way to the swan's last chord the hands are already running
        b.concert(8);
        let at = b.touches.iter().rposition(|t| t.sweep).unwrap();
        assert!(b.touches.iter().filter(|t| t.sweep).count() > 1);
        b.place(at * b.split);
        play(&mut b, 200);
        let early = b.swept;
        play(&mut b, 1_200);
        assert!(early < 30 && b.swept > 36, "{early} {}", b.swept);
    }
}
