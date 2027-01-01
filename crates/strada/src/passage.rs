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

use crate::lift::{HOP, LEAD, Sung, Track};
use crate::observe::cents;
use crate::sid::{Clock, Write};
use crate::stage::{Mix, Stage};
use crate::{FRAME, RATE};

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
        Passage { track, knots }
    }

    /// The notes of a stretch of looks, as a passage of its own.
    pub fn cut(track: &Track, from: usize, to: usize) -> Self {
        let to = to.min(track.sung.len());
        let from = from.min(to);
        Passage::new(Track { sung: track.sung[from..to].to_vec(), picture: Vec::new() })
    }

    /// The line with everything that was learned, as writes for one chip voice.
    pub fn tune(&self, clock: Clock) -> Vec<Write> {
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
        Track { sung, picture: Vec::new() }.tune(clock, 0)
    }

    /// Play it with the bow and listen to the result.
    pub fn play(&self, seed: u64) -> (Vec<[f32; 2]>, Track) {
        let mut stage = Stage::new(Clock::Pal, seed);
        for w in self.tune(Clock::Pal) {
            stage.write(w);
        }
        stage.target = Mix { chip: [0.0; 3], bow: [1.0, 0.0, 0.0], room: 0.0, ..Mix::CHIP };
        let mut out = [[0.0; 2]; FRAME];
        let ms = LEAD as usize + self.track.sung.len() * HOP * 1000 / RATE as usize;
        let mut sound = Vec::with_capacity(ms * FRAME);
        for _ in 0..ms {
            stage.render(&mut out);
            sound.extend(out);
        }
        sound.drain(..LEAD as usize * FRAME);
        let mono: Vec<f32> = sound.iter().map(|s| 0.5 * (s[0] + s[1])).collect();
        (sound, Track::of(&mono))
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
        self.compare(&self.play(seed).1).0
    }

    /// One pass: play, listen, adjust every note. Returns the distance before the
    /// adjustment. `hand_on` gives what was learned to later returns of a figure that
    /// were not practised yet.
    pub fn practise(&mut self, seed: u64, hand_on: bool) -> f32 {
        const STEP: f32 = 0.5;
        let (distance, notes) = self.compare(&self.play(seed).1);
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
        distance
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
