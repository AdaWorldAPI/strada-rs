//! Every change a listener makes, as a numbered action.
//!
//! An action is an ordinal and up to three numbers at a millisecond. Nothing else
//! reaches the stage, so piece, seed and the list of actions are the whole
//! performance and replay it sample by sample. This is the shape of A2UI's
//! `ActionInvoke` (behaviour by address, never a handler), kept free of its crates.

use crate::band::Band;
use crate::bow::{D, G, Size};
use crate::circle::Fifths;
use crate::compose::compose;
use crate::ear::Listens;
use crate::qualia::STATES;
use crate::sid::{Clock, Write};
use crate::stage::{Body, Hand, LOOK, Mix, Stage, circle_lark, circle_mix, circle_parted, circle_pit};
use crate::tune::{Tune, long_notes, two_tones, unclosed_circle};
use crate::{FRAME, aperture::Scene};

/// What is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// STRADA I with pure fifths.
    Circle,
    /// STRADA I with tempered fifths, the control.
    Closed,
    /// Long notes for listening to one cause at a time.
    Long,
    /// The comma alone.
    Comma,
    /// The comma's control.
    Unison,
    /// Writes arrive from outside while it plays.
    Live,
    /// The comma between an open D string and a G string stopped a fifth up.
    Strings,
    /// Its control.
    StringsClosed,
    /// The piece of one of the musical states.
    State(u8),
    /// Piano, organ, flute and strings under a sequencer, see [`crate::band`].
    Band,
}

impl Piece {
    /// Number of [`Piece::Band`].
    pub const BAND: usize = 64;

    /// The piece with this number. From 8 on they are those of `qualia::STATES`.
    pub fn at(n: usize) -> Option<Piece> {
        const FIRST: [Piece; 8] = [
            Piece::Circle,
            Piece::Closed,
            Piece::Long,
            Piece::Comma,
            Piece::Unison,
            Piece::Live,
            Piece::Strings,
            Piece::StringsClosed,
        ];
        if n == Self::BAND {
            return Some(Piece::Band);
        }
        let state = || n.checked_sub(FIRST.len()).filter(|k| *k < STATES.len()).map(|k| Piece::State(k as u8));
        FIRST.get(n).copied().or_else(state)
    }

    fn tune(self, seed: u64) -> Option<Tune> {
        match self {
            Piece::Circle => Some(unclosed_circle(Fifths::Pure)),
            Piece::Closed => Some(unclosed_circle(Fifths::Tempered)),
            Piece::Long => Some(long_notes()),
            Piece::Comma => Some(two_tones(Fifths::Pure, 220.0, 10)),
            Piece::Unison => Some(two_tones(Fifths::Tempered, 220.0, 10)),
            Piece::Strings => Some(two_tones(Fifths::Pure, D.open, 14)),
            Piece::StringsClosed => Some(two_tones(Fifths::Tempered, D.open, 14)),
            Piece::Live | Piece::Band => None,
            Piece::State(k) => Some(compose(STATES.get(usize::from(k))?, seed)),
        }
    }
}

/// Actions by ordinal. The position in [`Action::ALL`] is the address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Give every control back to the staging.
    Release,
    /// Levels of chip, wood and bow.
    Levels,
    /// Which body (0 golden, 1 earthy, 2 locked, 3 rooted, more: golden with so many resonances) and how much rosin.
    Body,
    /// Factors on bow force and speed, shift of the contact point.
    Touch,
    /// How far the two openings are open.
    Openings,
    /// Phase between them in radians; second number not 0 scrambles it.
    Phase,
    /// How many times wider than on a violin they stand.
    Spread,
    /// Where the listener stands, in metres.
    Listener,
    /// The instrument's front against its openings.
    Front,
    /// Bow in hand: pitch, speed, force.
    Hand,
    /// Hand the bow back.
    HandBack,
    /// Pluck an open string: which, how hard.
    Pluck,
    /// Strike the bridge with a force.
    Knock,
    /// Turn the first bow round.
    Turn,
    /// Unsteadiness of the players.
    Sway,
    /// Room.
    Room,
    /// Which ear steadies the hands: 0 none, 1 the own, 2 another player's.
    Ear,
    /// Whether the first two players phrase and invent (0 or 1), and in which
    /// state of `qualia::STATES`, counted from 1; 0 is none.
    Improvise,
    /// Write on the sequencer's page: line, step, key (0 silence, 1 goes on).
    Step,
    /// A player of the band: who, level, and which part of its notes (0 all, 1 the
    /// beginning, 2 the rest).
    Player,
    /// Organ stops, a bit each; second number not 0 has them drawn bar by bar.
    Stops,
    /// Beats a minute.
    Tempo,
    /// Steps to repeat: first, one after the last, and silence before they begin again.
    Span,
    /// The notes on the stand: a concert of `score::CONCERTS` from 1, or 0, an empty page.
    Score,
    /// Go on from this step.
    Place,
    /// Play by what the score means (1), or as it is written (0).
    Understand,
    /// The choir's mouth: jaw, pursed and wide, each 0 to 1. With a jaw below 0 the music
    /// opens it again.
    Mouth,
    /// A new piece for the choir: its number, how glad and how awake it is, each 0 to 1.
    Impromptu,
    /// How strings are plucked: height -1 to 1 and turn 0 to 1 on the sphere of [`crate::company::Plane`].
    Plane,
    /// Strings that swing in two directions have to settle for one.
    Decide,
    /// What guitarists do for every note, a number in [`crate::guitar::Way::ALL`], or -1 for what the piece wants.
    Way,
    /// A new solo: its number, and how daring it is, 0 to 1.
    Solo,
}

impl Action {
    /// Actions in the order of their addresses.
    pub const ALL: [Action; 32] = [
        Action::Release,
        Action::Levels,
        Action::Body,
        Action::Touch,
        Action::Openings,
        Action::Phase,
        Action::Spread,
        Action::Listener,
        Action::Front,
        Action::Hand,
        Action::HandBack,
        Action::Pluck,
        Action::Knock,
        Action::Turn,
        Action::Sway,
        Action::Room,
        Action::Ear,
        Action::Improvise,
        Action::Step,
        Action::Player,
        Action::Stops,
        Action::Tempo,
        Action::Span,
        Action::Score,
        Action::Place,
        Action::Understand,
        Action::Mouth,
        Action::Impromptu,
        Action::Plane,
        Action::Decide,
        Action::Way,
        Action::Solo,
    ];
}

#[derive(Clone, Copy, Debug, Default)]
struct Held {
    levels: Option<[f64; 3]>,
    open: Option<[f64; 2]>,
    phase: Option<f64>,
    spread: Option<f64>,
    listener: Option<[f64; 2]>,
    front: Option<f64>,
    room: Option<f64>,
}

/// Runs a piece, its staging and the listener's actions.
pub struct Director {
    /// The stage.
    pub stage: Stage,
    piece: Piece,
    held: Held,
    length: u64,
    band: Option<Box<Band>>,
}

impl Director {
    /// Put a piece on the stage.
    pub fn new(piece: Piece, seed: u64) -> Self {
        let tune = piece.tune(seed);
        let mut stage = tune.as_ref().map_or_else(|| Stage::new(Clock::Pal, seed), |t| Stage::with_tune(t, seed));
        if matches!(piece, Piece::Strings | Piece::StringsClosed) {
            stage.strings = [None, Some(G), Some(D)];
        }
        if piece == Piece::Live {
            // the game's third voice goes down to 55 Hz
            stage.hand_over(2, Size::Cello);
            stage.hand(2).bear = true;
        }
        if matches!(piece, Piece::Circle | Piece::Closed) {
            // the chip's bass lies where a viola has its dark strings
            stage.hand_over(2, Size::Viola);
        }
        if matches!(piece, Piece::Comma | Piece::Unison) {
            // two long tones side by side show every roughness, and a cello is at home there
            stage.hand_over(1, Size::Cello);
            stage.hand_over(2, Size::Cello);
        }
        if matches!(piece, Piece::State(_) | Piece::Comma | Piece::Unison | Piece::Strings | Piece::StringsClosed) {
            // these were liked as they are
            stage.rebuild(Body::Golden, 1.0);
            stage.learns = false;
        }
        let length = tune.map_or(u64::MAX, |t| (t.seconds() * 1000.0) as u64);
        let band = (piece == Piece::Band).then(|| Box::new(Band::new(seed)));
        Director { stage, piece, held: Held::default(), length, band }
    }

    /// The milliseconds in which the low strings and the drum of this piece are heard. They
    /// can be played beforehand, see [`crate::orchestra::Pit::rehearse`].
    pub fn pit_span(&self) -> core::ops::Range<u64> {
        if !matches!(self.piece, Piece::Circle | Piece::Closed) {
            return 0..0;
        }
        let span = circle_pit();
        let ms = |f: u32| (f64::from(f) * 1000.0 * Clock::Pal.frame() as f64 / Clock::Pal.hz()) as u64;
        ms(span.start)..ms(span.end)
    }

    /// Length in milliseconds; `u64::MAX` for a live piece.
    pub fn length(&self) -> u64 {
        self.length
    }

    /// Continue from another place.
    pub fn jump(&mut self, ms: u64) {
        if let Some(b) = &mut self.band {
            return b.jump(ms);
        }
        self.stage.jump(ms.min(self.length));
    }

    /// Milliseconds played.
    pub fn now(&self) -> u64 {
        self.band.as_ref().map_or_else(|| self.stage.now(), |b| b.now())
    }

    /// The band, if it plays.
    pub fn band(&mut self) -> Option<&mut Band> {
        self.band.as_deref_mut()
    }

    /// Everything the picture needs, see [`Stage::look`].
    pub fn look(&self, out: &mut [f32; LOOK]) {
        match &self.band {
            Some(b) => b.look(out),
            None => self.stage.look(out),
        }
    }

    /// Carry out the action at address `ordinal`. Unknown addresses and numbers that
    /// are none are refused.
    pub fn act(&mut self, ordinal: usize, a: f64, b: f64, c: f64) -> bool {
        let Some(action) = Action::ALL.get(ordinal) else { return false };
        if ![a, b, c].iter().all(|v| v.is_finite()) {
            return false;
        }
        let unit = |v: f64| v.clamp(0.0, 1.0);
        if let Some(band) = &mut self.band {
            let [n, m, k] = [a, b, c].map(|v| v.max(0.0) as usize);
            match action {
                Action::Step => return band.write(n, m, k.min(255) as u8),
                Action::Player => band.level(n, b, k),
                Action::Stops => band.stops(n.min(65_535) as u16, b != 0.0),
                Action::Tempo => band.tempo(a),
                Action::Span => band.span(n, m, k),
                Action::Place => band.place(n),
                Action::Understand => band.understand(a != 0.0),
                Action::Impromptu => band.impromptu(n as u64, crate::impromptu::Mood { glad: b, awake: c }),
                Action::Plane => band.plane(crate::company::Plane { height: a, turn: b }),
                Action::Decide => band.decide(),
                Action::Way => {
                    band.way((a >= 0.0).then(|| crate::guitar::Way::ALL.get(n).copied()).flatten());
                }
                Action::Solo => band.solo(n as u64, b),
                Action::Mouth => band.mouth((a >= 0.0).then_some(crate::company::Mouth { jaw: a, pursed: b, wide: c })),
                Action::Score if n == 0 => band.clear(),
                Action::Score => band.concert(n - 1),
                Action::Room => band.room(a),
                _ => {}
            }
            return true;
        }
        match action {
            Action::Release => {
                self.held = Held::default();
                self.stage.touch = Default::default();
                self.stage.scrambled = false;
                self.stage.listens = Listens::default();
                self.stage.take_bow(None);
            }
            Action::Levels => self.held.levels = Some([unit(a), unit(b), unit(c)]),
            Action::Body => {
                let body = match a.clamp(0.0, 131.0) as u8 {
                    0 => Body::Golden,
                    1 => Body::Earthy,
                    2 => Body::Locked,
                    3 => Body::Rooted,
                    n => Body::Few(n),
                };
                self.stage.rebuild(body, b.clamp(0.0, 3.0));
            }
            Action::Touch => {
                self.stage.touch.force = a.clamp(0.1, 4.0);
                self.stage.touch.speed = b.clamp(0.1, 2.0);
                self.stage.touch.contact = c.clamp(-0.06, 0.06);
            }
            Action::Openings => self.held.open = Some([unit(a), unit(b)]),
            Action::Phase => {
                self.held.phase = Some(a.rem_euclid(core::f64::consts::TAU));
                self.stage.scrambled = b != 0.0;
            }
            Action::Spread => self.held.spread = Some(a.clamp(1.0, 24.0)),
            Action::Listener => self.held.listener = Some([a.clamp(-6.0, 6.0), b.clamp(0.3, 8.0)]),
            Action::Front => self.held.front = Some(unit(a)),
            Action::Hand => {
                let contact = 0.155;
                let hand =
                    Hand { hz: a.clamp(190.0, 1600.0), speed: b.clamp(-2.5, 2.5), force: c.clamp(0.0, 6.0), contact };
                self.stage.take_bow(Some(hand));
            }
            Action::HandBack => self.stage.take_bow(None),
            Action::Pluck => self.stage.pluck(a.max(0.0) as usize, b.clamp(0.0, 0.3)),
            Action::Knock => self.stage.knock(a.clamp(0.0, 30.0)),
            Action::Turn => self.stage.turn(0),
            Action::Sway => self.stage.touch.sway = a.clamp(0.0, 3.0),
            Action::Improvise => {
                let state = (b >= 1.0).then(|| STATES.get(b as usize - 1)).flatten();
                self.stage.improvise(a != 0.0, state);
            }
            Action::Room => self.held.room = Some(unit(a)),
            // for the band alone
            Action::Step
            | Action::Player
            | Action::Stops
            | Action::Tempo
            | Action::Span
            | Action::Score
            | Action::Place
            | Action::Understand
            | Action::Mouth
            | Action::Impromptu
            | Action::Plane
            | Action::Decide
            | Action::Way
            | Action::Solo => {}
            Action::Ear => {
                self.stage.listens = [Listens::Deaf, Listens::Itself, Listens::Another][(a.max(0.0) as usize).min(2)]
            }
        }
        true
    }

    /// One more write for a live piece.
    pub fn write(&mut self, w: Write) {
        self.stage.write(w);
    }

    /// Play one millisecond.
    pub fn render(&mut self, out: &mut [[f32; 2]; FRAME]) {
        if let Some(band) = &mut self.band {
            return band.render(out);
        }
        let ms = self.stage.now() as f64;
        let frame = ms * Clock::Pal.hz() / 1000.0 / Clock::Pal.frame() as f64;
        let wide = Scene { spread: 12.0, ..Scene::default() };
        let mut m = match self.piece {
            Piece::Circle | Piece::Closed => circle_mix(frame),
            Piece::Long => Mix {
                chip: [0.0; 3],
                bow: [1.0, 0.5, 0.0],
                plate: 0.35,
                room: 0.5,
                scene: wide,
                world: 0.9,
                ..Mix::CHIP
            },
            Piece::Comma | Piece::Unison | Piece::Strings | Piece::StringsClosed => {
                // cellos are louder
                let bow = if matches!(self.piece, Piece::Comma | Piece::Unison) { 0.65 } else { 1.0 };
                Mix { chip: [0.15; 3], bow: [0.0, bow, bow], room: 0.8, world: 1.0, ..Mix::CHIP }
            }
            Piece::State(_) => Mix {
                chip: [0.0; 3],
                bow: [1.0, 0.75, 0.8],
                room: 1.4,
                world: 1.0,
                scene: Scene { spread: 6.0, ..Scene::default() },
                ..Mix::CHIP
            },
            Piece::Live | Piece::Band => Mix { bow: [1.0, 0.0, 0.0], chip: [0.0, 0.7, 0.9], scene: wide, ..Mix::CHIP },
        };
        let circle = matches!(self.piece, Piece::Circle | Piece::Closed);
        self.stage.lark = circle && circle_lark(frame);
        self.stage.parted = circle && circle_parted(frame);
        let h = &self.held;
        if let Some([chip, wood, bow]) = h.levels {
            // a performer that the staging keeps silent stays silent
            let speaks = [0, 1, 2].map(|v| f64::from(u8::from(m.chip[v] + m.wood[v] + m.bow[v] > 0.02)));
            m.chip = speaks.map(|s| s * chip);
            m.wood = speaks.map(|s| s * wood);
            m.bow = speaks.map(|s| s * bow);
        }
        let s = &mut m.scene;
        s.open = h.open.unwrap_or(s.open);
        s.phase = h.phase.unwrap_or(s.phase);
        s.spread = h.spread.unwrap_or(s.spread);
        [s.x, s.z] = h.listener.unwrap_or([s.x, s.z]);
        m.plate = h.front.unwrap_or(m.plate);
        m.room = h.room.unwrap_or(m.room);
        self.stage.target = m;
        self.stage.render(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_states_keep_their_violins_also_after_a_jump() {
        let mut d = Director::new(Piece::State(0), 7);
        d.jump(3_000);
        assert!(d.stage.body() == Body::Golden && !d.stage.learns);
        let d = Director::new(Piece::Circle, 7);
        assert!(d.stage.body() == Body::Rooted && d.stage.learns);
    }

    type Deed = (u64, usize, [f64; 3]);

    fn run(seed: u64, deeds: &[Deed]) -> Vec<[f32; 2]> {
        let mut d = Director::new(Piece::Long, seed);
        let mut out = [[0.0; 2]; FRAME];
        (0..900)
            .flat_map(|ms| {
                for &(_, o, [a, b, c]) in deeds.iter().filter(|x| x.0 == ms) {
                    assert!(d.act(o, a, b, c));
                }
                d.render(&mut out);
                out
            })
            .collect()
    }

    #[test]
    fn piece_seed_and_actions_are_the_whole_performance() {
        let deeds: [Deed; 5] = [
            (100, 3, [1.4, 1.0, -0.02]),
            (300, 7, [0.8, 2.0, 0.0]),
            (500, 11, [2.0, 0.05, 0.0]),
            (600, 12, [5.0, 0.0, 0.0]),
            (700, 5, [3.1, 0.0, 0.0]),
        ];
        assert_eq!(run(3, &deeds), run(3, &deeds));
        // every single action is heard
        for i in 0..deeds.len() {
            let mut less = deeds.to_vec();
            less.remove(i);
            assert_ne!(run(3, &deeds), run(3, &less), "action {i} did nothing");
        }
    }

    #[test]
    fn strange_addresses_and_numbers_are_refused() {
        let mut d = Director::new(Piece::Long, 1);
        assert!(!d.act(99, 0.0, 0.0, 0.0) && !d.act(6, f64::NAN, 0.0, 0.0));
        let mut out = [[0.0; 2]; FRAME];
        for o in 0..Action::ALL.len() {
            for v in [-1e9, 1e9] {
                assert!(d.act(o, v, v, v));
                for _ in 0..20 {
                    d.render(&mut out);
                    assert!(out.iter().flatten().all(|v| v.is_finite()));
                }
            }
        }
    }

    #[test]
    fn after_a_jump_the_same_music_goes_on() {
        let mut d = Director::new(Piece::Circle, 7);
        d.jump(95_000);
        let mut out = [[0.0; 2]; FRAME];
        for _ in 0..3000 {
            d.render(&mut out);
        }
        // act V: both tones of the comma are in the registers
        let r = d.stage.registers();
        assert_eq!((r.word(1), r.word(2)), (Clock::Pal.word(223.001_518), Clock::Pal.word(220.0)));
        assert_eq!(d.stage.now(), 98_000);
    }

    #[test]
    fn on_two_strings_the_fourth_partial_of_the_comma_stands_still() {
        use crate::observe::beating;
        let depth = |piece: Piece, base: f64| {
            let mut d = Director::new(piece, 7);
            d.act(15, 0.0, 0.0, 0.0);
            d.act(1, 0.0, 0.0, 1.0);
            let mut out = [[0.0; 2]; FRAME];
            let mut x = Vec::new();
            for ms in 0..8_000 {
                d.render(&mut out);
                if ms >= 2_000 {
                    x.extend(out.iter().map(|s| f64::from(s[0])));
                }
            }
            let comma = base * (531_441.0 / 524_288.0 - 1.0);
            [1.0, 4.0].map(|k| beating(&x, k * (base + 0.5 * comma), 0.8 * k * comma, 1.2 * k * comma).1)
        };
        let (same, two) = (depth(Piece::Comma, 220.0), depth(Piece::Strings, D.open));
        assert!(same[0] > 0.4 && same[1] > 0.3, "{same:?}");
        assert!(two[0] > 0.4 && two[1] < 0.1, "{two:?}");
    }

    #[test]
    fn the_games_bass_is_a_cello() {
        let mut d = Director::new(Piece::Live, 7);
        let word = Clock::Pal.word(82.4);
        for (reg, value) in [(24, 15), (14, word as u8), (15, (word >> 8) as u8), (19, 0x12), (20, 0xF8), (18, 0x21)] {
            d.write(Write { cycle: 40_000, reg, value });
        }
        d.act(Action::Levels as usize, 0.0, 0.0, 1.0);
        let mut out = [[0.0; 2]; FRAME];
        let x: Vec<f64> = (0..1_500)
            .flat_map(|_| {
                d.render(&mut out);
                out.map(|s| f64::from(s[0]))
            })
            .collect();
        // E2 sounds where it is written: its partials are there, and tones between are not
        let at = |hz: f64| crate::observe::partial(&x[24_000..], hz).norm();
        for k in [1.0, 3.0] {
            assert!(at(82.4 * k) > 8.0 * at(82.4 * (k + 0.5)), "partial {k}");
        }
    }
}
