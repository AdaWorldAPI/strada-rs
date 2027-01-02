//! Everybody on stage, one millisecond at a time.
//!
//! [`Stage`] owns the chip, three players with a violin each, the wood, the
//! openings and the room. It is driven by its own sample counter and by nothing
//! else: the same writes, seed and actions give the same samples.

use crate::aperture::{Air, SPACING, Scene, Slits, Sympathy};
use crate::bow::{AHEAD, Bowing, OneString, Size, Touch, flowing_force, string_weight};
use crate::ear::{Ear, Heard, Listens};
use crate::gesture::Gesture;
use crate::improvise::Improviser;
use crate::motion::{Limb, Rng};
use crate::observe::{Follower, PARTIALS};
use crate::orchestra::{Pit, Score, Section};
use crate::qualia::State;
use crate::room::Room;
use crate::sid::{Chip, Clock, Registers, Write};
use crate::tune::{ACTS, STEPS, Tune};
use crate::wood::{Wood, helmholtz_force};
use crate::{FRAME, RATE, SOUND};
use ndarray::hpc::audio::bowed::{BowFrame, ModeRow, Rotation, Violin, ViolinPreset};

/// Which wood.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Body {
    /// ndarray's golden violin on earthy ground, see [`rooted`].
    #[default]
    Rooted,
    /// ndarray's approved golden body, resonances turning by the golden ratio.
    Golden,
    /// The earthier body.
    Earthy,
    /// The golden body with resonances turning in lockstep, the control.
    Locked,
    /// The golden body with only so many resonances, the strongest of as many bands,
    /// each as loud as its band was. Every resonance has an angle of its own, so this
    /// is also the number of angles.
    Few(u8),
}

/// The strongest resonance of each of `n` bands with equally many.
fn thinned(modes: &[ModeRow], n: usize) -> Vec<ModeRow> {
    let n = n.clamp(1, modes.len());
    let band = |i: usize| &modes[i * modes.len() / n..(i + 1) * modes.len() / n];
    let sends = |m: &ModeRow| (m[2] * m[3]).abs();
    (0..n)
        .filter_map(|i| {
            let all = band(i).iter().map(|m| sends(m).powi(2)).sum::<f64>().sqrt();
            let &[f, q, y, r] = band(i).iter().max_by(|a, b| sends(a).total_cmp(&sends(b)))?;
            Some([f, q, y, r * all / sends(&[f, q, y, r]).max(1e-12)])
        })
        .collect()
}

impl Body {
    /// The instrument without its air, open strings and room: those are added here,
    /// where they can be taken apart.
    pub fn preset(self, rosin: f64) -> ViolinPreset {
        bare(self.whole(), rosin)
    }

    fn whole(self) -> ViolinPreset {
        match self {
            Body::Rooted => rooted(ViolinPreset::golden_earth()),
            Body::Golden => ViolinPreset::golden(),
            Body::Earthy => ViolinPreset::earthy(),
            Body::Locked => ViolinPreset { rotation: Rotation::Locked, ..ViolinPreset::golden() },
            Body::Few(n) => {
                let p = ViolinPreset::golden();
                ViolinPreset { modes: thinned(&p.modes, n.into()), ..p }
            }
        }
    }
}

/// More wood and more overtones.
///
/// The low resonances of the box radiate stronger. They are made broad and none may stand
/// out: one of the earthy body, at 533 Hz and as narrow as 10, made a single C roar.
/// Between 1.8 and 4 kHz the bridge carries more, as on a real violin: once the string
/// swings in one standing wave its overtones are given, and what is heard of them is up to
/// the body. More air moves through the openings. Rosin is heard no more than before: it is there to hold.
pub fn rooted(mut p: ViolinPreset) -> ViolinPreset {
    const BROAD: f64 = 18.0;
    for m in &mut p.modes {
        let f = m[0] * p.size;
        if f < 620.0 {
            let tall = if f < 500.0 { 0.030 } else { 0.018 };
            m[1] = m[1].min(BROAD);
            m[3] *= (tall / (m[2] * m[3]).abs()).min(1.0);
        }
        // a hill around 2.7 kHz, an octave wide
        let hill = (-(f / 2700.0).log2().powi(2) / 0.18).exp();
        m[3] *= match f {
            f if f < 350.0 => 1.45,
            f if f < 620.0 => 1.05,
            _ => 0.8,
        } * (1.0 + 1.6 * hill);
    }
    p.f_holes *= 1.35;
    p
}

/// A viola, C3 G3 D4 A4. A box a fifth deeper than a violin's would be half as long
/// again and nobody could hold it, so its resonances lie only a fourth or less deeper,
/// under heavier strings. The lowest tones get little from the wood and much from their
/// overtones, and there it has a throat: a broad hill around 1 kHz. Made by rule and by
/// ear-like measures, not fitted to an instrument.
pub fn viola() -> ViolinPreset {
    const DEEPER: f64 = 1.24;
    let mut p = rooted(ViolinPreset::golden_earth());
    for m in &mut p.modes {
        m[0] /= DEEPER;
        m[3] *= 1.0 + THROAT * (-(m[0] / 1000.0).log2().powi(2) / 0.12).exp();
    }
    ViolinPreset { tuning: [130.81, 196.0, 293.66, 440.0], size: DEEPER, weight: 1.35, dull: 1.4, ..p }
}
/// How much its throat adds.
const THROAT: f64 = 0.9;

/// An instrument without what the stage adds itself.
fn bare(p: ViolinPreset, rosin: f64) -> ViolinPreset {
    ViolinPreset { f_holes: 0.0, open_strings: 0.0, room: 0.0, ..p.with_rosin(0.82 * rosin) }
}

/// How much of each performer is heard, and from where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    /// The chip itself, per voice.
    pub chip: [f64; 3],
    /// The chip's waveform pushing the bridge, per voice.
    pub wood: [f64; 3],
    /// The bow, per voice.
    pub bow: [f64; 3],
    /// The front of the first violin, wood and open strings, against its openings, 0..1.
    pub plate: f64,
    /// The room.
    pub room: f64,
    /// The openings of the first violin and the listener.
    pub scene: Scene,
    /// How far the picture has left the old machine, 0..1. Not heard.
    pub world: f64,
    /// The orchestra behind the three, 0..1.
    pub tutti: f64,
}

impl Mix {
    /// The chip alone.
    pub const CHIP: Mix = Mix {
        chip: [1.0, 0.7, 0.9],
        wood: [0.0; 3],
        bow: [0.0; 3],
        plate: 1.0,
        room: 0.35,
        scene: Scene { spread: 1.0, open: [1.0; 2], phase: 0.0, x: 0.0, z: 2.0 },
        world: 0.0,
        tutti: 0.0,
    };

    fn values(&self) -> [f64; 19] {
        let s = &self.scene;
        let [c, w, b] = [self.chip, self.wood, self.bow];
        [
            c[0], c[1], c[2], w[0], w[1], w[2], b[0], b[1], b[2], self.plate, self.room, self.world, s.spread,
            s.open[0], s.open[1], s.phase, s.x, s.z, self.tutti,
        ]
    }

    fn from_values(v: [f64; 19]) -> Self {
        Mix {
            chip: [v[0], v[1], v[2]],
            wood: [v[3], v[4], v[5]],
            bow: [v[6], v[7], v[8]],
            plate: v[9],
            room: v[10],
            world: v[11],
            scene: Scene { spread: v[12], open: [v[13], v[14]], phase: v[15], x: v[16], z: v[17] },
            tutti: v[18],
        }
    }

    /// Between two mixes, `u` from 0 to 1, leaving and arriving gently.
    pub fn towards(&self, to: &Mix, u: f64) -> Mix {
        let u = u.clamp(0.0, 1.0);
        let u = u * u * (3.0 - 2.0 * u);
        let (a, b) = (self.values(), to.values());
        Mix::from_values(core::array::from_fn(|i| a[i] + u * (b[i] - a[i])))
    }
}

/// Whether the first violin reads gestures at this moment of STRADA I.
pub fn circle_lark(frame: f64) -> bool {
    frame >= f64::from(ACTS[6])
}

/// The frames of STRADA I in which the low strings and the drum are heard.
pub fn circle_pit() -> core::ops::Range<u32> {
    ACTS[7] - 40..ACTS[8]
}

/// Whether the chip plays for itself at this moment of STRADA I.
pub fn circle_parted(frame: f64) -> bool {
    frame >= f64::from(ACTS[7]) - 8.0
}

/// The staging of STRADA I at a moment, in frames.
pub fn circle_mix(frame: f64) -> Mix {
    let wide = Scene { spread: 12.0, ..Scene::default() };
    let half = Scene { spread: 5.0, ..Scene::default() };
    let contact = Mix { chip: [0.5, 0.6, 0.8], wood: [1.0, 0.0, 0.0], world: 0.15, ..Mix::CHIP };
    let caught = Mix { chip: [0.35, 0.5, 0.7], wood: [0.5, 0.0, 0.0], bow: [0.7, 0.0, 0.0], world: 0.35, ..Mix::CHIP };
    let bowed =
        Mix { chip: [0.0, 0.2, 0.35], wood: [0.0; 3], bow: [1.0, 0.0, 0.0], world: 0.6, room: 0.5, ..Mix::CHIP };
    let slits = Mix { chip: [0.0; 3], bow: [1.0, 0.7, 0.0], plate: 0.35, world: 0.85, scene: wide, ..bowed };
    let at = |x: f64| Mix { scene: Scene { x, ..wide }, ..slits };
    let climb = Mix { bow: [0.85, 0.8, 0.7], plate: 1.0, world: 1.0, room: 0.6, scene: half, ..slits };
    let ring = Mix { chip: [0.5, 0.8, 0.8], bow: [0.55, 0.8, 0.8], room: 0.7, ..climb };
    let alone = Mix { scene: Scene::default(), chip: [0.0; 3], bow: [0.9, 0.9, 0.9], room: 0.9, ..climb };
    let lark = Mix { bow: [1.3, 0.5, 0.5], room: 1.5, ..alone };
    // the concerto: strings and chip weigh about the same to an ear, and the end is the
    // loudest without overdriving
    let rising = Mix { tutti: 0.25, room: 1.1, chip: [0.75, 0.5, 0.65], bow: [1.0, 0.9, 0.9], ..alone };
    let all = Mix { tutti: 0.36, room: 1.2, bow: [0.65, 0.55, 0.55], ..rising };
    let end = Mix { tutti: 0.37, room: 1.0, bow: [0.65, 0.5, 0.5], chip: [0.8, 0.5, 0.6], ..all };
    let keys = [
        (0.0, Mix::CHIP),
        (f64::from(ACTS[1]) - 50.0, Mix::CHIP),
        (f64::from(ACTS[1]) + 150.0, contact),
        (1500.0, caught),
        (2050.0, bowed),
        (f64::from(ACTS[2]), bowed),
        (2400.0, at(0.0)),
        (2650.0, at(1.3)),
        (2950.0, at(-1.3)),
        (3100.0, at(0.0)),
        (f64::from(STEPS[1]), climb),
        (f64::from(STEPS[12]), climb),
        (f64::from(STEPS[12]) + 200.0, ring),
        (f64::from(ACTS[5]) - 50.0, ring),
        (f64::from(ACTS[5]) + 150.0, alone),
        (f64::from(ACTS[6]), alone),
        (f64::from(ACTS[6]) + 40.0, lark),
        (f64::from(ACTS[7]) - 40.0, lark),
        (f64::from(ACTS[7]) + 60.0, rising),
        (f64::from(ACTS[7]) + 400.0, rising),
        (f64::from(ACTS[7]) + 500.0, all),
        (f64::from(ACTS[8]) - 1364.0, all),
        (f64::from(ACTS[8]) - 1100.0, end),
        (f64::from(ACTS[8]), end),
    ];
    let i = keys.iter().rposition(|k| k.0 <= frame).unwrap_or(0);
    match keys.get(i + 1) {
        Some(next) => keys[i].1.towards(&next.1, (frame - keys[i].0) / (next.0 - keys[i].0)),
        None => keys[i].1,
    }
}

/// A bow in somebody's own hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// Pitch of the stopped string.
    pub hz: f64,
    /// Bow speed in m/s, signed.
    pub speed: f64,
    /// Force as a multiple of what this speed needs to make the string flow.
    pub force: f64,
    /// Contact point.
    pub contact: f64,
}

struct Player {
    hand: Bowing,
    violin: Violin,
    wood: Wood,
    ears: [(Air, Sympathy); 2],
    past: [f64; 17],
    /// What was sent from its seat to either ear.
    seat: [[f64; 2]; SEAT + 1],
    frame: BowFrame,
    seen: Follower,
    ear: Ear,
    loud: f64,
}

/// Samples a blow lasts, and samples the body is followed afterwards.
const BLOW: u32 = 96;
const RING: u32 = 72_000;

/// Samples by which a player at the side reaches the far ear later, 0.35 ms.
const SEAT: usize = 17;

/// Values per player in [`Stage::look`].
pub const LOOK_PLAYER: usize = 8 + 2 * PARTIALS;
/// Values in [`Stage::look`]. After the players come what each of them is at, or the lips of the choir,
/// and how a string of the band swings.
pub const LOOK: usize = 16 + 3 * LOOK_PLAYER + 5;

/// The whole performance.
pub struct Stage {
    clock: Clock,
    writes: Vec<Write>,
    /// Writes already taken by the chip and by the hands.
    taken: [usize; 2],
    ahead: Registers,
    chip: Chip,
    players: [Player; 3],
    slits: Slits,
    room: Room,
    ms: u64,
    mix: Mix,
    body: Body,
    rosin: f64,
    seed: u64,
    jitter: Limb,
    rng: Rng,
    /// Level of the left ear before it became sound, for the picture.
    beat: [f64; 2],
    clipped: u64,
    // force of the last blow, and samples left to follow it
    blow: (f64, u32),
    // the listener's own bow, smoothed
    own: Option<(Hand, [Limb; 4])>,
    /// Where the mix is heading. Followed within about 30 ms.
    pub target: Mix,
    /// Changes of touch for all players.
    pub touch: Touch,
    /// Lets the phase between the openings wander, which destroys the fringes and
    /// leaves the loudness.
    pub scrambled: bool,
    /// Which ear steadies the hands.
    pub listens: Listens,
    /// The string each player stays on, if it matters which.
    pub strings: [Option<OneString>; 3],
    /// Two players who phrase and invent, for a machine that cannot.
    pub improviser: Option<Improviser>,
    /// The hands learn how little force each tone needs, see [`crate::bow::Bowing::learns`].
    pub learns: bool,
    /// The first player takes the chip's curves for gestures, see [`crate::gesture`].
    pub lark: bool,
    gesture: Gesture,
    /// The chip plays for itself, and the three players read a part of their own.
    pub parted: bool,
    part: Option<Score>,
    /// The low strings and the drum, if the piece has any.
    pit: Option<Pit>,
    /// Who sits behind the three players.
    sections: [Section; 3],
    /// What the three played in the last millisecond.
    led: [[f64; FRAME]; 3],
    /// Final gain.
    pub gain: f64,
}

/// Newtons at the bridge for a full chip waveform: what an ideal bowed string
/// delivers at 0.4 m/s, 15 % from the bridge.
fn chip_force() -> f64 {
    helmholtz_force(0.34, 0.4, 0.15)
}

impl Stage {
    /// An empty stage waiting for writes.
    pub fn new(clock: Clock, seed: u64) -> Self {
        let body = Body::default();
        let player = |v: usize| Player {
            hand: Bowing::new(clock, v, seed + v as u64),
            violin: Violin::new(&body.preset(1.0), seed + 10 + v as u64),
            wood: Wood::new(&body.preset(1.0)),
            ears: [(); 2].map(|()| (Air::of(&body.whole()), Sympathy::default())),
            past: [0.0; 17],
            seat: [[0.0; 2]; SEAT + 1],
            frame: BowFrame::rest(220.0),
            seen: Follower::default(),
            ear: Ear::default(),
            loud: 0.0,
        };
        Stage {
            clock,
            writes: Vec::new(),
            taken: [0; 2],
            ahead: Registers::default(),
            chip: Chip::new(clock),
            players: [player(0), player(1), player(2)],
            slits: Slits::default(),
            room: Room::new(0x57AD),
            ms: 0,
            mix: Mix::CHIP,
            body,
            rosin: 1.0,
            seed,
            jitter: Limb::new(0.0),
            rng: Rng::new(seed ^ 0xD5),
            beat: [0.0; 2],
            clipped: 0,
            blow: (0.0, 0),
            own: None,
            target: Mix::CHIP,
            touch: Touch::default(),
            scrambled: false,
            listens: Listens::default(),
            strings: [None; 3],
            improviser: None,
            learns: true,
            lark: false,
            gesture: Gesture::new(clock, 0),
            parted: false,
            part: None,
            pit: None,
            led: [[0.0; FRAME]; 3],
            sections: [(0, -0.75), (1, -0.35), (2, 0.1)].map(|(v, p)| Section::new(p, seed + 50 + v)),
            gain: 0.5,
        }
    }

    /// A stage with the whole score on the stands.
    pub fn with_tune(tune: &Tune, seed: u64) -> Self {
        let mut s = Self::new(tune.clock, seed);
        s.writes.clone_from(&tune.writes);
        let [low, high] = &tune.more;
        if !low.is_empty() {
            s.pit = Some(Pit::new(tune.clock, low.clone(), seed));
            s.part = Some(Score::new(tune.clock, high.clone()));
        }
        s
    }

    /// The low strings and the drum, if the piece has any.
    pub fn pit(&mut self) -> Option<&mut Pit> {
        self.pit.as_mut()
    }

    /// Hand over one more write. Writes must come in order of time, at least
    /// [`AHEAD`] milliseconds early for the bow to be ready.
    pub fn write(&mut self, w: Write) {
        self.writes.push(w);
        if self.writes.len() > 1 << 16 && self.taken[0] > 1 << 15 {
            let done = self.taken[0];
            self.writes.drain(..done);
            self.taken = [0, self.taken[1] - done];
        }
    }

    /// Go to a place in the score. The chip is told everything it would know there;
    /// strings and wood start at rest, so the first second after a jump is not the
    /// one that would have been heard.
    pub fn jump(&mut self, ms: u64) {
        let (writes, clock, seed) = (core::mem::take(&mut self.writes), self.clock, self.seed);
        let (body, rosin, gain, touch, listens) = (self.body, self.rosin, self.gain, self.touch, self.listens);
        let strings = self.strings;
        let more = [self.pit.take().map(|p| p.score), self.part.take()].map(|s| s.map(Score::into_writes));
        let parted = self.parted;
        let sizes = [0, 1, 2].map(|v| self.players[v].hand.size);
        let (lark, learns) = (self.lark, self.learns);
        *self = Stage { writes, gain, touch, listens, strings, lark, learns, parted, ..Stage::new(clock, seed) };
        self.rebuild(body, rosin);
        for (v, size) in sizes.into_iter().enumerate().filter(|s| s.1 != Size::Violin) {
            self.hand_over(v, size);
        }
        let [low, high] = more;
        self.pit = low.map(|w| Pit::new(clock, w, seed));
        self.part = high.map(|w| Score::new(clock, w));
        for score in self.pit.iter_mut().map(|p| &mut p.score).chain(&mut self.part) {
            score.jump(ms);
        }
        self.ms = ms;
        let cycle = (ms as f64 * clock.hz() / 1000.0) as u64;
        let n = self.writes.partition_point(|w| w.cycle < cycle);
        for w in &self.writes[..n] {
            // gates open again with the next note, not in the middle of this one
            let value = if w.reg % 7 == 4 && w.reg < 21 { w.value & 0xFE } else { w.value };
            self.ahead.store(w.reg, value);
        }
        self.chip.regs = self.ahead;
        self.chip.skip(ms * FRAME as u64);
        self.taken = [n; 2];
    }

    /// Change the wood or the rosin of all three instruments. The strings start anew.
    pub fn rebuild(&mut self, body: Body, rosin: f64) {
        if (body, rosin) == (self.body, self.rosin) {
            return;
        }
        (self.body, self.rosin) = (body, rosin);
        for v in 0..3 {
            self.hand_over(v, self.players[v].hand.size);
        }
    }

    /// Give player `v` a violin or a cello. The strings start anew. The choice of wood
    /// is the violins'; there is one cello.
    pub fn hand_over(&mut self, v: usize, size: Size) {
        let whole = match size {
            Size::Violin => self.body.whole(),
            Size::Viola => viola(),
            Size::Cello if self.body == Body::Rooted => rooted(ViolinPreset::cello()),
            Size::Cello => ViolinPreset::cello(),
        };
        let preset = bare(whole.clone(), self.rosin);
        let p = &mut self.players[v];
        p.hand.size = size;
        p.violin = Violin::new(&preset, self.seed + 10 + v as u64);
        p.hand.exchange();
        p.wood = Wood::new(&preset);
        p.ears = [(); 2].map(|()| (Air::of(&whole), Sympathy::of(&preset)));
    }

    /// Let the players improvise, in a state or as they like, or play what is
    /// written.
    pub fn improvise(&mut self, on: bool, state: Option<&'static State>) {
        if on != self.improviser.is_some() {
            self.improviser = on.then(|| Improviser::new(self.clock, self.seed));
        }
        if let Some(two) = &mut self.improviser {
            two.feel(state);
        }
    }

    /// The hand of player `v`.
    pub fn hand(&mut self, v: usize) -> &mut Bowing {
        &mut self.players[v].hand
    }

    /// What player `v` alone sent out in the last millisecond.
    pub fn solo(&self, v: usize) -> &[f64; FRAME] {
        &self.led[v]
    }

    /// Body in use.
    pub fn body(&self) -> Body {
        self.body
    }

    /// Milliseconds played.
    pub fn now(&self) -> u64 {
        self.ms
    }

    /// The mix as it is this millisecond.
    pub fn mix(&self) -> &Mix {
        &self.mix
    }

    /// What the chip has been told so far.
    pub fn registers(&self) -> &Registers {
        &self.chip.regs
    }

    /// Samples that had to be cut at full scale.
    pub fn clipped(&self) -> u64 {
        self.clipped
    }

    /// What player `v` is doing with the bow.
    pub fn bow(&self, v: usize) -> BowFrame {
        self.players[v].frame
    }

    /// Slips of player `v`'s string so far.
    pub fn slips(&self, v: usize) -> u64 {
        self.players[v].violin.slips()
    }

    /// Take the first violin's bow in hand, or give it back.
    pub fn take_bow(&mut self, hand: Option<Hand>) {
        self.own = hand.map(|h| {
            let limbs = self.own.map_or_else(|| [h.hz.log2(), 0.0, 0.0, h.contact].map(Limb::new), |(_, limbs)| limbs);
            (h, limbs)
        });
    }

    /// Turn player `v`'s bow round, as at the start of a note.
    pub fn turn(&mut self, v: usize) {
        self.players[v].hand.turn();
    }

    /// Pluck open string `s` of every violin (0 is G, 3 is E).
    pub fn pluck(&mut self, s: usize, size: f64) {
        for p in &mut self.players {
            for (_, strings) in &mut p.ears {
                strings.pluck(s, size);
            }
        }
    }

    /// Strike the bridge of the first violin: a blow of `force` newtons that lasts
    /// two milliseconds. The body rings whether or not anybody is playing.
    pub fn knock(&mut self, force: f64) {
        self.blow = (force, BLOW + RING);
    }

    /// Play one millisecond.
    pub fn render(&mut self, out: &mut [[f32; 2]; FRAME]) {
        const FOLLOW: f64 = 1.0 / 30.0;
        let (now, to) = (self.mix.values(), self.target.values());
        self.mix = Mix::from_values(core::array::from_fn(|i| {
            let v = now[i] + FOLLOW * (to[i] - now[i]);
            // a voice that is turned off shall become exactly silent
            if to[i] == 0.0 && v.abs() < 1e-5 { 0.0 } else { v }
        }));
        let mix = self.mix;
        let mut scene = mix.scene;
        if self.scrambled {
            if self.ms.is_multiple_of(25) {
                self.jitter.go(core::f64::consts::TAU * self.rng.uniform(), 0.012);
            }
            scene.phase += self.jitter.step();
        }

        // the hands read a little ahead
        let per_ms = self.clock.hz() / 1000.0;
        let soon = ((self.ms + AHEAD + 1) as f64 * per_ms) as u64;
        while let Some(w) = self.writes.get(self.taken[1]).filter(|w| w.cycle < soon) {
            self.ahead.store(w.reg, w.value);
            self.taken[1] += 1;
        }
        let mut read = [self.ahead; 3];
        if let Some(two) = &mut self.improviser {
            read = two.hear(&self.ahead);
        }
        if let Some(part) = &mut self.part {
            part.turn(self.ms);
            if self.parted {
                read = [part.ahead; 3];
            }
        }
        // it listens all the time, so that it is ready when it is asked
        let meant = self.gesture.read(&read[0]);
        if self.lark {
            read[0] = meant;
        }
        let mut dry = [[[0.0f32; 2]; FRAME]; 3];
        let told: [Heard; 3] = core::array::from_fn(|v| self.players[v].ear.heard());
        for (v, p) in self.players.iter_mut().enumerate() {
            let heard = match self.listens {
                Listens::Deaf => None,
                Listens::Itself => Some(told[v]),
                Listens::Another => Some(told[(v + 1) % 3]),
            };
            let slips = p.violin.slips();
            p.hand.on = self.strings[v];
            p.hand.learns = self.learns;
            p.frame = p.hand.step(&read[v], slips, &self.touch, heard);
            if let (0, Some((h, limbs))) = (v, &mut self.own) {
                limbs[0].go(h.hz.max(60.0).log2(), 0.003);
                limbs[1].go(h.speed, 0.025);
                limbs[2].go(h.force, 0.025);
                limbs[3].go(h.contact, 0.030);
                let [hz, speed, force, contact] = limbs.each_mut().map(Limb::step);
                let hz = 2f64.powf(hz);
                let z = string_weight(hz);
                p.frame = BowFrame {
                    pitch_hz: hz as f32,
                    speed: speed as f32,
                    force: (force.max(0.0) * flowing_force(hz, z, speed.abs().max(0.05), contact)) as f32,
                    contact: contact as f32,
                    string: z as f32,
                };
            }
            if mix.bow[v] > 0.0 {
                p.violin.render(p.frame, &mut dry[v]);
                // the instrument lies under the chin: the player hears the own string
                let meant = p.hand.meant();
                for s in &dry[v] {
                    p.ear.hear(0.5 * f64::from(s[0] + s[1]), meant);
                }
            }
        }

        let force = chip_force();
        let pit = self.pit.as_mut().map(|p| p.render(self.ms, mix.tutti > 0.0, &self.touch));
        // the sections play what their leaders played a millisecond ago
        let behind = (mix.tutti > 0.0).then(|| {
            let ms = self.ms;
            [0, 1, 2].map(|v| self.sections[v].play(ms, &self.led[v]))
        });
        let mut power = [0.0; 3];
        for (i, o) in out.iter_mut().enumerate() {
            let cycle = ((self.ms * FRAME as u64 + i as u64 + 1) as f64 * self.clock.hz() / RATE) as u64;
            while let Some(w) = self.writes.get(self.taken[0]).filter(|w| w.cycle < cycle) {
                self.chip.regs.store(w.reg, w.value);
                self.taken[0] += 1;
            }
            let chip = self.chip.sample();
            let volume = self.chip.regs.volume();
            let blow = self.blow;
            self.blow.1 = blow.1.saturating_sub(1);
            let mut sum = [0.0; 2];
            let mut hall = 0.0;
            for (v, p) in self.players.iter_mut().enumerate() {
                let voice = chip.voice[v] * volume;
                let mut push = mix.wood[v] * force * voice;
                if v == 0 && blow.1 > RING {
                    push += blow.0 * (core::f64::consts::PI * f64::from(blow.1 - RING) / f64::from(BLOW)).sin();
                }
                let rings = mix.wood[v] > 0.0 || v == 0 && blow.1 > 0;
                let pushed = if rings { p.wood.push(push) } else { [0.0; 2] };
                let mut ear = [0.0; 2];
                let mut air = [0.0; 2];
                for e in 0..2 {
                    let x = mix.bow[v] * f64::from(dry[v][i][e]) + 9.0 * pushed[e];
                    let (box_air, strings) = &mut p.ears[e];
                    air[e] = box_air.run(x);
                    let plate = if v == 0 { mix.plate } else { 1.0 };
                    // the open strings ring from the front as well: an open A would fill the
                    // silence that the two openings leave at 440 Hz
                    // a cello's share its bridge and sound through the body already
                    let along = if p.hand.size == Size::Cello { 0.0 } else { 0.75 };
                    ear[e] = plate * (x + along * strings.run(x + air[e]));
                }
                if v == 0 {
                    let y = self.slits.run(air[0], &scene);
                    ear[0] += y[0];
                    ear[1] += y[1];
                } else {
                    p.past.rotate_right(1);
                    p.past[0] = air[1];
                    ear[0] += air[0];
                    // the two holes of a cello lie further apart, as in ndarray
                    let apart = if p.hand.size == Size::Cello { 16 } else { 9 };
                    ear[1] += 0.5 * (p.past[apart] + air[1]);
                }
                // the chip speaks from the same place, but not through wood
                let beep = 0.30 * mix.chip[v] * voice;
                let side = [[0.95, 0.95], [1.1, 0.72], [0.72, 1.1]][v];
                // the second sits to the left, the third to the right, and their sound
                // reaches the other ear a little later
                let late = [[0, 0], [0, SEAT], [SEAT, 0]][v];
                p.seat.rotate_right(1);
                p.seat[0] = ear.map(|x| x + beep);
                for e in 0..2 {
                    sum[e] += side[e] * p.seat[late[e]][e];
                }
                hall += 0.5 * (ear[0] + ear[1]) + 0.6 * beep;
                self.led[v][i] = 0.5 * (ear[0] + ear[1]);
                let sent = air[0] + beep;
                p.seen.hear(sent, f64::from(p.frame.pitch_hz));
                power[v] += sent * sent;
            }
            if let Some(behind) = &behind {
                for o in behind.iter().map(|b| b[i]).chain(pit.as_ref().map(|p| p[i])) {
                    sum[0] += mix.tutti * o[0];
                    sum[1] += mix.tutti * o[1];
                    hall += 0.5 * mix.tutti * (o[0] + o[1]);
                }
            }
            let back = self.room.run(hall);
            for e in 0..2 {
                let y = self.gain * (sum[e] + 0.32 * mix.room * back[e]);
                if y.abs() > 1.0 {
                    self.clipped += 1;
                }
                o[e] = y.clamp(-1.0, 1.0) as f32;
            }
            // a band around the first octave and a half, where the comma beats
            let low = &mut self.beat;
            low[0] += 0.065 * (f64::from(o[0]) - low[0]);
            low[1] += 0.0016 * (low[0] * low[0] - low[1]);
        }
        for (p, e) in self.players.iter_mut().zip(power) {
            p.loud += 0.06 * ((e / FRAME as f64).sqrt() - p.loud);
        }
        self.ms += 1;
    }

    /// Everything the picture needs, measured and not guessed:
    ///
    /// `0` seconds, `1` world, `2..4` opening strengths, `4` phase, `5` distance of
    /// the openings in metres, `6`, `7` listener, `8` level of the low band,
    /// `9..12` chip envelopes, `12` clipped samples, `13` speed of sound,
    /// `14`, `15` predicted intensity at the listener's right ear for the first
    /// violin's fundamental, with and without the cross term.
    ///
    /// Then per player: pitch, bow speed, bow force, contact, slips, loudness, turns
    /// of the fundamental (whole and rest), and the partials of what it sends out.
    ///
    /// At the end, per player, the pitch its ear finds in its own sound, 0 if it finds
    /// none. The pitch above is only what the hand meant.
    pub fn look(&self, out: &mut [f32; LOOK]) {
        let m = &self.mix;
        let s = &m.scene;
        let hz = f64::from(self.players[0].frame.pitch_hz);
        let phase = s.phase + if self.scrambled { self.jitter.goal() } else { 0.0 };
        let [with, without] = s.intensity(hz, s.x + 0.085, s.z);
        let head = [
            self.ms as f64 / 1000.0,
            m.world,
            s.open[0],
            s.open[1],
            phase,
            s.spread * SPACING,
            s.x,
            s.z,
            self.beat[1].sqrt(),
            self.chip.level(0),
            self.chip.level(1),
            self.chip.level(2),
            self.clipped as f64,
            SOUND,
            with,
            without,
        ];
        for (o, v) in out.iter_mut().zip(head) {
            *o = v as f32;
        }
        for (p, o) in self.players.iter().zip(out[16..].as_chunks_mut::<LOOK_PLAYER>().0) {
            let f = &p.frame;
            let t = p.seen.turns;
            let row = [
                f.pitch_hz,
                f.speed,
                f.force,
                f.contact,
                p.violin.slips() as f32,
                p.loud as f32,
                t.trunc() as f32,
                t.fract() as f32,
            ];
            o[..8].copy_from_slice(&row);
            for k in 0..PARTIALS {
                let z = p.seen.partial(k);
                o[8 + 2 * k] = z.re as f32;
                o[9 + 2 * k] = z.im as f32;
            }
        }
        for (p, o) in self.players.iter().zip(&mut out[16 + 3 * LOOK_PLAYER..]) {
            let h = p.ear.heard();
            let sounds = h.sure && p.loud > 0.002;
            *o = if sounds { (f64::from(p.frame.pitch_hz) * 2f64.powf(h.cents / 1200.0)) as f32 } else { 0.0 };
        }
    }
}

/// Render STRADA I from the first to the last millisecond.
pub fn perform_circle(tune: &Tune, seed: u64, mut each: impl FnMut(&Stage, &[[f32; 2]; FRAME])) {
    let mut stage = Stage::with_tune(tune, seed);
    let mut out = [[0.0; 2]; FRAME];
    for ms in 0..(tune.seconds() * 1000.0) as u64 {
        let frame = ms as f64 * tune.clock.hz() / 1000.0 / tune.clock.frame() as f64;
        stage.target = circle_mix(frame);
        stage.lark = circle_lark(frame);
        stage.parted = circle_parted(frame);
        stage.render(&mut out);
        each(&stage, &out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circle::Fifths;
    use crate::tune::{Line, SAW, unclosed_circle};

    fn note() -> Tune {
        let line = Line::new(0, SAW, 5, &[(440.0, 60, 10)]);
        Tune::compile(Clock::Pal, &[line], &[(0, 15)], 100)
    }

    fn sound(stage: &mut Stage, ms: u64) -> Vec<[f32; 2]> {
        let mut out = [[0.0; 2]; FRAME];
        (0..ms)
            .flat_map(|_| {
                stage.render(&mut out);
                out
            })
            .collect()
    }

    #[test]
    fn a_performance_repeats_and_a_seed_matters_to_the_bow_only() {
        let bow = Mix { chip: [0.0; 3], bow: [1.0, 0.0, 0.0], ..Mix::CHIP };
        let run = |seed: u64, mix: Mix| {
            let mut s = Stage::with_tune(&note(), seed);
            (s.target, s.mix) = (mix, mix);
            sound(&mut s, 400)
        };
        assert_eq!(run(1, bow), run(1, bow));
        assert_ne!(run(1, bow), run(2, bow));
        assert_eq!(run(1, Mix::CHIP), run(2, Mix::CHIP));
        assert!(run(1, bow).iter().any(|s| s[0].abs() > 0.02));
    }

    #[test]
    fn writes_handed_over_late_sound_like_a_score() {
        let tune = note();
        let mix = Mix { bow: [0.7, 0.0, 0.0], wood: [0.5, 0.0, 0.0], ..Mix::CHIP };
        let mut whole = Stage::with_tune(&tune, 4);
        let mut live = Stage::new(Clock::Pal, 4);
        whole.target = mix;
        live.target = mix;
        let mut left = tune.writes.iter().peekable();
        for ms in 0..500u64 {
            // everything up to 40 ms from now
            let soon = ((ms + 40) as f64 * 985.248) as u64;
            while let Some(w) = left.next_if(|w| w.cycle < soon) {
                live.write(*w);
            }
            assert_eq!(sound(&mut whole, 1), sound(&mut live, 1), "{ms}");
        }
    }

    #[test]
    fn a_hand_on_the_bow_makes_the_string_speak_and_silence_when_it_rests() {
        let mut s = Stage::new(Clock::Pal, 4);
        s.target = Mix { bow: [1.0, 0.0, 0.0], ..Mix::CHIP };
        let level = |y: &[[f32; 2]]| (y.iter().map(|s| s[0] * s[0]).sum::<f32>() / y.len() as f32).sqrt();
        s.take_bow(Some(Hand { hz: 330.0, speed: 0.5, force: 1.0, contact: 0.15 }));
        sound(&mut s, 300);
        let loud = level(&sound(&mut s, 200));
        s.take_bow(Some(Hand { hz: 330.0, speed: 0.0, force: 0.0, contact: 0.15 }));
        sound(&mut s, 2500);
        assert!(loud > 0.01 && level(&sound(&mut s, 100)) < 0.01 * loud);
    }

    #[test]
    fn the_staging_moves_without_jumps() {
        let mut last = circle_mix(0.0).values();
        for f in 1..ACTS[8] * 4 {
            let now = circle_mix(f64::from(f) / 4.0).values();
            for (a, b) in now.iter().zip(&last) {
                assert!((a - b).abs() < 0.1, "frame {}", f / 4);
            }
            last = now;
        }
        assert_eq!(unclosed_circle(Fifths::Pure).frames, ACTS[8]);
    }

    #[test]
    fn the_rooted_violin_has_more_hair_and_more_wood_and_still_sings() {
        use crate::observe::{db, partial, rms};
        // a held G#4, its noise halfway between the partials and its low wood
        let hz = 415.3;
        let z = string_weight(hz);
        let play = |preset: ViolinPreset| {
            let mut violin = Violin::new(&bare(preset, 1.0), 3);
            let bow = BowFrame {
                pitch_hz: hz as f32,
                speed: 0.3,
                force: 1.15 * flowing_force(hz, z, 0.3, 0.11) as f32,
                contact: 0.11,
                string: z as f32,
            };
            let mut out = [[0.0; 2]; FRAME];
            let mut x = Vec::new();
            let mut slips = 0;
            for ms in 0..1_500 {
                if ms == 500 {
                    slips = violin.slips();
                }
                violin.render(bow, &mut out);
                x.extend(out.map(|s| f64::from(s[0])));
            }
            let held = &x[24_000..];
            let noise: f64 = (1..15)
                .flat_map(|k| [0.35, 0.5, 0.65].map(|d| partial(held, hz * (f64::from(k) + d)).norm().powi(2)))
                .sum();
            let first = partial(held, hz).norm();
            let whole = rms(held);
            ((violin.slips() - slips) as f64 / hz, db(noise.sqrt() / whole), db(first / whole))
        };
        let (old, new) = (play(ViolinPreset::golden()), play(rooted(ViolinPreset::golden_earth())));
        assert!((new.0 - 1.0).abs() < 0.03, "one slip a period, here {}", new.0);
        assert!(new.1 > old.1 + 3.0, "hair {} after {}", new.1, old.1);
        assert!(new.2 > old.2, "first partial {} after {}", new.2, old.2);
    }

    #[test]
    fn another_violin_in_the_middle_of_a_note_does_not_confuse_the_hand() {
        let tune = Tune::compile(Clock::Pal, &[Line::new(0, SAW, 10, &[(415.0, 300, 10)])], &[(0, 14)], 320);
        let mut s = Stage::with_tune(&tune, 5);
        let bow = Mix { chip: [0.0; 3], bow: [1.0, 0.0, 0.0], ..Mix::CHIP };
        (s.mix, s.target) = (bow, bow);
        sound(&mut s, 2_000);
        s.rebuild(Body::Golden, 1.5);
        // the old count of slips is higher than the new violin's for the next second
        sound(&mut s, 1_000);
        let hand = *s.hand(0).knows().to_bytes().iter().max().unwrap();
        assert!((90..=200).contains(&hand), "{hand}");
    }

    #[test]
    fn what_was_played_beforehand_is_what_they_would_have_played() {
        let tune = unclosed_circle(Fifths::Pure);
        let ms = |f: u32| (f64::from(f) * 1000.0 * tune.clock.frame() as f64 / tune.clock.hz()).floor() as u64;
        let span = circle_pit();
        let from = ms(span.start);
        // silent before, and heard from there on
        assert_eq!(circle_mix(f64::from(span.start)).tutti, 0.0);
        assert!(circle_mix(f64::from(span.start) + 2.0).tutti > 0.0);
        let tape = Stage::with_tune(&tune, 7).pit().unwrap().rehearse(from, from + 6_500);
        let play = |tape: Option<&[[i16; 2]]>| {
            let mut s = Stage::with_tune(&tune, 7);
            s.jump(from);
            if let Some(t) = tape {
                s.pit().unwrap().load(from, t);
            }
            let mix = Mix { tutti: 1.0, chip: [0.0; 3], bow: [0.0; 3], ..Mix::CHIP };
            (s.target, s.mix) = (mix, mix);
            sound(&mut s, 6_500)
        };
        let (live, taped) = (play(None), play(Some(&tape)));
        assert!(live.iter().any(|s| s[0].abs() > 0.05));
        assert!(live.iter().zip(&taped).all(|(a, b)| (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3));
    }

    #[test]
    fn a_thinned_body_keeps_the_strongest_of_every_band_and_what_all_of_them_send() {
        let all = ViolinPreset::golden().modes;
        let power = |m: &[ModeRow]| m.iter().map(|m| (m[2] * m[3]).powi(2)).sum::<f64>();
        for n in [12, 30, 60, 131] {
            let few = Body::Few(n).preset(1.0).modes;
            assert_eq!(few.len(), usize::from(n));
            assert!(few.iter().all(|f| all.iter().any(|a| a[..3] == f[..3])));
            assert!((power(&few) / power(&all) - 1.0).abs() < 1e-9);
        }
    }
}
