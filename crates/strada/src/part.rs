//! The voice she follows, taken out of the recording.
//!
//! Its pitch is known every 10 ms. Each partial is turned to rest with that pitch, kept
//! if it moves slowly there, and turned back. The sum is the voice; the recording without
//! it is everything else. The filters run forwards and backwards, so nothing arrives late.
//!
//! This takes whatever lies on those partials. Where another instrument plays the same
//! tone, or an octave of it, it loses that too, and noise of bow and hammer stays behind.
//! A chord on a piano has several voices, of which this is one.

use crate::RATE;
use crate::lift::{HOP, Sung};
use core::f64::consts::TAU;

/// Partials that are followed, and where they end in Hz.
const PARTIALS: usize = 24;
const TOP: f64 = 9000.0;
/// Looks by which a run is heard longer than it was sure, for its end to ring.
const TAIL: usize = 6;
/// Samples in which a run comes and goes.
const EDGE: usize = 480;

/// Replace `pcm` by the voice in it. Where nobody was followed there is silence.
pub fn voice(pcm: &mut [f32], sung: &[Sung]) {
    let mut out = vec![0.0f32; pcm.len()];
    let mut at = 0;
    while at < sung.len() {
        if sung[at].hz <= 0.0 {
            at += 1;
            continue;
        }
        let from = at;
        while at < sung.len() && sung[at].hz > 0.0 {
            at += 1;
        }
        run(pcm, &sung[from..at], from, &mut out);
    }
    pcm.copy_from_slice(&out);
}

/// One run of looks in which the voice is there.
fn run(pcm: &[f32], sung: &[Sung], first: usize, out: &mut [f32]) {
    let from = first * HOP;
    let to = ((first + sung.len() + TAIL) * HOP).min(pcm.len());
    if from >= to {
        return;
    }
    // the turn of the fundamental at every sample, its pitch drawn through the looks
    let pitch = |i: usize| {
        let x = (i as f64 / HOP as f64 - 0.5).max(0.0);
        let hz = |k: usize| f64::from(sung[k.min(sung.len() - 1)].hz);
        hz(x as usize) + x.fract() * (hz(x as usize + 1) - hz(x as usize))
    };
    let n = to - from;
    let mut turn = Vec::with_capacity(n);
    let mut phase = 0.0;
    let mut mean = 0.0;
    for i in 0..n {
        let hz = pitch(i);
        mean += hz / n as f64;
        phase = (phase + hz / RATE).fract();
        turn.push(phase);
    }
    let mut rest = vec![[0.0f64; 2]; n];
    for k in (1..=PARTIALS).take_while(|k| *k as f64 * mean < TOP) {
        let k = k as f64;
        // wide enough for a strike and for a pitch that is a little wrong
        let open = 1.0 - (-TAU * (14.0f64).max(0.004 * k * mean) / RATE).exp();
        let mut z = [0.0; 2];
        for ((r, t), x) in rest.iter_mut().zip(&turn).zip(&pcm[from..to]) {
            let (s, c) = (TAU * k * t).sin_cos();
            let x = f64::from(*x);
            z = [z[0] + open * (x * c - z[0]), z[1] + open * (-x * s - z[1])];
            *r = z;
        }
        let mut z = rest[n - 1];
        for (i, (r, t)) in rest.iter().zip(&turn).enumerate().rev() {
            z = [z[0] + open * (r[0] - z[0]), z[1] + open * (r[1] - z[1])];
            let (s, c) = (TAU * k * t).sin_cos();
            let edge = (i.min(n - 1 - i) as f64 / EDGE as f64).min(1.0);
            out[from + i] += (2.0 * edge * (z[0] * c - z[1] * s)) as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observe::{db, partial, rms};

    #[test]
    fn the_voice_goes_and_the_others_stay() {
        // a voice with a vibrato over two held tones
        let n = 96_000;
        let hz = |t: f64| 440.0 * 2f64.powf(20.0 / 1200.0 * (TAU * 5.5 * t).sin());
        let mut phase = 0.0;
        let (mut lead, mut others) = (Vec::new(), Vec::new());
        for i in 0..n {
            let t = i as f64 / RATE;
            phase += hz(t) / RATE;
            lead.push((1..8).map(|k| 0.1 * (TAU * phase * f64::from(k)).sin() / f64::from(k)).sum::<f64>());
            others.push(
                [196.0, 311.1]
                    .iter()
                    .map(|f| (1..6).map(|k| 0.08 * (TAU * f * f64::from(k) * t).sin() / f64::from(k)).sum::<f64>())
                    .sum::<f64>(),
            );
        }
        let mix: Vec<f32> = lead.iter().zip(&others).map(|(a, b)| (a + b) as f32).collect();
        let sung: Vec<Sung> = (0..n / HOP)
            .map(|k| Sung { hz: hz((k as f64 + 0.5) * HOP as f64 / RATE) as f32, clear: 1.0, ..Sung::default() })
            .collect();
        let mut part = mix.clone();
        voice(&mut part, &sung);
        let mid = 9_600..86_400;
        let rest: Vec<f64> = mid.clone().map(|i| f64::from(mix[i] - part[i])).collect();
        let was = &others[mid.clone()];
        // what is left is the others, and hardly anything of the voice
        let wrong: Vec<f64> = rest.iter().zip(was).map(|(a, b)| a - b).collect();
        assert!(db(rms(&wrong) / rms(&lead[mid.clone()])) < -15.0, "{}", db(rms(&wrong) / rms(&lead[mid])));
        for f in [196.0, 311.1] {
            let kept = partial(&rest, f).norm() / partial(was, f).norm();
            assert!(db(kept).abs() < 1.0, "{f} Hz {}", db(kept));
        }
    }

    #[test]
    fn where_nobody_was_followed_nothing_is_taken() {
        let mut x: Vec<f32> = (0..9_600).map(|i| (i as f32 * 0.05).sin()).collect();
        voice(&mut x, &[Sung::default(); 20]);
        assert!(x.iter().all(|v| *v == 0.0));
    }
}
