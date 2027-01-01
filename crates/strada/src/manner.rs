//! What a performer takes over from a machine: not the tune, the manner.
//!
//! [`Manner::of`] reads one voice of a register stream and keeps how it is spoken:
//! how deep, how fast and how late the vibrato starts, how much of each note is
//! held, how quickly it speaks. [`Manner::sound`] gives that manner to other notes.
//! This is measurement and imitation, not learning. Whether a *practised* performer
//! gains from it needs the controls of the performer-memory contract (EXO-667).

use crate::observe::cents;
use crate::sid::Registers;
use crate::tune::{Instrument, Tune};

/// How a voice speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Manner {
    /// Peak deviation in cents.
    pub depth: f64,
    /// Swings per second.
    pub rate: f64,
    /// Seconds until the pitch first moves.
    pub delay: f64,
    /// Share of the time between two attacks with the gate open.
    pub held: f64,
    /// Attack and decay nibbles used most recently.
    pub ad: u8,
    /// Notes this was read from.
    pub notes: usize,
}

impl Manner {
    /// Read the manner of `voice`. Movement beyond a semitone counts as a new note.
    pub fn of(tune: &Tune, voice: usize) -> Self {
        let mut regs = Registers::default();
        let mut next = tune.writes.iter().peekable();
        // word and gate at the end of every frame
        let track: Vec<(f64, bool, u8)> = (0..tune.frames)
            .map(|f| {
                while let Some(w) = next.next_if(|w| w.cycle < u64::from(f + 1) * tune.clock.frame()) {
                    regs.store(w.reg, w.value);
                }
                (tune.clock.pitch(regs.word(voice)), regs.gate(voice), regs.0[7 * voice + 5])
            })
            .collect();
        let rate = tune.clock.hz() / tune.clock.frame() as f64;
        let mut m = Manner::default();
        let (mut depth, mut swings, mut moving, mut delay) = (0.0, 0.0, 0.0, 0.0);
        let (mut open, mut total, mut voiced) = (0usize, 0usize, 0usize);
        let mut i = 0;
        while i < track.len() {
            if !track[i].1 || track[i].0 <= 0.0 {
                i += 1;
                continue;
            }
            let first = track[i].0;
            let n = track[i..].iter().take_while(|t| t.1 && cents(t.0, first).abs() < 100.0).count();
            let gap = track[i + n..].iter().take_while(|t| !t.1).count();
            m.notes += 1;
            m.ad = track[i].2;
            if gap < 50 {
                open += n;
                total += n + gap;
            }
            let c: Vec<f64> = track[i..i + n].iter().map(|t| cents(t.0, first)).collect();
            if let Some(start) = c.iter().position(|c| c.abs() > 1.0) {
                let c = &c[start..];
                let mean = c.iter().sum::<f64>() / c.len() as f64;
                let turns = c.windows(2).filter(|w| (w[0] - mean) * (w[1] - mean) < 0.0).count();
                if turns >= 3 {
                    voiced += 1;
                    delay += start as f64 / rate;
                    depth += c.iter().fold(0.0f64, |a, c| a.max((c - mean).abs()));
                    swings += turns as f64 / 2.0;
                    moving += c.len() as f64 / rate;
                }
            }
            i += n.max(1);
        }
        if voiced > 0 {
            m.depth = depth / voiced as f64;
            m.delay = delay / voiced as f64;
            m.rate = swings / moving;
        }
        m.held = open as f64 / total.max(1) as f64;
        m
    }

    /// `base` spoken in this manner.
    pub fn sound(&self, base: Instrument) -> Instrument {
        Instrument { ad: self.ad, vibrato: [self.depth, self.rate, self.delay], ..base }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sid::Clock;
    use crate::tune::{Line, SAW, TRIANGLE};

    fn spoken(sound: Instrument, pitches: [f64; 3]) -> Tune {
        let notes = pitches.map(|hz| (hz, 100, 9));
        Tune::compile(Clock::Pal, &[Line::new(0, sound, 0, &notes)], &[(0, 15)], 300)
    }

    #[test]
    fn the_manner_survives_a_change_of_tune() {
        let heard = Manner::of(&spoken(SAW, [440.0, 528.0, 396.0]), 0);
        assert_eq!(heard.notes, 3);
        assert!((heard.depth - 13.0).abs() < 3.0, "{heard:?}");
        assert!((heard.rate - 5.5).abs() < 0.8, "{heard:?}");
        assert!((heard.delay - 0.35).abs() < 0.15, "{heard:?}");
        // given to other notes and read again, it is the same manner
        let again = Manner::of(&spoken(heard.sound(TRIANGLE), [330.0, 297.0, 247.5]), 0);
        assert!((again.depth - heard.depth).abs() < 3.0 && (again.rate - heard.rate).abs() < 0.8, "{again:?}");
        // the control: a voice without vibrato teaches none
        assert_eq!(Manner::of(&spoken(TRIANGLE, [440.0, 528.0, 396.0]), 0).depth, 0.0);
    }
}
