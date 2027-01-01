//! From a recording to a bow: what was played, how, and as registers.
//!
//! [`Track::of`] follows the leading voice through a mixture, one look every 10 ms:
//! pitch, loudness, brightness, and where a new stroke begins. [`Track::tune`] writes
//! that down as register writes, so the recording can be played again by everybody
//! who reads registers: the chip, the wood, and the bow.
//!
//! What this can know and what it cannot: pitch, timing and loudness are in the
//! sound. Strokes are guessed from dips and attacks. Which string, how far from the
//! bridge and how heavy the bow was cannot be told apart from one recording; those
//! are what *this* hand would do, not what the violinist did. Of several voices only
//! the leading one is followed, and a double stop loses a note.

use crate::RATE;
use crate::sid::{Clock, Write};
use ndarray::hpc::fft::fft_f64;

/// Samples between looks at 48 kHz, 10 ms.
pub const HOP: usize = 480;
/// Silence in front of a lifted tune in milliseconds, for the first stroke.
pub const LEAD: u64 = 300;
/// Every fourth sample is enough: partials up to 5.5 kHz.
const THIN: usize = 4;
const LOW: f64 = RATE / THIN as f64;
/// Window of 85 ms.
const WINDOW: usize = 1024;
const SIZE: usize = 2048;
/// Pitches tried: 20 cents apart from G3 less a quarter tone to E7.
const PITCHES: usize = 226;
const HARMONICS: usize = 8;
/// Sum of the weights of eight partials, each 0.84 of the one before.
const DUE: f64 = (1.0 - 0.247_875_891_1) / 0.16;
/// Rows of the picture, 24 to the octave from 190 Hz.
pub const ROWS: usize = 120;

fn pitch(i: f64) -> f64 {
    190.0 * 2f64.powf(i / 60.0)
}

/// 10 ms of the leading voice.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sung {
    /// Pitch in Hz, 0 where nobody leads.
    pub hz: f32,
    /// Loudness of its partials in dB below the loud passages.
    pub level: f32,
    /// Share of the partials from the fourth on, 0..1.
    pub bright: f32,
    /// How clearly it stands out, 0..1 and above.
    pub clear: f32,
    /// A new stroke begins here.
    pub stroke: bool,
}

/// A recording, understood as one bowed line.
#[derive(Clone, Debug, Default)]
pub struct Track {
    /// One entry per 10 ms.
    pub sung: Vec<Sung>,
    /// Loudness picture, [`ROWS`] bytes per entry.
    pub picture: Vec<u8>,
}

/// Low-passed and thinned to 12 kHz.
fn thinned(pcm: &[f32]) -> Vec<f64> {
    const HALF: i64 = 32;
    let fir: Vec<f64> = (-HALF..=HALF)
        .map(|i| {
            let x = i as f64 * 0.94 / THIN as f64 * core::f64::consts::PI;
            let sinc = if i == 0 { 1.0 } else { x.sin() / x };
            let w = 0.5 + 0.5 * (core::f64::consts::PI * i as f64 / (HALF + 1) as f64).cos();
            sinc * w * 0.94 / THIN as f64
        })
        .collect();
    (0..pcm.len() / THIN)
        .map(|n| {
            let at = (n * THIN) as i64 - HALF;
            fir.iter()
                .enumerate()
                .map(|(k, c)| {
                    c * usize::try_from(at + k as i64).ok().and_then(|i| pcm.get(i)).map_or(0.0, |&v| f64::from(v))
                })
                .sum()
        })
        .collect()
}

/// Looks taken in one go, a minute. A whole concerto at once would need more memory
/// than a browser gives.
const SECTION: usize = 6000;

/// A recording that is being listened to, minute by minute.
#[derive(Clone, Debug, Default)]
pub struct Lifter {
    thin: Vec<f64>,
    looks: usize,
    track: Track,
}

impl Lifter {
    /// Put 48 kHz mono sound on the desk.
    pub fn new(pcm: &[f32]) -> Self {
        Lifter { thin: thinned(pcm), looks: pcm.len() / HOP, track: Track::default() }
    }

    /// Share of the recording that has been heard.
    pub fn done(&self) -> f64 {
        if self.looks == 0 { 1.0 } else { self.track.sung.len() as f64 / self.looks as f64 }
    }

    /// What was understood, with loudness measured against the loud passages.
    pub fn finish(mut self) -> Track {
        let sung = &mut self.track.sung;
        let mut loud: Vec<f32> = sung.iter().filter(|s| s.hz > 0.0).map(|s| s.level).collect();
        loud.sort_by(f32::total_cmp);
        let top = loud.get(loud.len() * 95 / 100).copied().unwrap_or(0.0);
        for s in sung.iter_mut() {
            s.level -= top;
        }
        strokes(sung, &self.thin);
        self.track
    }

    /// Listen to one more minute.
    pub fn more(&mut self) {
        let first = self.track.sung.len();
        let n = (self.looks - first).min(SECTION);
        if n == 0 {
            return;
        }
        let x = &self.thin;
        let hop = HOP / THIN;
        let window: Vec<f64> = (0..WINDOW)
            .map(|i| 0.5 - 0.5 * (core::f64::consts::TAU * (i as f64 + 0.5) / WINDOW as f64).cos())
            .collect();
        let bin = SIZE as f64 / LOW;
        let mut score = vec![0f32; n * PITCHES];
        let mut power = vec![[0f32; HARMONICS]; n * PITCHES];
        let mut buf = vec![0.0; 2 * SIZE];
        let mut mag = vec![0.0; SIZE / 2 + 2];
        let mut clear = vec![0.0; SIZE / 2 + 2];
        for t in 0..n {
            buf.fill(0.0);
            let from = ((first + t) * hop) as i64 - WINDOW as i64 / 2;
            for (i, w) in window.iter().enumerate() {
                let v = usize::try_from(from + i as i64).ok().and_then(|k| x.get(k)).copied().unwrap_or(0.0);
                buf[2 * i] = v * w;
            }
            fft_f64(&mut buf, SIZE);
            for (k, m) in mag.iter_mut().take(SIZE / 2).enumerate() {
                *m = buf[2 * k].hypot(buf[2 * k + 1]) * 4.0 / WINDOW as f64;
            }
            // a partial counts by how far it stands out of its surroundings, so that a
            // loud bass does not decide and a soft high string is still found
            let mut sum = vec![0.0; SIZE / 2 + 3];
            for k in 0..SIZE / 2 + 1 {
                sum[k + 1] = sum[k] + mag[k];
            }
            let whole = sum[SIZE / 2] / (SIZE / 2) as f64;
            for (k, c) in clear.iter_mut().take(SIZE / 2).enumerate() {
                let (a, b) = ((k as f64 * 0.75) as usize, ((k as f64 * 1.33) as usize + 8).min(SIZE / 2));
                let near = (sum[b] - sum[a]) / (b - a) as f64;
                *c = (mag[k] / (near + 0.25 * whole + 1e-7)).min(12.0).sqrt();
            }
            let read = |m: &[f64], hz: f64| {
                let p = hz * bin;
                let (k, u) = (p as usize, p.fract());
                if k + 1 >= SIZE / 2 { 0.0 } else { m[k] * (1.0 - u) + m[k + 1] * u }
            };
            for i in 0..PITCHES {
                let hz = pitch(i as f64);
                let (mut s, mut w) = (0.0, 1.0);
                for (h, p) in power[t * PITCHES + i].iter_mut().enumerate() {
                    let f = hz * (h + 1) as f64;
                    if f >= 5400.0 {
                        // out of hearing: half a debt, or the highest notes lose to
                        // whatever lies an octave below them
                        s += 0.5 * w;
                    } else {
                        s += w * read(&clear, f);
                        *p = read(&mag, f).powi(2) as f32;
                    }
                    w *= 0.84;
                }
                // every pitch owes all its partials: an overtone that is taken for the
                // note has few above it and must not be excused for that
                score[t * PITCHES + i] = (s / DUE) as f32;
            }
            self.track.picture.extend((0..ROWS).map(|r| {
                let v = read(&mag, 190.0 * 2f64.powf(r as f64 / 24.0));
                ((20.0 * (v + 1e-7).log10() + 84.0) * 255.0 / 70.0).clamp(0.0, 255.0) as u8
            }));
        }
        let path = best_path(&score, n);
        let sung = (0..n).map(|t| {
            let Some(i) = path[t] else { return Sung { level: -90.0, ..Sung::default() } };
            let s = |j: usize| f64::from(score[t * PITCHES + j]);
            // between the steps, the top of a parabola
            let bend = if i > 0 && i + 1 < PITCHES { s(i - 1) - 2.0 * s(i) + s(i + 1) } else { 0.0 };
            let off = if bend < -1e-9 { (0.5 * (s(i - 1) - s(i + 1)) / bend).clamp(-0.5, 0.5) } else { 0.0 };
            let p = &power[t * PITCHES + i];
            let all: f32 = p.iter().sum();
            Sung {
                hz: pitch(i as f64 + off) as f32,
                level: 10.0 * (all + 1e-12).log10(),
                bright: p[3..].iter().sum::<f32>() / (all + 1e-12),
                clear: s(i) as f32 - 1.0,
                stroke: false,
            }
        });
        self.track.sung.extend(sung);
    }
}

impl Track {
    /// Follow the leading voice of 48 kHz mono sound.
    pub fn of(pcm: &[f32]) -> Self {
        let mut l = Lifter::new(pcm);
        while l.done() < 1.0 {
            l.more();
        }
        l.finish()
    }

    /// Seconds.
    pub fn seconds(&self) -> f64 {
        self.sung.len() as f64 * HOP as f64 / RATE
    }

    /// The line as writes to one chip voice, from look `from` on, after [`LEAD`]
    /// milliseconds of silence. A player routine called a hundred times a second.
    pub fn tune(&self, clock: Clock, from: usize) -> Vec<Write> {
        let mut out: Vec<Write> = Vec::new();
        let mut regs = [None; 25];
        let mut put = |ms: f64, n: u64, reg: u8, value: u8| {
            let old = &mut regs[usize::from(reg)];
            if *old != Some(value) {
                *old = Some(value);
                out.push(Write { cycle: (ms * clock.hz() / 1000.0) as u64 + 12 * n, reg, value });
            }
        };
        for (reg, v) in [(5, 0x22), (6, 0xF7), (24, 8)] {
            put(0.0, u64::from(reg), reg, v);
        }
        let sung = self.sung.get(from..).unwrap_or_default();
        for (t, s) in sung.iter().enumerate() {
            let ms = LEAD as f64 + 10.0 * t as f64;
            if s.hz > 0.0 {
                let [lo, hi] = clock.word(f64::from(s.hz)).to_le_bytes();
                put(ms, 0, 0, lo);
                put(ms, 1, 1, hi);
                // the bow covers 20 dB between 0 and 1
                let level = (1.0 + s.level / 20.0).clamp(0.14, 1.0);
                put(ms, 2, 24, (15.0 * level).round() as u8);
            }
            // closed for 20 ms in front of a stroke, so that it can open again
            let soon = sung[t + 1..].iter().take(2).any(|n| n.stroke);
            put(ms, 3, 4, 0x20 | u8::from(s.hz > 0.0 && !soon));
        }
        put(LEAD as f64 + 10.0 * sung.len() as f64, 0, 4, 0x20);
        out
    }
}

/// The likeliest way through the scores. `None` where nothing stands out.
fn best_path(score: &[f32], n: usize) -> Vec<Option<usize>> {
    /// What a place has to offer against silence, the price of a leap and of each step.
    const QUIET: f32 = 1.28;
    const LEAP: f32 = 1.1;
    const STEP: f32 = 0.035;
    const REACH: usize = 4;
    let mut best = vec![0f32; PITCHES + 1];
    let mut from = vec![0u8; n * (PITCHES + 1)];
    for t in 0..n {
        let lead = (0..=PITCHES).max_by(|&a, &b| best[a].total_cmp(&best[b])).unwrap_or(0);
        let mut next = vec![0f32; PITCHES + 1];
        for i in 0..=PITCHES {
            let (mut v, mut k) = (best[lead] - LEAP, lead);
            if i < PITCHES {
                let low = i.saturating_sub(REACH);
                for (j, b) in best[..PITCHES].iter().enumerate().take(i + REACH + 1).skip(low) {
                    let w = b - STEP * i.abs_diff(j) as f32;
                    if w > v {
                        (v, k) = (w, j);
                    }
                }
                next[i] = v + score[t * PITCHES + i];
            } else {
                if best[i] > v {
                    (v, k) = (best[i], i);
                }
                next[i] = v + QUIET;
            }
            from[t * (PITCHES + 1) + i] = k as u8;
        }
        let top = next.iter().copied().fold(f32::MIN, f32::max);
        next.iter_mut().for_each(|v| *v -= top);
        best = next;
    }
    let mut at = (0..=PITCHES).max_by(|&a, &b| best[a].total_cmp(&best[b])).unwrap_or(0);
    let mut path = vec![None; n];
    for t in (0..n).rev() {
        path[t] = (at < PITCHES).then_some(at);
        at = usize::from(from[t * (PITCHES + 1) + at]);
    }
    path
}

/// Least rise in dB within 10 ms that a stroke has. The swelling of a vibrato of 16 dB at
/// 6.5 Hz reaches 3.3.
const BITE: f64 = 5.0;
/// The same where the loudness of the looks shows no stroke.
const SHARP: f64 = 9.0;

/// The steepest rise within 10 ms around a look, in dB, of the voice at `hz`: its first
/// four partials every millisecond, each heard for 6 ms or three periods.
fn bite(thin: &[f64], look: usize, hz: f64) -> f64 {
    const MS: usize = 48 / THIN;
    let rate = RATE / THIN as f64;
    let n = ((3.0 / hz).max(0.006) * rate) as usize;
    let middle = look * HOP / THIN;
    let loud: Vec<f64> = (0..90)
        .map(|ms| {
            let from = (middle + ms * MS) as i64 - (40 * MS + n / 2) as i64;
            let power: f64 = (1..=4)
                .map(|h| hz * f64::from(h))
                .filter(|f| *f < 0.45 * rate)
                .map(|f| {
                    let (mut re, mut im) = (0.0, 0.0);
                    for i in 0..n {
                        let x = usize::try_from(from + i as i64).ok().and_then(|k| thin.get(k)).copied().unwrap_or(0.0);
                        let w = 0.5 - 0.5 * (core::f64::consts::TAU * (i as f64 + 0.5) / n as f64).cos();
                        let (sin, cos) = (core::f64::consts::TAU * f * i as f64 / rate).sin_cos();
                        (re, im) = (re + w * x * cos, im + w * x * sin);
                    }
                    (re * re + im * im) / (n * n) as f64
                })
                .sum();
            10.0 * (power + 1e-10).log10()
        })
        .collect();
    // a crackle is gone as fast as it came, a tone stays
    loud.windows(31).map(|w| w[10..].iter().copied().fold(f64::MAX, f64::min) - w[0]).fold(0.0, f64::max)
}

/// Mark where the bow was set anew: at the start of every phrase, and where the line
/// swells by several dB after a dip, more readily if the pitch leaps there too.
///
/// A strong vibrato makes a violin swell and fade several times a second as deep as that.
/// So where the pitch stays, the voice itself is looked at closely: a bow bites, and a
/// vibrato does not.
fn strokes(sung: &mut [Sung], thin: &[f64]) {
    let level: Vec<f32> = sung.iter().map(|s| s.level).collect();
    let mut last = -100i64;
    let mut quiet = 0usize;
    for t in 0..sung.len() {
        if sung[t].hz <= 0.0 {
            quiet += 1;
            continue;
        }
        let fresh = quiet >= 3 || t == 0;
        quiet = 0;
        // the valley has to lie after the last stroke, not in front of it
        let back = &level[t.saturating_sub(9).max((last + 2).max(0) as usize).min(t)..t];
        let dip = back.iter().copied().fold(f32::MAX, f32::min);
        let past = sung[t.saturating_sub(6)].hz;
        let leap = past > 0.0 && (12.0 * (sung[t].hz / past).log2()).abs() > 0.8;
        let peak = level[t..(t + 4).min(level.len())].iter().copied().fold(f32::MIN, f32::max);
        // rising now, and out of a real valley
        let rises = t > 0 && level[t] > level[t - 1];
        let set = rises && peak - dip > if leap { 5.0 } else { 7.0 };
        // a stroke that has just begun still swells, and without a new pitch that is no other
        let apart = t as i64 - last >= if leap { 9 } else { 11 };
        let struck = || {
            let steep = bite(thin, t, f64::from(sung[t].hz));
            steep > if set { BITE } else { SHARP }
        };
        // a voice that stays has to bite; quick strokes leave no valley that 10 ms could show
        if fresh || apart && if leap { set } else { rises && past > 0.0 && struck() } {
            sung[t].stroke = true;
            last = t as i64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FRAME;
    use crate::observe::cents;
    use crate::stage::{Mix, Stage};
    use crate::tune::{Line, SAW, Tune};

    /// A line played by our own bow, and what it was told at every look.
    fn played() -> (Vec<f32>, Vec<f64>, Vec<usize>) {
        let notes = [
            (440.0, 20, 9),
            (495.0, -10, 9),
            (528.0, 15, 10),
            (660.0, 25, 11),
            (594.0, -15, 10),
            (440.0, 30, 9),
            (396.0, 12, 8),
            (330.0, 12, 9),
            (264.0, 12, 9),
            (220.0, 30, 10),
            (293.3, 15, 9),
            (880.0, 30, 11),
        ];
        let tune = Tune::compile(Clock::Pal, &[Line::new(0, SAW, 10, &notes)], &[(0, 14)], 245);
        let mut s = Stage::with_tune(&tune, 5);
        s.target = Mix { chip: [0.0; 3], bow: [1.0, 0.0, 0.0], ..Mix::CHIP };
        let mut out = [[0.0; 2]; FRAME];
        let (mut pcm, mut told, mut gates, mut open) = (vec![], vec![], vec![], false);
        for ms in 0..4800 {
            s.render(&mut out);
            pcm.extend(out.iter().map(|s| 0.5 * (s[0] + s[1])));
            let r = s.registers();
            if r.gate(0) && !open {
                gates.push(ms / 10);
            }
            open = r.gate(0);
            if ms % 10 == 0 {
                told.push(if open { Clock::Pal.pitch(r.word(0)) } else { 0.0 });
            }
        }
        (pcm, told, gates)
    }

    fn right(track: &Track, told: &[f64]) -> f64 {
        let both: Vec<_> = track.sung.iter().zip(told).filter(|(_, t)| **t > 0.0).collect();
        both.iter().filter(|(s, t)| s.hz > 0.0 && cents(f64::from(s.hz), **t).abs() < 50.0).count() as f64
            / both.len() as f64
    }

    #[test]
    fn the_line_comes_back_also_out_of_company() {
        let (mut pcm, told, gates) = played();
        let alone = Track::of(&pcm);
        assert!(right(&alone, &told) > 0.90, "{}", right(&alone, &told));
        // strokes within 50 ms of a gate, and no gate without one
        let marks: Vec<usize> = alone.sung.iter().enumerate().filter(|s| s.1.stroke).map(|s| s.0).collect();
        let near = |a: usize, v: &[usize]| v.iter().any(|b| a.abs_diff(*b) <= 5);
        let (found, sound) =
            (gates.iter().filter(|g| near(**g, &marks)).count(), marks.iter().filter(|m| near(**m, &gates)).count());
        assert!(found * 10 >= gates.len() * 8 && sound * 10 >= marks.len() * 8, "{gates:?} {marks:?}");
        // three other voices, together as loud as the violin
        let loud = (pcm.iter().map(|v| v * v).sum::<f32>() / pcm.len() as f32).sqrt();
        for (i, v) in pcm.iter_mut().enumerate() {
            let t = i as f32 / RATE as f32;
            let pad = [110.0, 164.8, 246.9].map(|f: f32| {
                (1..5).map(|h| (core::f32::consts::TAU * f * t * h as f32).sin() / h as f32).sum::<f32>()
            });
            *v += loud * 0.65 * pad.iter().sum::<f32>();
        }
        let company = right(&Track::of(&pcm), &told);
        assert!(company > 0.75, "{company}");
    }

    /// A violin tone of `seconds`, its loudness swinging by `deep` dB with a vibrato of
    /// 6.5 Hz and 25 cents, or struck anew `strokes` times a second.
    fn held(seconds: f64, deep: f64, strokes: Option<f64>) -> Vec<f32> {
        let mut phase = 0.0;
        (0..(RATE * seconds) as usize)
            .map(|i| {
                let t = i as f64 / RATE;
                let turn = (core::f64::consts::TAU * 6.5 * t).sin();
                phase += 987.8 * 2f64.powf(if strokes.is_some() { 0.0 } else { 25.0 / 1200.0 * turn }) / RATE;
                let loud = match strokes {
                    // the bow stops and bites again: 15 ms up, and a fall before the next
                    Some(n) => {
                        let u = (t * n).fract() / n;
                        (u / 0.015).min(1.0) * ((1.0 / n - u) / 0.030).clamp(0.05, 1.0)
                    }
                    None => 10f64.powf(0.5 * deep * (turn - 1.0) / 20.0) * (t / 0.03).min(1.0),
                };
                let x: f64 = (1..9).map(|k| (core::f64::consts::TAU * phase * f64::from(k)).sin() / f64::from(k)).sum();
                (0.1 * loud * x) as f32
            })
            .collect()
    }

    #[test]
    fn a_swelling_tone_is_one_stroke_and_quick_strokes_are_many() {
        for deep in [4.0, 8.0, 12.0, 16.0] {
            let n = Track::of(&held(3.0, deep, None)).sung.iter().filter(|s| s.stroke).count();
            assert_eq!(n, 1, "{deep} dB of vibrato heard as strokes");
        }
        for speed in [3.0, 5.0, 6.5, 7.5] {
            let n = Track::of(&held(3.0, 0.0, Some(speed))).sung.iter().filter(|s| s.stroke).count();
            assert!((n as f64 - 3.0 * speed).abs() <= 2.0, "{n} strokes at {speed} a second");
        }
    }

    #[test]
    fn noise_and_silence_have_no_line() {
        let mut rng = crate::motion::Rng::new(4);
        let noise: Vec<f32> = (0..48_000).map(|_| 0.1 * rng.normal() as f32).collect();
        for pcm in [vec![0.0; 48_000], noise] {
            let t = Track::of(&pcm);
            assert!(t.sung.iter().filter(|s| s.hz > 0.0).count() < 10);
        }
        assert!(Track::of(&[]).tune(Clock::Pal, 0).len() < 9);
    }

    #[test]
    fn the_registers_hold_the_line() {
        let (pcm, ..) = played();
        let track = Track::of(&pcm);
        let w = track.tune(Clock::Pal, 0);
        assert!(w.is_sorted_by_key(|w| w.cycle));
        // starting in the middle gives the same music from there
        let cut = track.tune(Clock::Pal, 200);
        let pitches = |w: &[Write]| w.iter().filter(|w| w.reg == 1).map(|w| w.value).collect::<Vec<_>>();
        assert!(pitches(&w).ends_with(&pitches(&cut)[1..]));
    }
}
