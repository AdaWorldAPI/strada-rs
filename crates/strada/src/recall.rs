//! Playing from memory: the rows of `graph` and nothing else.
//!
//! The recording is gone, and so is the line that was lifted from it every 10 ms. What
//! is left of a note is its place, six heights, twelve loudnesses, a vibrato and what
//! practice added. That is enough to play it, and to play it differently.

use crate::graph::{check, kept, moved, span};
use crate::lift::{Sung, Track};
use core::f64::consts::{PI, TAU};
use lance_graph_contract::canonical_node::NodeRow;

/// How it is to be played, each from 0, as it was learned, to 1. What these words do is
/// decided here and nowhere measured.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feeling {
    /// Up to 9 dB less.
    pub soft: f64,
    /// Breaths in front of phrases, and strokes that start from little.
    pub hesitant: f64,
    /// Long notes longer, vibrato deeper and growing, rising leaps reached for.
    pub longing: f64,
    /// The last note does not want to end.
    pub linger: f64,
    /// Eccentricity of the vibrato, 0 a sine. The corner of a Wankel rotor moves like
    /// `sin x + e sin 3x`: the finger dwells at its turning points, and beyond 1/9 it
    /// dips there, so that every turn becomes three.
    pub rotor: f64,
}

/// One swing of it.
fn rotor(turn: f64, e: f64) -> f64 {
    let s = (TAU * turn).sin();
    s + e * (3.0 * s - 4.0 * s * s * s)
}

/// The line to play, and the rows at the times they now have.
///
/// # Errors
///
/// As [`check`].
pub fn recall(rows: &[NodeRow], f: &Feeling) -> Result<(Track, Vec<NodeRow>), &'static str> {
    check(rows)?;
    let notes: Vec<_> = rows.iter().enumerate().skip(1).filter_map(|(i, r)| Some((r, span(r)?, kept(r, i)?))).collect();
    let mut lengths: Vec<usize> = notes.iter().map(|n| n.1[1] - n.1[0]).collect();
    lengths.sort_unstable();
    let usual = lengths[lengths.len() / 2] as f64;

    let mut sung: Vec<Sung> = Vec::new();
    let mut out = vec![rows[0]];
    let (mut end, mut height, mut was) = (0, f64::NAN, 0.0);
    for (i, (row, [from, to], k)) in notes.iter().enumerate() {
        let length = (to - from) as f64;
        // a phrase begins after a rest or after a long note, and always at the start
        let rest = from - end;
        let begins = k.stroke && (i == 0 || rest >= 12 || was > 1.8 * usual);
        let pause = rest + if begins { (18.0 * f.hesitant) as usize } else { 0 };
        sung.resize(sung.len() + pause, Sung::default());
        let long = ((length / usual - 1.0) / 2.0).clamp(0.0, 1.0);
        let last = i + 1 == notes.len();
        let stretch = 1.0 + 0.35 * f.longing * long + if last { 1.6 * f.linger } else { 0.0 };
        let n = (length * stretch).round() as usize;
        let leap = k.line.at(0.0, k.looks) - height;
        let start = sung.len();
        let mut turn = k.vibrato.map_or(0.0, |v| v[2]);
        for t in 0..n {
            let u = (t as f64 + 0.5) / n as f64;
            let ms = 10.0 * t as f64;
            let [rate, depth, _] = k.vibrato.unwrap_or_default();
            let rate = if depth > 0.0 { rate - 0.5 * f.longing } else { 5.2 };
            let wish = f.longing * long * (16.0 + 0.5 * depth) * (ms / 600.0).min(1.0);
            let mut cents = (depth + wish) * rotor(turn, f.rotor) + k.memory[0];
            turn += rate / 100.0;
            if f.longing > 0.0 && leap > 2.5 {
                cents -= 130.0 * f.longing * (-ms / 45.0).exp();
            }
            let mut level = k.level.at(u, k.looks) + k.memory[1] - 9.0 * f.soft;
            if k.stroke {
                level -= 9.0 * f.hesitant * (-ms / 90.0).exp();
            }
            level += 2.5 * f.longing * long * ((PI * u).sin() - 0.5);
            if last {
                level -= 16.0 * f.linger * ((u - 0.35) / 0.65).max(0.0);
            }
            sung.push(Sung {
                hz: (440.0 * 2f64.powf((k.line.at(u, k.looks) + cents / 100.0 - 69.0) / 12.0)) as f32,
                level: level as f32,
                bright: k.bright.at(u, k.looks) as f32,
                clear: 1.0,
                stroke: k.stroke && t == 0,
            });
        }
        // earlier, if practice said so and the note before can spare it
        let early = ((-k.memory[2] / 10.0).round().max(0.0) as usize).min(start.saturating_sub(3));
        if k.stroke && early > 0 && n > 0 {
            let first = Sung { stroke: false, ..sung[start] };
            sung[start - early..start].fill(first);
            sung[start].stroke = false;
            sung[start - early].stroke = true;
        }
        out.push(moved(row, [start, sung.len()]));
        (end, height, was) = (*to, k.line.at(1.0, k.looks), length);
    }
    Ok((Track { sung, picture: Vec::new() }, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph;
    use crate::passage::Passage;

    fn phrase() -> Track {
        let notes = [(69.0, 30, 0.0), (74.0, 90, 20.0), (72.0, 30, 0.0), (71.0, 28, 0.0), (69.0, 80, 12.0)];
        let sung = notes
            .iter()
            .flat_map(|&(m, n, depth)| {
                (0..n).map(move |t| {
                    let swing = depth * (TAU * 5.5 * f64::from(t) / 100.0 + 1.0).sin();
                    Sung {
                        hz: (440.0 * 2f64.powf((m + swing / 100.0 - 69.0) / 12.0)) as f32,
                        level: -4.0 - 8.0 * t as f32 / n as f32,
                        bright: 0.2,
                        clear: 1.0,
                        stroke: t == 0,
                    }
                })
            })
            .collect();
        Track { sung, picture: Vec::new() }
    }

    #[test]
    fn a_line_survives_being_kept_as_rows() {
        let track = phrase();
        let (again, rows) = recall(&graph::rows(&Passage::new(track.clone())), &Feeling::default()).unwrap();
        assert_eq!((again.sung.len(), rows.len()), (track.sung.len(), 6));
        for (t, (a, b)) in track.sung.iter().zip(&again.sung).enumerate() {
            let cents = 1200.0 * (a.hz / b.hz).log2();
            assert!(cents.abs() < 6.0 && (a.level - b.level).abs() < 0.8 && a.stroke == b.stroke, "{t}: {a:?} {b:?}");
        }
        // she can be asked twice and remembers the same
        let once_more = graph::rows(&Passage::new(again.clone()));
        let (third, _) = recall(&once_more, &Feeling::default()).unwrap();
        assert!(again.sung.iter().zip(&third.sung).all(|(a, b)| (1200.0 * (a.hz / b.hz).log2()).abs() < 6.0));
    }

    #[test]
    fn every_word_does_its_own_thing() {
        let rows = graph::rows(&Passage::new(phrase()));
        let play = |f: Feeling| recall(&rows, &f).unwrap().0.sung;
        let plain = play(Feeling::default());
        let mean = |s: &[Sung]| s.iter().map(|s| s.level).sum::<f32>() / s.len() as f32;
        let soft = play(Feeling { soft: 1.0, ..Feeling::default() });
        assert!(soft.len() == plain.len() && (mean(&plain) - mean(&soft) - 9.0).abs() < 0.1);
        let linger = play(Feeling { linger: 1.0, ..Feeling::default() });
        assert!(linger.len() == plain.len() + 128 && linger[..170] == plain[..170]);
        assert!(linger[linger.len() - 1].level < plain[plain.len() - 1].level - 12.0);
        let hesitant = play(Feeling { hesitant: 1.0, ..Feeling::default() });
        assert!(hesitant[..18].iter().all(|s| s.hz == 0.0) && hesitant.len() > plain.len());
        let longing = play(Feeling { longing: 1.0, ..Feeling::default() });
        assert!(longing.len() > plain.len());
        // the leap from A to D is reached for from below
        let d = longing.iter().skip(1).position(|s| s.stroke).unwrap() + 1;
        assert!(longing[d].hz < 0.95 * 587.33 && (longing[d + 20].hz / 587.33 - 1.0).abs() < 0.03);
    }

    #[test]
    fn the_rotor_turns_once_up_to_a_ninth_and_three_times_beyond() {
        let turns = |e: f64| {
            let v: Vec<f64> = (0..=2000).map(|i| rotor(f64::from(i) / 2000.0 + 0.0001, e)).collect();
            v.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0).count()
        };
        let golden = core::f64::consts::GOLDEN_RATIO.powi(-5);
        assert_eq!([0.0, golden, 0.110, 0.125, golden * 2.618].map(turns), [2, 2, 2, 6, 6]);
        assert!((rotor(0.1, golden) - ((TAU * 0.1).sin() + golden * (3.0 * TAU * 0.1).sin())).abs() < 1e-12);
    }

    #[test]
    fn what_cannot_be_read_is_refused() {
        let good = graph::rows(&Passage::new(phrase()));
        assert!(check(&good).is_ok());
        assert!(check(&[]).is_err() && check(&good[1..]).is_err() && check(&good[..1]).is_err());
        let mut version = good.clone();
        version[0].value[16 * 25 + 4] += 1;
        assert!(check(&version).unwrap_err().contains("version"));
        let mut order = good.clone();
        order.swap(2, 3);
        assert!(check(&order).unwrap_err().contains("order"));
        let mut hole = good;
        hole[2].value[32..36].fill(0);
        assert!(check(&hole).unwrap_err().contains("incomplete"));
    }
}
