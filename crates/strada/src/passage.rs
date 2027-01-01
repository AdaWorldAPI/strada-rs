//! A passage as a graph, and practising it.
//!
//! The knots are the notes in order, each with its place in time, its pitch and
//! whether the bow was set for it. One edge leads from every note to the next. A
//! second kind leads back to where the same figure was played before, at whatever
//! pitch. Every knot remembers what the hand has to do differently there.
//!
//! [`Passage::practise`] is one pass: play, listen to oneself with the same ear that
//! listened to the recording, compare note by note, adjust. What was learned on a
//! figure is handed to its later returns. Nothing general about playing is learned,
//! only this passage; whether it helps is decided by a take with another seed.

use crate::aperture::{Air, Sympathy};
use crate::bow::{AHEAD, Bowing, Muscle, Touch};
use crate::ear::Ear;
use crate::graph;
use crate::lift::{HOP, LEAD, Sung, Track};
use crate::observe::cents;
use crate::sid::{Clock, Registers, Write};
use crate::stage::Body;
use crate::{FRAME, RATE};
use causal_edge::edge::InferenceType;
use causal_edge::{CausalEdge64, CausalMask, Orientation, PlasticityState};
use lance_graph_contract::canonical_node::NodeRow;
use ndarray::hpc::audio::bowed::{BowFrame, Violin};

/// What the hand has learned for one note.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Memory {
    /// Finger, in cents.
    pub cents: f32,
    /// Loudness, in dB.
    pub level: f32,
    /// Start of the stroke, in ms; negative is earlier.
    pub start: f32,
}

/// One note.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Knot {
    /// First look and the one after the last.
    pub span: [usize; 2],
    /// Pitch as a MIDI number.
    pub midi: f32,
    /// The bow is set here; otherwise only the finger changes.
    pub stroke: bool,
    /// The knot of an earlier passage with the same figure, if there is one.
    pub same: Option<usize>,
    /// What was learned.
    pub memory: Memory,
    /// Distance from the recording at the last hearing; 0 is the same, 1 is a
    /// quarter tone or 6 dB off all the time.
    pub off: f32,
}

/// Notes in order with their memories.
#[derive(Clone, Debug)]
pub struct Passage {
    /// The recording.
    pub track: Track,
    /// Its notes.
    pub knots: Vec<Knot>,
    /// What her bow arm knows of this violin when she begins to play.
    pub hand: [u8; Muscle::BYTES],
}

/// What she played, heard by herself, and how the bow went.
#[derive(Clone, Debug)]
pub struct Take {
    /// Samples at 48 kHz.
    pub sound: Vec<f32>,
    /// Heard with the ear that heard the recording.
    pub track: Track,
    /// The bow every 10 ms.
    pub bow: Vec<BowFrame>,
    /// What her bow arm knows when she has played it.
    pub hand: [u8; Muscle::BYTES],
}

/// Notes that have to agree before two figures are called the same.
const FIGURE: usize = 5;

fn midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

fn median(mut v: Vec<f32>) -> Option<f32> {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied()
}

impl Passage {
    /// Take a track apart into notes.
    pub fn new(track: Track) -> Self {
        let sung = &track.sung;
        let mut knots: Vec<Knot> = Vec::new();
        let mut t = 0;
        while t < sung.len() {
            if sung[t].hz <= 0.0 {
                t += 1;
                continue;
            }
            let first = t;
            let mut at = midi(sung[t].hz);
            t += 1;
            // as long as the pitch stays near its own slow mean and no stroke begins
            while t < sung.len() && sung[t].hz > 0.0 && !sung[t].stroke {
                let here = midi(sung[t].hz);
                let leaves = (here - at).abs() > 0.7;
                // a single wild look is not a note
                if leaves && sung.get(t + 2).is_none_or(|s| s.hz <= 0.0 || (midi(s.hz) - at).abs() > 0.7) {
                    break;
                }
                if !leaves {
                    at += 0.12 * (here - at);
                }
                t += 1;
            }
            let pitch = median(sung[first..t].iter().map(|s| midi(s.hz)).collect()).unwrap_or(at);
            let stroke = sung[first].stroke || first == 0 || sung[first - 1].hz <= 0.0;
            match knots.last_mut() {
                // too short to be a note of its own: part of the glide before it
                Some(k) if t - first < 4 && !stroke && k.span[1] == first => k.span[1] = t,
                _ => knots.push(Knot { span: [first, t], midi: pitch, stroke, ..Knot::default() }),
            }
        }
        let same: Vec<_> = (0..knots.len()).map(|i| earlier(&knots, i)).collect();
        for (k, s) in knots.iter_mut().zip(same) {
            k.same = s;
        }
        Passage { track, knots, hand: [0; Muscle::BYTES] }
    }

    /// The notes of a stretch of looks, as a passage of its own.
    pub fn cut(track: &Track, from: usize, to: usize) -> Self {
        let to = to.min(track.sung.len());
        let from = from.min(to);
        Passage::new(Track { sung: track.sung[from..to].to_vec(), picture: Vec::new() })
    }

    /// The line with everything that was learned, as writes for one chip voice.
    pub fn tune(&self, clock: Clock) -> Vec<Write> {
        self.track_to_play().tune(clock, 0)
    }

    /// The line with everything that was learned.
    pub(crate) fn track_to_play(&self) -> Track {
        let mut sung = self.track.sung.clone();
        for s in &mut sung {
            s.stroke = false;
        }
        for (i, k) in self.knots.iter().enumerate() {
            let m = &k.memory;
            for s in &mut sung[k.span[0]..k.span[1]] {
                s.hz *= 2f32.powf(m.cents / 1200.0);
                s.level += m.level;
            }
            if k.stroke {
                // earlier or later, but never into the middle of a neighbour
                let low = if i > 0 { (self.knots[i - 1].span[0] + 3) as i64 } else { 0 };
                let at = (k.span[0] as i64 + (m.start / 10.0).round() as i64)
                    .clamp(low.min(k.span[0] as i64), k.span[1] as i64 - 2);
                let at = at.max(0) as usize;
                // the finger comes with the bow
                let note = sung[k.span[0]];
                for s in &mut sung[at.min(k.span[0])..k.span[0]] {
                    *s = Sung { stroke: false, ..note };
                }
                if let Some(s) = sung.get_mut(at) {
                    s.stroke = true;
                }
            }
        }
        Track { sung, picture: Vec::new() }
    }

    /// Play it with the bow and listen to the result. Hand, ear, violin and the air in
    /// it, as on the stage, but without chip, room and the other two players.
    pub fn play(&self, seed: u64) -> Take {
        let writes = self.tune(Clock::Pal);
        let mut next = writes.iter().peekable();
        let (mut hand, mut ear) = (Bowing::new(Clock::Pal, 0, seed), Ear::default());
        hand.recall(&self.hand);
        let mut violin = Violin::new(&Body::default().preset(1.0), seed + 10);
        let (mut air, mut strings) = (Air::default(), Sympathy::default());
        let (mut regs, touch) = (Registers::default(), Touch::default());
        let mut out = [[0.0; 2]; FRAME];
        let ms = LEAD + (self.track.sung.len() * HOP * 1000 / RATE as usize) as u64;
        let mut sound = Vec::with_capacity(ms as usize * FRAME);
        let mut bow = Vec::with_capacity(self.track.sung.len());
        for t in 0..ms {
            let soon = ((t + AHEAD + 1) as f64 * Clock::Pal.hz() / 1000.0) as u64;
            while let Some(w) = next.next_if(|w| w.cycle < soon) {
                regs.store(w.reg, w.value);
            }
            let frame = hand.step(&regs, violin.slips(), &touch, Some(ear.heard()));
            if t >= LEAD && (t - LEAD).is_multiple_of(10) {
                bow.push(frame);
            }
            violin.render(frame, &mut out);
            let meant = hand.meant();
            for s in &out {
                let x = 0.5 * f64::from(s[0] + s[1]);
                ear.hear(x, meant);
                let y = x + air.run(x);
                sound.push((y + 0.75 * strings.run(y)) as f32);
            }
        }
        sound.drain(..LEAD as usize * FRAME);
        let track = Track::of(&sound);
        Take { sound, track, bow, hand: hand.knows().to_bytes() }
    }

    /// Compare a take with the recording. Returns the mean distance over all looks
    /// and for every knot what was off: cents, dB, ms and the distance.
    fn compare(&self, mine: &Track) -> (f32, Vec<(Memory, f32)>) {
        let (a, b) = (&self.track.sung, &mine.sung);
        // loudness is relative: the same middle for both
        let middle = |x: &[Sung]| median(x.iter().filter(|s| s.hz > 0.0).map(|s| s.level).collect()).unwrap_or(0.0);
        let (la, lb) = (middle(a), middle(b));
        let off = |t: usize| -> f32 {
            let (Some(x), Some(y)) = (a.get(t), b.get(t)) else { return 0.0 };
            match (x.hz > 0.0, y.hz > 0.0) {
                (false, _) => 0.0,
                (true, false) => 2.0,
                _ => {
                    let c = cents(f64::from(y.hz), f64::from(x.hz)).abs() as f32;
                    let l = ((y.level - lb) - (x.level - la)).abs();
                    0.5 * ((c / 50.0).min(2.0) + (l / 6.0).min(2.0))
                }
            }
        };
        let (mut sum, mut n) = (0.0, 0);
        let notes = self
            .knots
            .iter()
            .map(|k| {
                let [from, to] = k.span;
                let all: f32 = (from..to).map(off).sum();
                sum += all;
                n += to - from;
                // the middle of the note says how high and how loud
                let edge = ((to - from) / 5).min(6);
                let core = || (from + edge..to - edge).filter_map(|t| Some((a.get(t)?, b.get(t)?)));
                let pitch = core()
                    .filter(|(_, y)| y.hz > 0.0)
                    .map(|(x, y)| cents(f64::from(y.hz), f64::from(x.hz)) as f32)
                    .filter(|c| c.abs() < 70.0);
                let level = core().filter(|(_, y)| y.hz > 0.0).map(|(x, y)| (y.level - lb) - (x.level - la));
                // when the note has come up to 6 dB below its own loudest
                let rise = |x: &[Sung]| {
                    let w = x.get(from.saturating_sub(4)..to.min(x.len()))?;
                    let top = w.iter().map(|s| s.level).fold(f32::MIN, f32::max);
                    w.iter().position(|s| s.level > top - 6.0)
                };
                let start = match (k.stroke, rise(a), rise(b)) {
                    (true, Some(x), Some(y)) => 10.0 * (y as f32 - x as f32),
                    _ => 0.0,
                };
                let m = Memory {
                    cents: median(pitch.collect()).unwrap_or(0.0),
                    level: median(level.collect()).unwrap_or(0.0),
                    start,
                };
                (m, all / (to - from).max(1) as f32)
            })
            .collect();
        (sum / n.max(1) as f32, notes)
    }

    /// How far a take with this seed is from the recording, without learning from it.
    pub fn distance(&self, seed: u64) -> f32 {
        self.compare(&self.play(seed).track).0
    }

    /// How far a take of something else is from this recording.
    pub fn against(&self, take: &Take) -> f32 {
        self.compare(&take.track).0
    }

    /// One pass: play, listen, adjust every note. Returns the distance before the
    /// adjustment. `hand_on` gives what was learned to later returns of a figure that
    /// were not practised yet.
    pub fn practise(&mut self, seed: u64, hand_on: bool) -> f32 {
        self.lesson(seed, hand_on).0
    }

    /// The same, and what was wrong at each note.
    fn lesson(&mut self, seed: u64, hand_on: bool) -> (f32, Vec<Memory>) {
        const STEP: f32 = 0.5;
        let take = self.play(seed);
        let (distance, notes) = self.compare(&take.track);
        // the arm keeps what it felt
        self.hand = take.hand;
        for (k, (wrong, off)) in self.knots.iter_mut().zip(&notes) {
            k.off = *off;
            let m = &mut k.memory;
            m.cents = (m.cents - STEP * wrong.cents).clamp(-40.0, 40.0);
            m.level = (m.level - STEP * wrong.level).clamp(-15.0, 15.0);
            m.start = (m.start - STEP * wrong.start).clamp(-60.0, 60.0);
        }
        if hand_on {
            for i in 0..self.knots.len() {
                if let Some(j) = self.knots[i].same {
                    // two hearings of the same figure say more than one
                    let (a, b) = (self.knots[j].memory, self.knots[i].memory);
                    let both = Memory {
                        cents: 0.5 * (a.cents + b.cents),
                        level: 0.5 * (a.level + b.level),
                        start: 0.5 * (a.start + b.start),
                    };
                    self.knots[i].memory = both;
                    self.knots[j].memory = both;
                }
            }
        }
        (distance, notes.into_iter().map(|(wrong, _)| wrong).collect())
    }
}

/// Somebody who practises, keeps the best state, and is not fooled by a lucky take:
/// what counts is the mean of takes that nothing was learned from.
///
/// For every note and each of its three corrections she keeps a causal edge: this note,
/// this change of the hand, this outcome. Whether the error shrank in the next take is
/// evidence, pooled by NARS revision. The edges are a record: taking larger steps where
/// a correction had proved itself was tried and brought nothing.
#[derive(Clone, Debug)]
pub struct Coach {
    passage: Passage,
    best: Passage,
    /// Distance of the best state so far.
    pub distance: f32,
    take: Take,
    wrong: Vec<Memory>,
    why: Vec<[CausalEdge64; 3]>,
    passes: Vec<[u8; 12]>,
    pass: usize,
}

/// Errors below these, in cents, dB and ms, prove nothing.
const PROOF: [f32; 3] = [3.0, 1.0, 10.0];

fn errors(m: &Memory) -> [f32; 3] {
    [m.cents / PROOF[0], m.level / PROOF[1], m.start / PROOF[2]]
}

/// A distance as a byte; 0 is kept for "not heard".
fn mark(off: f32) -> u8 {
    1 + (off * 127.0).min(254.0) as u8
}

impl Coach {
    /// Judge the plain hand first.
    pub fn new(mut passage: Passage) -> Self {
        let (mut distance, mut take, mut off) = Self::judge(&passage);
        if passage.hand.iter().any(|b| *b > 0) {
            // what the arm knows from elsewhere has to prove itself here
            let plain = Passage { hand: [0; Muscle::BYTES], ..passage.clone() };
            let other = Self::judge(&plain);
            if other.0 <= distance {
                (distance, take, off) = other;
                passage = plain;
            }
        }
        let edge = |k: &Knot, what: u8| {
            let unknown = CausalEdge64::pack_v2(
                k.midi.round() as u8,
                what,
                0,
                128,
                0,
                CausalMask::PO,
                Orientation::default(),
                PlasticityState::ALL_HOT,
            );
            unknown.with_inference_mantissa(InferenceType::Intervention.to_mantissa())
        };
        let why = passage.knots.iter().map(|k| [1, 2, 3].map(|what| edge(k, what))).collect();
        let passes = off.iter().map(|o| core::array::from_fn(|i| if i == 0 { mark(*o) } else { 0 })).collect();
        Coach { best: passage.clone(), passage, distance, take, wrong: Vec::new(), why, passes, pass: 0 }
    }

    fn judge(p: &Passage) -> (f32, Take, Vec<f32>) {
        let (one, two) = (p.play(9001), p.play(9002));
        let (a, b) = (p.compare(&one.track), p.compare(&two.track));
        let off = a.1.iter().zip(&b.1).map(|(x, y)| 0.5 * (x.1 + y.1)).collect();
        (0.5 * (a.0 + b.0), one, off)
    }

    /// One more pass. Returns the distance it reached, kept or not.
    pub fn pass(&mut self) -> f32 {
        self.pass += 1;
        let (_, wrong) = self.passage.lesson(self.pass as u64, false);
        for (i, now) in wrong.iter().enumerate() {
            let now = errors(now);
            if let Some(before) = self.wrong.get(i).map(errors) {
                for c in 0..3 {
                    if before[c].abs() > 1.0 {
                        let e = &mut self.why[i][c];
                        let mut seen = *e;
                        seen.set_frequency(f32::from(u8::from(now[c].abs() < before[c].abs())));
                        seen.set_confidence(0.5);
                        *e = e.revision(seen);
                        e.set_o_idx((now[c].abs() * 16.0).min(255.0) as u8);
                    }
                }
            }
        }
        self.wrong = wrong;
        let (now, take, off) = Self::judge(&self.passage);
        for (p, o) in self.passes.iter_mut().zip(off) {
            if let Some(p) = p.get_mut(self.pass) {
                *p = mark(o);
            }
        }
        if now < self.distance {
            self.distance = now;
            self.best = self.passage.clone();
            self.take = take;
        }
        now
    }

    /// The best state.
    pub fn best(&self) -> &Passage {
        &self.best
    }

    /// The best state as a graph, with how it was played and what was learned.
    pub fn graph(&self) -> Vec<NodeRow> {
        let mut rows = graph::rows(&self.best);
        for (i, row) in rows.iter_mut().skip(1).enumerate() {
            graph::played(row, &self.best.knots[i], &self.take);
            graph::learned(row, &self.best.knots[i], &self.why[i], &self.passes[i]);
            graph::feels(row, &self.best.hand);
        }
        rows
    }
}

/// An earlier knot from which the same figure starts or through which it runs.
fn earlier(knots: &[Knot], i: usize) -> Option<usize> {
    let step = |a: usize| -> Option<(i32, f32)> {
        let (x, y) = (knots.get(a)?, knots.get(a + 1)?);
        Some(((y.midi - x.midi).round() as i32, (y.span[0] - x.span[0]) as f32))
    };
    // i has to lie inside a run of equal steps that is long enough
    (0..i).rev().find(|&j| {
        let alike = |d: i64| {
            let at = |k: usize| usize::try_from(k as i64 + d).ok().and_then(step);
            match (at(i), at(j)) {
                (Some(a), Some(b)) => a.0 == b.0 && (a.1 / b.1).ln().abs() < 0.45,
                _ => false,
            }
        };
        let ahead = (0..FIGURE as i64).take_while(|d| alike(*d)).count();
        let behind = (1..FIGURE as i64).take_while(|d| alike(-d)).count();
        // repeated notes are alike everywhere
        let moves = (-(behind as i64)..ahead as i64)
            .filter(|d| usize::try_from(i as i64 + d).ok().and_then(step).is_some_and(|s| s.0 != 0))
            .count();
        ahead + behind >= FIGURE && moves >= 3
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(notes: &[(f32, usize)]) -> Track {
        let sung = notes
            .iter()
            .flat_map(|&(m, n)| {
                (0..n).map(move |i| Sung {
                    hz: 440.0 * 2f32.powf((m - 69.0) / 12.0),
                    level: -3.0 - i as f32 * 0.1,
                    stroke: i == 0,
                    clear: 1.0,
                    bright: 0.1,
                })
            })
            .collect();
        Track { sung, picture: Vec::new() }
    }

    #[test]
    fn a_figure_is_recognised_when_it_returns_higher() {
        let figure = [(69.0, 20), (71.0, 20), (72.0, 20), (76.0, 30), (74.0, 20), (69.0, 30)];
        let higher = figure.map(|(m, n)| (m + 5.0, n + 2));
        let between = [(60.0, 25), (60.0, 40), (67.0, 12)];
        let p = Passage::new(line(&[&figure[..], &between, &higher].concat()));
        assert_eq!(p.knots.len(), 15);
        let back: Vec<_> = p.knots[9..14].iter().map(|k| k.same).collect();
        assert_eq!(back, [Some(0), Some(1), Some(2), Some(3), Some(4)]);
        assert!(p.knots[..9].iter().all(|k| k.same.is_none()));
    }

    #[test]
    fn practice_brings_a_passage_closer_and_the_gain_is_not_luck() {
        // notes at very different loudness, which the plain hand does not match
        let mut t = line(&[(69.0, 25), (72.0, 20), (76.0, 30), (74.0, 20), (71.0, 25), (69.0, 35)]);
        let mut note = 0;
        for (i, s) in t.sung.iter_mut().enumerate() {
            note += usize::from(s.stroke && i > 0);
            s.level += [0.0, -9.0, -2.0, -12.0, -5.0, 0.0][note];
        }
        let mut p = Passage::new(t);
        // one take says little: a bowed string never answers twice alike
        let judge = |p: &Passage| (101..107).map(|s| p.distance(s)).sum::<f32>() / 6.0;
        let before = judge(&p);
        for pass in 0..4 {
            p.practise(pass, false);
        }
        let after = judge(&p);
        assert!(after < 0.9 * before, "{before} {after}");
    }
}
