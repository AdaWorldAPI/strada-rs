//! Scores for the band: a MIDI file put on the sequencer's page, and eleven that are
//! already there.
//!
//! The page has one key a line, so chords have to be dealt out. The highest tone goes to
//! the first line, the lowest to the last, and whoever is free takes the others.

use crate::band::*;

/// A note of a file, in steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// Step where it begins.
    pub from: usize,
    /// Steps it lasts, at least one.
    pub long: usize,
    /// MIDI key.
    pub key: u8,
}

/// What stands on the music stand.
#[derive(Clone)]
pub struct Score {
    /// The notes.
    pub page: Box<Page>,
    /// Steps in use.
    pub steps: usize,
    /// Steps in a beat.
    pub split: usize,
    /// Beats a minute at the beginning.
    pub tempo: f64,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (b, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*b)
    }
    fn skip(&mut self, n: usize) -> Option<&[u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn number(&mut self, bytes: usize) -> Option<usize> {
        Some(self.skip(bytes)?.iter().fold(0, |n, b| n << 8 | usize::from(*b)))
    }
    /// Seven bits a byte, at most four of them.
    fn length(&mut self) -> Option<usize> {
        let mut n = 0;
        for _ in 0..4 {
            let b = self.byte()?;
            n = n << 7 | usize::from(b & 0x7F);
            if b < 0x80 {
                return Some(n);
            }
        }
        None
    }
}

/// Notes of a file as `[track, begin, end, key]` in ticks.
struct File {
    beat: f64,
    /// Microseconds a beat, where it is first told.
    pace: f64,
    notes: Vec<[usize; 4]>,
}

fn open(bytes: &[u8]) -> Option<File> {
    let mut r = Reader(bytes);
    if r.skip(4)? != b"MThd" {
        return None;
    }
    let head = r.number(4)?;
    let mut h = Reader(r.skip(head)?);
    let (_, tracks, beat) = (h.number(2)?, h.number(2)?, h.number(2)?);
    // frames instead of beats: not music anybody would bring
    if beat == 0 || beat >= 0x8000 {
        return None;
    }
    let (mut notes, mut pace) = (Vec::new(), None);
    for track in 0..tracks {
        let Some(name) = r.skip(4).map(|n| n == b"MTrk") else { break };
        let long = r.number(4)?;
        let long = long.min(r.0.len());
        let mut t = Reader(r.skip(long)?);
        if !name {
            continue;
        }
        let (mut now, mut status) = (0, 0u8);
        // begin of every key that is down, per channel
        let mut down = [[None::<usize>; 128]; 16];
        while let Some(wait) = t.length() {
            now += wait;
            let Some(&first) = t.0.first() else { break };
            if first >= 0x80 {
                status = first;
                t.byte();
            }
            match status {
                0xFF => {
                    let Some(kind) = t.byte() else { break };
                    let Some(n) = t.length() else { break };
                    let Some(data) = t.skip(n) else { break };
                    if let (0x51, [a, b, c]) = (kind, data) {
                        pace.get_or_insert(f64::from(u32::from_be_bytes([0, *a, *b, *c])));
                    }
                }
                0xF0 | 0xF7 => {
                    if t.length().and_then(|n| t.skip(n).map(|_| ())).is_none() {
                        break;
                    }
                }
                0x80..=0xEF => {
                    let Some(key) = t.byte() else { break };
                    let value = if matches!(status >> 4, 0xC | 0xD) { Some(0) } else { t.byte() };
                    let Some(value) = value else { break };
                    let (kind, channel, key) = (status >> 4, usize::from(status & 15), usize::from(key & 127));
                    // the tenth channel is a drum set
                    if !matches!(kind, 8 | 9) || channel == 9 {
                        continue;
                    }
                    if let Some(from) = down[channel][key].take() {
                        notes.push([track, from, now, key]);
                    }
                    if kind == 9 && value > 0 {
                        down[channel][key] = Some(now);
                    }
                }
                _ => break,
            }
        }
    }
    notes.retain(|n| n[2] > n[1]);
    Some(File { beat: beat as f64, pace: pace.unwrap_or(500_000.0), notes })
}

/// The notes of every track that has some, in steps of `split` a beat.
pub fn tracks(bytes: &[u8], split: usize) -> Option<Vec<Vec<Note>>> {
    let f = open(bytes)?;
    let step = |t: usize| (t as f64 / f.beat * split as f64).round() as usize;
    let of = |x: &[usize; 4]| Note { from: step(x[1]), long: (step(x[2]) - step(x[1])).max(1), key: x[3] as u8 };
    Some(f.notes.chunk_by(|a, b| a[0] == b[0]).map(|t| t.iter().map(of).collect()).collect())
}

/// Steps in a beat that suit these beginnings best.
fn split(f: &File) -> usize {
    let miss = |n: usize| {
        f.notes.iter().map(|x| x[1] as f64 / f.beat * n as f64).filter(|s| (s - s.round()).abs() > 0.06).count()
    };
    // the coarsest that misses hardly more than the finest does
    let least = miss(24).min(miss(8));
    [4, 8, 12, 24].into_iter().find(|n| miss(*n) <= least + f.notes.len() / 50).unwrap_or(4)
}

/// Put a MIDI file on the page, as much of it as there is room for. `None` if it is none
/// or has no notes.
pub fn read(bytes: &[u8]) -> Option<Score> {
    let f = open(bytes)?;
    let n = split(&f);
    let first = f.notes.iter().map(|x| x[1]).min()?;
    // begin with the beat in which the first note lies
    let first = (first as f64 / f.beat).floor();
    let step = |t: usize| ((t as f64 / f.beat - first) * n as f64).round() as usize;
    let notes: Vec<Note> = f
        .notes
        .iter()
        .map(|x| Note { from: step(x[1]), long: (step(x[2]) - step(x[1])).max(1), key: x[3] as u8 })
        .filter(|x| x.from < STEPS)
        .collect();
    Some(deal(notes, n, (60e6 / f.pace).clamp(30.0, 240.0)))
}

/// Deal notes out to the lines.
pub fn deal(mut notes: Vec<Note>, split: usize, tempo: f64) -> Score {
    for n in &mut notes {
        // what nobody here can play goes into the next octave
        while n.key < 24 {
            n.key += 12;
        }
        while n.key > 96 {
            n.key -= 12;
        }
        n.long = n.long.min(STEPS - n.from);
    }
    notes.sort_by_key(|n| (n.from, core::cmp::Reverse(n.key), core::cmp::Reverse(n.long)));
    notes.dedup_by_key(|n| (n.from, n.key));
    let mut page = empty();
    // until when a line is busy, and with which key
    let mut busy = [(0usize, 0u8); LINES];
    const BASS: usize = LINES - 1;
    for at in notes.chunk_by(|a, b| a.from == b.from) {
        let from = at[0].from;
        let sounding = |busy: &[(usize, u8); LINES]| {
            let keys = busy.iter().filter(|b| b.0 > from).map(|b| b.1);
            (keys.clone().min().unwrap_or(255), keys.max().unwrap_or(0))
        };
        let (low, high) = sounding(&busy);
        for (i, n) in at.iter().enumerate() {
            let line = if i == 0 && n.key >= high {
                0
            } else if i + 1 == at.len() && n.key <= low && n.key < 60 {
                BASS
            } else {
                // somebody free, best one who was near this key before; else who is done first
                let near = |v: &usize| {
                    (
                        busy[*v].0 > from,
                        if busy[*v].0 > from { busy[*v].0 } else { usize::from(busy[*v].1.abs_diff(n.key)) },
                    )
                };
                (1..BASS).min_by_key(near).unwrap_or(1)
            };
            page[line][from] = n.key;
            page[line][from + 1..from + n.long].fill(HOLD);
            // what was cut short does not come back
            let after = from + n.long;
            if busy[line].0 > after {
                page[line][after..busy[line].0].fill(0);
            }
            busy[line] = (after, n.key);
        }
    }
    let end = notes.iter().map(|n| n.from + n.long).max().unwrap_or(1);
    // whole beats
    Score { page, steps: end.next_multiple_of(split).min(STEPS), split, tempo }
}

/// From this beat on: how many times the tempo, and which organ stops.
pub struct Turn {
    /// Beat of the piece, from 0.
    pub beat: usize,
    /// Factor on the tempo.
    pub pace: f64,
    /// Stops, a bit each.
    pub stops: u16,
}

const fn turn(beat: usize, pace: f64, stops: u16) -> Turn {
    Turn { beat, pace, stops }
}

/// Toccata and Fugue in D minor. Bach left no stops in this piece and hardly a word about
/// its tempo, so this is one way among many: everything for the chords, little for the runs
/// between them, and a fugue that grows each time the pedal enters.
const TOCCATA: [Turn; 29] = {
    const ALL: u16 = TUTTI;
    const BRIGHT: u16 = EIGHT | FOUR | TWELFTH | TWO;
    const CLEAR: u16 = EIGHT | FOUR | TWO;
    const SOFT: u16 = EIGHT | FOUR;
    const ALONE: u16 = CELESTE | HUMMINGBIRD;
    [
        turn(0, 0.85, ALL),
        turn(12, 1.10, BRIGHT),
        turn(36, 0.90, ALL),
        turn(46, 1.10, CLEAR),
        turn(60, 0.95, ALL),
        turn(88, 1.15, BRIGHT),
        turn(104, 0.85, ALL),
        // the fugue
        turn(118, 1.30, CLEAR),
        turn(152, 1.30, BRIGHT),
        turn(204, 1.30, PLENUM),
        turn(228, 1.32, SOFT),
        turn(264, 1.32, ALONE),
        turn(280, 1.32, CLEAR),
        turn(292, 1.35, ALONE),
        turn(316, 1.35, SOFT),
        turn(340, 1.30, PLENUM),
        turn(372, 1.32, CLEAR),
        turn(388, 1.32, SOFT),
        turn(432, 1.30, PLENUM | TROMBONE),
        turn(456, 1.32, SOFT),
        turn(476, 1.28, PLENUM | TRUMPET | TROMBONE),
        // and the free end
        turn(504, 0.80, ALL),
        turn(508, 1.20, BRIGHT),
        turn(516, 0.70, ALL),
        turn(530, 1.20, BRIGHT),
        turn(540, 0.95, ALL),
        turn(544, 1.25, ALL),
        turn(560, 0.55, ALL),
        turn(568, 0.45, ALL),
    ]
};

/// Brandenburg Concerto No. 2, first movement. Soloists and orchestra take turns in it, so a
/// small organ and a big one do. The places are Bach's, the stops are not.
const BRANDENBURG: [Turn; 42] = {
    const SOLO: u16 = EIGHT | FOUR | TWO;
    const SWEET: u16 = CELESTE | FOUR;
    /// Next to nothing, so that what follows is enormous.
    const BIRD: u16 = CELESTE | HUMMINGBIRD;
    const PROUD: u16 = PLENUM | TRUMPET;
    const GRAND: u16 = PLENUM | TRUMPET | TROMBONE | CLARION;
    [
        turn(0, 1.00, PROUD),
        turn(32, 1.00, BIRD),
        turn(40, 1.00, PROUD),
        turn(48, 1.00, GALLERY),
        turn(56, 1.00, PROUD),
        turn(64, 1.00, SOLO),
        turn(72, 1.00, PROUD),
        turn(80, 1.00, BIRD),
        turn(88, 1.00, GRAND),
        turn(112, 1.00, SWEET),
        turn(120, 1.00, PLENUM),
        turn(152, 1.00, GRAND),
        turn(196, 1.00, SOLO),
        turn(228, 1.00, PROUD),
        turn(236, 0.98, BIRD),
        turn(252, 0.98, SWEET),
        // one stop after the other, beat by beat
        turn(264, 1.00, SOLO),
        turn(265, 1.00, SOLO | TWELFTH | SIXTEEN),
        turn(266, 1.00, PLENUM),
        turn(267, 1.00, PROUD),
        turn(268, 1.00, GRAND),
        turn(304, 1.00, PLENUM),
        turn(324, 1.00, GRAND),
        turn(332, 1.00, SOLO),
        turn(348, 0.98, GALLERY),
        turn(372, 1.00, PROUD),
        turn(392, 1.00, GRAND),
        turn(400, 1.00, BIRD),
        // one stop after the other, beat by beat
        turn(404, 1.00, SOLO),
        turn(405, 1.00, SOLO | TWELFTH | SIXTEEN),
        turn(406, 1.00, PROUD),
        turn(407, 1.00, GRAND),
        // everybody plays the same line
        turn(408, 0.97, TUTTI),
        turn(424, 1.00, SOLO),
        turn(448, 1.00, BIRD),
        // one stop after the other, beat by beat
        turn(452, 1.00, SOLO),
        turn(453, 1.00, SOLO | TWELFTH | SIXTEEN),
        turn(454, 1.00, PROUD),
        turn(455, 1.00, GRAND),
        turn(456, 0.98, TUTTI),
        turn(466, 0.85, TUTTI),
        turn(470, 0.60, TUTTI),
    ]
};

/// A concert that is already there: how it is played, and its notes.
pub struct Concert {
    /// Who wrote what.
    pub name: &'static str,
    /// Beats a minute, and how many times faster at the end.
    pub tempo: [f64; 2],
    /// Levels of strings, flute, piano and organ.
    pub levels: [f64; PLAYERS],
    /// Which part of its notes each gives: 0 all, 1 the beginning, 2 the rest.
    pub parts: [usize; PLAYERS],
    /// Organ stops, and whether they are drawn on the way.
    pub stops: (u16, bool),
    /// From a parlour at 0 to a cathedral at 1.
    pub room: f64,
    /// Changes of tempo and stops on the way.
    pub turns: &'static [Turn],
    /// Steps in a beat, number of steps, then the lines one after another in runs of three
    /// bytes: a key and how long it lasts.
    notes: &'static [u8],
}

impl Concert {
    /// The notes of it.
    pub fn score(&self) -> Score {
        let (head, runs) = self.notes.split_at(3);
        let (split, steps) = (usize::from(head[0]), usize::from(u16::from_le_bytes([head[1], head[2]])));
        let mut page = empty();
        let (mut line, mut at) = (0, 0);
        for &[key, a, b] in runs.as_chunks::<3>().0 {
            let to = at + usize::from(u16::from_le_bytes([a, b]));
            page[line][at..to].fill(key.min(HOLD));
            page[line][at] = key;
            (line, at) = if to < steps { (line, to) } else { (line + 1, 0) };
        }
        Score { page, steps, split, tempo: self.tempo[0] }
    }
}

macro_rules! notes {
    ($name:literal) => {
        include_bytes!(concat!("../scores/", $name, ".page"))
    };
}

/// The concerts. All are old enough to belong to everybody, and so do the editions, which
/// are Mutopia's. `examples/bake.rs` made the pages from their MIDI files. The swan and the king
/// are arranged for this band; the middle of the swan is a sequence of its theme and not
/// Tchaikovsky's.
pub const CONCERTS: [Concert; 11] = [
    Concert {
        name: "Bach: Brandenburg Concerto No. 2",
        tempo: [94.0, 1.0],
        levels: [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
        parts: [0; PLAYERS],
        stops: (0, true),
        room: 0.92,
        turns: &BRANDENBURG,
        notes: notes!("brandenburg2"),
    },
    Concert {
        name: "Bach: Toccata and Fugue in D minor",
        tempo: [58.0, 1.0],
        levels: [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
        parts: [0; PLAYERS],
        stops: (0, true),
        room: 1.0,
        turns: &TOCCATA,
        notes: notes!("toccata"),
    },
    Concert {
        name: "Grieg: In the Hall of the Mountain King",
        tempo: [112.0, 1.9],
        levels: [0.55, 0.0, 0.85, 0.45, 0.0, 0.0, 0.0],
        parts: [0; PLAYERS],
        stops: (0, true),
        room: 0.45,
        turns: &[],
        notes: notes!("king"),
    },
    Concert {
        name: "Bach: Brandenburg Concerto No. 5",
        tempo: [84.0, 1.0],
        levels: [0.75, 0.9, 0.7, 0.0, 0.0, 0.0, 0.0],
        parts: [0; PLAYERS],
        stops: (EIGHT, false),
        room: 0.35,
        turns: &[],
        notes: notes!("brandenburg5"),
    },
    Concert {
        name: "Beethoven: Symphony No. 5",
        tempo: [208.0, 1.0],
        levels: [0.9, 0.35, 0.45, 0.55, 0.0, 0.0, 0.0],
        parts: [0; PLAYERS],
        stops: (SIXTEEN | EIGHT | FOUR | TWO | TRUMPET, false),
        room: 0.55,
        turns: &[],
        notes: notes!("fifth"),
    },
    Concert {
        name: "Mozart: Rondo alla Turca",
        tempo: [126.0, 1.0],
        levels: [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
        parts: [0; PLAYERS],
        stops: (EIGHT, false),
        room: 0.2,
        turns: &[],
        notes: notes!("turca"),
    },
    Concert {
        name: "Bach: Concerto for two violins",
        tempo: [88.0, 1.0],
        levels: [1.0, 0.0, 0.3, 0.3, 0.0, 0.0, 0.0],
        parts: [0; PLAYERS],
        stops: (EIGHT | FOUR, false),
        room: 0.5,
        turns: &[],
        notes: notes!("double"),
    },
    Concert {
        name: "Bach: Prelude in C, for an instrument that does not exist",
        tempo: [66.0, 1.0],
        levels: [0.0, 0.5, 1.0, 0.8, 0.0, 0.0, 0.0],
        parts: [0, 2, 1, 2, 0, 0, 0],
        stops: (EIGHT | FOUR, false),
        room: 0.8,
        turns: &[],
        notes: notes!("prelude"),
    },
    Concert {
        name: "After Tchaikovsky: the swan, with a harp",
        tempo: [72.0, 1.0],
        levels: [0.75, 0.55, 0.0, 0.0, 0.9, 0.0, 0.0],
        parts: [0; PLAYERS],
        stops: (EIGHT, false),
        room: 0.6,
        turns: &[],
        notes: notes!("swan"),
    },
    Concert {
        name: "God Save the King, for six electric guitars",
        tempo: [76.0, 1.0],
        levels: [0.0, 0.0, 0.0, 0.35, 0.0, 0.9, 0.0],
        parts: [0; PLAYERS],
        stops: (IMAGINED | SIXTEEN | EIGHT, false),
        room: 0.55,
        turns: &[],
        notes: notes!("guitars"),
    },
    Concert {
        name: "Tallis: If ye love me, for a choir",
        tempo: [66.0, 1.0],
        levels: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
        parts: [0; PLAYERS],
        stops: (EIGHT, false),
        room: 0.9,
        turns: &[],
        notes: notes!("tallis"),
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn file(events: &[u8]) -> Vec<u8> {
        let mut f = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
        f.extend((events.len() as u32).to_be_bytes());
        f.extend(events);
        f
    }

    #[test]
    fn a_file_comes_onto_the_page() {
        // 120 beats a minute; C4 and E4 together for a beat, then G2 for half a beat, told
        // with running status and with a silent "note on" as the end
        let f = file(&[
            0, 0xFF, 0x51, 3, 0x07, 0xA1, 0x20, 0, 0x90, 60, 90, 0, 64, 90, 0x60, 60, 0, 0, 0x80, 64, 0, 0, 0x90, 43,
            80, 0x30, 43, 0, 0, 0xFF, 0x2F, 0,
        ]);
        let s = read(&f).unwrap();
        assert_eq!((s.split, s.tempo, s.steps), (4, 120.0, 8));
        // alone, a tone is the highest: the melody
        assert_eq!(s.page[0][..7], [64, 1, 1, 1, 43, 1, 0]);
        assert_eq!(s.page[1][..5], [60, 1, 1, 1, 0]);
    }

    #[test]
    fn what_is_no_file_is_refused_and_a_broken_one_harms_nobody() {
        assert!(read(b"").is_none() && read(b"RIFF1234").is_none() && read(&file(&[])).is_none());
        let good = file(&[0, 0x90, 60, 90, 0x60, 60, 0, 0, 0x90, 99, 90, 0x83, 0x60, 99, 0]);
        assert!(read(&good).is_some());
        for n in 0..good.len() {
            let _ = read(&good[..n]);
            for v in [0x00, 0x7F, 0x80, 0xFF] {
                let mut bad = good.clone();
                bad[n] = v;
                let _ = read(&bad);
            }
        }
    }

    #[test]
    fn nobody_plays_two_keys_and_a_cut_note_stays_cut() {
        let chord = |from, long, keys: &[u8]| keys.iter().map(|k| Note { from, long, key: *k }).collect::<Vec<_>>();
        let mut all = chord(0, 8, &[36, 48, 55, 60, 64, 67, 72, 76, 79, 84]);
        all.extend(chord(2, 2, &[88]));
        let s = deal(all, 4, 100.0);
        // 84 had the first line until 88 came, and does not come back after it
        assert_eq!(s.page[0][..8], [84, 1, 88, 1, 0, 0, 0, 0]);
        assert_eq!(s.page[LINES - 1][0], 36);
    }

    #[test]
    fn the_toccata_is_whole_and_ends_as_it_should() {
        let c = &CONCERTS[1];
        let s = c.score();
        // 143 bars, and a last chord of a whole bar on D
        assert_eq!((s.split, s.steps), (24, 143 * 4 * 24));
        assert_eq!(s.page[LINES - 1][142 * 96], 38);
        assert_eq!(s.page[LINES - 1][s.steps - 1], HOLD);
        assert!(c.turns.is_sorted_by_key(|t| t.beat) && c.turns.last().unwrap().beat < 572);
        let seconds: f64 =
            (0..572).map(|b| 60.0 / c.tempo[0] / c.turns.iter().take_while(|t| t.beat <= b).last().unwrap().pace).sum();
        assert!((450.0..600.0).contains(&seconds), "{seconds}");
    }

    #[test]
    fn every_concert_can_be_played() {
        for c in &CONCERTS {
            let s = c.score();
            assert!(s.steps > 100 && s.steps <= STEPS && s.steps % s.split == 0, "{}", c.name);
            let n = s.page.iter().flatten().filter(|k| **k > HOLD).count();
            assert!(n > 200, "{} {n}", c.name);
            assert!(s.page.iter().flatten().all(|k| *k <= HOLD || (24..=96).contains(k)), "{}", c.name);
            // somebody has the melody and somebody the bass
            assert!(s.page[0].iter().any(|k| *k > HOLD) && s.page[LINES - 1].iter().any(|k| *k > HOLD));
        }
    }
}
