//! Every note as one node of lance-graph: 512 bytes, 2 + 30 facets of 16.
//!
//! A facet is `classid(4) | 12 bytes`. The first is the key, the second the edges, the
//! other thirty are the note as each part of Strada knows it: as sound, as waves on
//! the water, as registers, as a bow on a string, as what she heard of herself, and as
//! what she learned. [`NAMES`] says which is which. Nothing in the bytes does.
//!
//! - A facet whose classid is zero is not there. Zeros behind a classid are a value.
//!   So "too short to tell" and "no vibrato" are different answers.
//! - Row 0 is the recording, note `i` is row `i + 1`, so edge 0 means "no edge".
//! - The key runs from wide to narrow: recording, figure, stroke, note. Notes that are
//!   the same moment of a returning figure share the prefix up to the figure.
//! - Two bytes `coarse:fine` make a rail: 256 × 10 ms, semitone and its 256th part,
//!   256 rows. Everything else is twelve single bytes along the note or along pitch.
//!
//! No concept was minted for this in OGAR. The left half of every classid is therefore
//! the default class, and the right half is the V3 marker plus the number of the facet.
//! Minting one means changing [`CONCEPT`].

use crate::bow::Muscle;
use crate::curve::{Curve, speed_from, speed_to};
use crate::ear::{Cochlea, PLACES, rates};
use crate::harmony::Section;
use crate::helix;
use crate::lift::{HOP, LEAD, Sung};
use crate::observe::Complex;
use crate::passage::{Knot, Passage, Take};
use crate::reader::MODES;
use crate::sid::{Clock, Registers};
use crate::stereo::{WAVES, place};
use crate::{FRAME, RATE};
use causal_edge::CausalEdge64;
use core::f64::consts::TAU;
use lance_graph_contract::canonical_node::{EdgeBlock, NodeGuid, NodeRow, ReadMode};
use lance_graph_contract::facet::FacetCascade;
use lance_graph_contract::ogar_codebook::compose_classid;
use ndarray::hpc::audio::bowed::BowFrame;

/// The concept of all these classids: none yet.
pub const CONCEPT: u16 = 0;
const V3: u16 = 0x1000;
/// Facets in a row.
pub const FACETS: usize = 32;
/// Samples of stereo sound that [`heard`] looks at, 100 ms up to the middle of a note.
pub const MOMENT: usize = 4800;

/// What the facets are.
pub const NAMES: [&str; FACETS] = [
    "Key",
    "Edges",
    "Place in time",
    "Pitch",
    "Line",
    "Loudness",
    "Brightness",
    "Partials",
    "Water, left",
    "Water, right",
    "Water, between",
    "Cochlea, low",
    "Cochlea, middle",
    "Cochlea, high",
    "Helix",
    "Vibrato",
    "Certainty",
    "Registers",
    "Finger",
    "Bow speed",
    "Bow force",
    "Contact point",
    "Her line",
    "Her loudness",
    "Her brightness",
    "Her partials",
    "Her helix",
    "Memory",
    "Why: finger",
    "Why: loudness",
    "Why: start",
    "Passes",
];

const PLACE: usize = 2;
const PITCH: usize = 3;
const LINE: usize = 4;
const PARTIALS: usize = 7;
const WATER: usize = 8;
const COCHLEA: usize = 11;
const HELIX: usize = 14;
const VIBRATO: usize = 15;
const CERTAINTY: usize = 16;
const REGISTERS: usize = 17;
const BOW: usize = 18;
const HERS: usize = 22;
const HER_PARTIALS: usize = 25;
const HER_HELIX: usize = 26;
const MEMORY: usize = 27;
const WHY: usize = 28;
const PASSES: usize = 31;
/// Row 0 reads its facets its own way, so they have their own numbers.
const RECIPE: usize = FACETS + 1;
/// Line and loudness kept as motion and not as means of parts, see [`crate::curve`].
/// The places in the row are the same, so a reader has to look at the classid.
const MOTION: [usize; 2] = [FACETS + 2, FACETS + 3];
/// The slowest motion that is not rest, in semitones and in dB a look.
const LEAST: [f64; 2] = [1.0 / 1024.0, 1.0 / 256.0];
/// Version of this carving. A reader that does not know it refuses; the first, without
/// motion, is still read.
pub const SCHEMA: u8 = 2;
/// The instrument: the first bytes of the pinned revision of ndarray.
const INSTRUMENT: [u8; 4] = [0x0c, 0x1a, 0x04, 0x90];

/// Whether rows from elsewhere, a file for instance, can be read here at all.
///
/// # Errors
///
/// What is wrong, in words for the person who opened them.
pub fn check(rows: &[NodeRow]) -> Result<(), &'static str> {
    let Some((first, notes)) = rows.split_first() else { return Err("There is nothing in it.") };
    if first.key.classid() != classid(FACETS) {
        return Err("These are not notes of Strada.");
    }
    let recipe = facet(first, MEMORY).map(|f| (f.facet_classid, f.payload()[0]));
    if !recipe.is_some_and(|(id, v)| id == classid(RECIPE) && (1..=SCHEMA).contains(&v)) {
        return Err("It was written by another version of Strada.");
    }
    let mut end = 0;
    for row in notes {
        let (Some(at), Some(_), Some(_)) = (span(row), facet(row, LINE), facet(row, LINE + 1)) else {
            return Err("A note in it is incomplete.");
        };
        if at[0] < end || at[1] <= at[0] {
            return Err("The notes in it are not in order.");
        }
        end = at[1];
    }
    if notes.is_empty() { Err("There is no note in it.") } else { Ok(()) }
}

/// First look of a note and the one after the last.
pub(crate) fn span(row: &NodeRow) -> Option<[usize; 2]> {
    let t = facet(row, PLACE)?.tiers;
    Some([0, 1].map(|i| usize::from(t[i].as_u16())))
}

/// The same note at another time.
pub(crate) fn moved(row: &NodeRow, [from, end]: [usize; 2]) -> NodeRow {
    let mut row = *row;
    let old = facet(&row, PLACE).zip(span(&row));
    let top = old
        .map_or(0, |(f, [a, b])| (usize::from(f.tiers[2].as_u16()).saturating_sub(a)) * (end - from) / (b - a).max(1));
    let state = facet(&row, PLACE).map_or([0; 12], |f| f.payload());
    let mut b = rails([from, end, from + top, 0, 0, 0].map(|t| t.min(65535) as u16));
    b[6..].copy_from_slice(&state[6..]);
    put(&mut row, PLACE, b);
    row
}

/// Add where a note stands in the harmony: its key behind its pitch, the states its
/// section resembles and the bass behind its place in time, and an edge to the first note
/// of the section. Zeros are "not known".
pub(crate) fn stands(row: &mut NodeRow, s: &Section, bass: Option<u8>, first: usize) {
    let (Some(place), Some(pitch)) = (facet(row, PLACE), facet(row, PITCH)) else { return };
    let (mut place, mut pitch, mut edges) = (place.payload(), pitch.payload(), row.edges.facet().payload());
    pitch[10] = (1 + MODES.len() * s.home + s.mode) as u8;
    pitch[11] = share(s.sure);
    place[6..9].copy_from_slice(&s.near);
    place[9] = bass.map_or(0, |b| 1 + b);
    edges[10..].copy_from_slice(&(first.min(65535) as u16).to_le_bytes());
    put(row, PITCH, pitch);
    put(row, PLACE, place);
    put(row, 1, edges);
}

/// Where a note stands, if it was heard in a recording long enough to tell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    /// Home, semitones above C.
    pub home: usize,
    /// Place in [`MODES`].
    pub mode: usize,
    /// How sure that is, 0..1.
    pub sure: f64,
    /// Named states the section resembles.
    pub near: [u8; 3],
    /// The bass under the note, semitones above home.
    pub bass: Option<usize>,
    /// Row of the first note of the section.
    pub first: usize,
}

/// Read it out of a row.
pub fn standing(row: &NodeRow) -> Option<Standing> {
    let (place, pitch) = (facet(row, PLACE)?.payload(), facet(row, PITCH)?.payload());
    let key = usize::from(pitch[10]).checked_sub(1)?;
    let home = key / MODES.len();
    Some(Standing {
        home,
        mode: key % MODES.len(),
        sure: f64::from(pitch[11]) / 255.0,
        near: [place[6], place[7], place[8]],
        bass: (place[9] > 0).then(|| (usize::from(place[9]) - 1 + 12 - home) % 12),
        first: usize::from(row.edges.facet().tiers[5].as_u16()),
    })
}

/// A note as it is kept, in the units of the line.
pub(crate) struct Kept {
    /// Looks it had.
    pub looks: usize,
    /// MIDI numbers.
    pub line: Curve,
    /// dB.
    pub level: Curve,
    /// 0..1 of twelve parts.
    pub bright: Curve,
    /// Hz, cents and turns; `None` if the note was too short to tell.
    pub vibrato: Option<[f64; 3]>,
    /// The bow is set here.
    pub stroke: bool,
    /// Cents, dB and ms that practice added.
    pub memory: [f64; 3],
}

/// The same note spoken another way: what is given replaces what was there.
pub(crate) fn spoken(row: &NodeRow, line: [f64; 6], level: [f64; 12], vibrato: Option<[f64; 2]>) -> NodeRow {
    let mut row = *row;
    put(&mut row, LINE, rails(line.map(|m| (m * 256.0).round() as u16)));
    put(&mut row, LINE + 1, level.map(loud));
    if facet(&row, VIBRATO).is_some() {
        let mut b = [0; 12];
        if let Some([rate, depth]) = vibrato {
            b[0] = (20.0 * rate).round() as u8;
            b[1] = (2.0 * depth).round().min(255.0) as u8;
        }
        put(&mut row, VIBRATO, b);
    }
    row
}

pub(crate) fn kept(row: &NodeRow, number: usize) -> Option<Kept> {
    let bytes = |f: usize| facet(row, f).map(FacetCascade::payload);
    let [from, end] = span(row)?;
    let looks = end - from;
    let quiet = |b: u8| (f64::from(b) - 255.0) / 2.5;
    let f = facet(row, LINE)?;
    let line = if f.facet_classid == classid(MOTION[0]) {
        let b = f.payload();
        motion(looks, LEAST[0], &b[6..9], &b[9..11], |i| {
            f64::from(u16::from_le_bytes([b[2 * i], b[2 * i + 1]])) / 256.0
        })
    } else {
        Curve::Steps(f.tiers.map(|t| f64::from(t.as_u16()) / 256.0).to_vec())
    };
    let f = facet(row, LINE + 1)?;
    let b = f.payload();
    let level = if f.facet_classid == classid(MOTION[1]) {
        motion(looks, LEAST[1], &b[4..8], &b[8..12], |i| quiet(b[i]))
    } else {
        Curve::Steps(b.map(quiet).to_vec())
    };
    let bright = Curve::Steps(bytes(LINE + 2)?.map(|b| f64::from(b) / 255.0).to_vec());
    let vibrato = bytes(VIBRATO).map(|b| [f64::from(b[0]) / 20.0, f64::from(b[1]) / 2.0, f64::from(b[2]) / 256.0]);
    let memory = bytes(MEMORY)
        .map_or([0.0; 3], |b| [f64::from(b[0]) - 128.0, (f64::from(b[1]) - 128.0) / 6.0, f64::from(b[2]) - 128.0]);
    Some(Kept { looks, line, level, bright, vibrato, stroke: edges(row)[4] == number, memory })
}

/// Nodes of a motion as they lie in a facet: values, speeds, and the places of those in
/// the middle in looks. Zero is no place: that is where the first one is.
fn motion(looks: usize, least: f64, speeds: &[u8], between: &[u8], value: impl Fn(usize) -> f64) -> Curve {
    let last = looks.saturating_sub(1) as f64;
    let middle = between.as_chunks::<2>().0.iter().map(|b| f64::from(u16::from_le_bytes(*b)));
    let places = core::iter::once(0.0).chain(middle).chain(core::iter::once(last));
    let all = places.zip(speeds).enumerate().filter(|(i, (p, _))| *i == 0 || *p > 0.0);
    Curve::Motion(all.map(|(i, (p, s))| [p, value(i), speed_from(*s, least)]).collect())
}

/// And there.
fn moves(row: &mut NodeRow, which: usize, line: &[f64]) {
    let nodes = [3, 4][which];
    let Curve::Motion(all) = Curve::motion(line, nodes) else { return };
    let (mut b, mut places) = ([0u8; 12], [[0u8; 2]; 2]);
    // where the line is too short for all of them, those in front of the last are missing
    for (k, [at, value, speed]) in all.iter().enumerate() {
        let i = if k + 1 == all.len() && k > 0 { nodes - 1 } else { k };
        if i > 0 && i + 1 < nodes {
            places[i - 1] = (*at as u16).to_le_bytes();
        }
        let s = speed_to(*speed, LEAST[which]);
        if which == 0 {
            b[2 * i..2 * i + 2].copy_from_slice(&((value * 256.0).round().clamp(0.0, 65535.0) as u16).to_le_bytes());
            b[6 + i] = s;
        } else {
            b[i] = loud(*value);
            b[4 + i] = s;
        }
    }
    if which == 0 {
        b[9..11].copy_from_slice(&places[0]);
    } else {
        b[8..].copy_from_slice(places.as_flattened());
    }
    put(row, LINE + which, b);
    name(row, LINE + which, classid(MOTION[which]));
}

/// Give a facet in the value part another classid.
fn name(row: &mut NodeRow, facet: usize, id: u32) {
    row.value[16 * (facet - 2)..][..4].copy_from_slice(&id.to_le_bytes());
}

fn classid(facet: usize) -> u32 {
    compose_classid(CONCEPT, V3 | facet as u16)
}

fn put(row: &mut NodeRow, facet: usize, payload: [u8; 12]) {
    let mut b = [0; 16];
    b[..4].copy_from_slice(&classid(facet).to_le_bytes());
    b[4..].copy_from_slice(&payload);
    if facet == 1 {
        row.edges = EdgeBlock::from_bytes(&b);
    } else {
        row.value[16 * (facet - 2)..][..16].copy_from_slice(&b);
    }
}

/// Facet 1..32 of a row, or nothing if it is not there.
pub fn facet(row: &NodeRow, facet: usize) -> Option<FacetCascade> {
    let b = if facet == 1 { *row.edges.as_bytes() } else { row.value.as_chunks::<16>().0[facet - 2] };
    let f = FacetCascade::from_bytes(&b);
    (f.facet_classid != 0).then_some(f)
}

/// The rows a row leads to: the note before, the one after, the same moment of the
/// figure before and after, and where its stroke began. 0 is no edge. A sixth leads to the
/// beginning of its section, see [`standing`].
pub fn edges(row: &NodeRow) -> [usize; 5] {
    let t = row.edges.facet().tiers;
    core::array::from_fn(|i| usize::from(t[i].as_u16()))
}

/// Six rails. A rail is two bytes and lies there as `fine, coarse`.
fn rails(r: [u16; 6]) -> [u8; 12] {
    let mut out = [0; 12];
    for (o, r) in out.as_chunks_mut::<2>().0.iter_mut().zip(r) {
        *o = r.to_le_bytes();
    }
    out
}

/// Pitch as a MIDI number, not a number where there is none.
fn height(hz: f64) -> f64 {
    if hz > 0.0 { 69.0 + 12.0 * (hz / 440.0).log2() } else { f64::NAN }
}

/// Semitone and 256th.
fn semitones(hz: f64) -> u16 {
    (height(hz) * 256.0).round().clamp(0.0, 65535.0) as u16
}

/// 0.4 dB a step, 255 is full.
fn loud(db: f64) -> u8 {
    (255.0 + 2.5 * db).round().clamp(0.0, 255.0) as u8
}

fn share(x: f64) -> u8 {
    (255.0 * x).round().clamp(0.0, 255.0) as u8
}

/// 128 is zero.
fn side(x: f64) -> u8 {
    (128.0 + x).round().clamp(0.0, 255.0) as u8
}

/// Means of `N` equal parts of a note, over what was heard there.
fn parts<const N: usize>(all: &[f64], [from, end]: [usize; 2]) -> [Option<f64>; N] {
    let n = end - from;
    core::array::from_fn(|i| {
        let (a, b) = (from + i * n / N, from + ((i + 1) * n).div_ceil(N));
        let heard = all.get(a..b.min(all.len()))?.iter().filter(|x| x.is_finite());
        let (sum, count) = heard.fold((0.0, 0), |(s, c), x| (s + x, c + 1));
        (count > 0).then(|| sum / f64::from(count))
    })
}

fn along<T>(all: &[T], k: &Knot, get: impl Fn(&T) -> f64, code: impl Fn(f64) -> u8) -> [u8; 12] {
    let v: Vec<f64> = all.iter().take(k.span[1]).skip(k.span[0]).map(get).collect();
    parts::<12>(&v, [0, k.span[1] - k.span[0]]).map(|x| x.map_or(0, &code))
}

/// Pitch of six parts of a note.
fn line(all: &[f64], k: &Knot) -> [u8; 12] {
    let mut high: Vec<f64> = all.iter().take(k.span[1]).skip(k.span[0]).map(|hz| height(*hz)).collect();
    high.resize(k.span[1] - k.span[0], f64::NAN);
    slow_line(&high)
}

fn slow_line(high: &[f64]) -> [u8; 12] {
    rails(parts::<6>(high, [0, high.len()]).map(|x| x.map_or(0, |m| (m * 256.0).round() as u16)))
}

/// A regular swing around a slow line: Hz, cents and turns at the beginning. `None` for
/// a note too short to tell, zeros where nothing swings.
///
/// Line and swing are fitted together, the line as a cubic. Taking the swing from what a
/// smoothed line leaves over lost a quarter of it.
fn vibrato(high: &[f64]) -> Option<[f64; 3]> {
    if high.len() < 25 || high.iter().any(|h| !h.is_finite()) {
        return None;
    }
    let n = high.len();
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    let mut slow: Vec<Vec<f64>> = Vec::new();
    let clear = |slow: &[Vec<f64>], mut v: Vec<f64>| {
        for p in slow {
            let d = dot(p, &v);
            v.iter_mut().zip(p).for_each(|(x, p)| *x -= d * p);
        }
        v
    };
    for degree in 0..4 {
        let power = (0..n).map(|t| (2.0 * t as f64 / (n - 1) as f64 - 1.0).powi(degree)).collect();
        let p = clear(&slow, power);
        let size = dot(&p, &p).sqrt();
        slow.push(p.iter().map(|x| x / size).collect());
    }
    let rest = clear(&slow, high.iter().map(|h| 100.0 * h).collect());
    let whole = dot(&rest, &rest);
    let fit = |rate: f64| {
        let wave = |f: fn(f64) -> f64| clear(&slow, (0..n).map(|t| f(TAU * rate * t as f64 / 100.0)).collect());
        let (c, s) = (wave(f64::cos), wave(f64::sin));
        let (cc, ss, cs, c, s) = (dot(&c, &c), dot(&s, &s), dot(&c, &s), dot(&c, &rest), dot(&s, &rest));
        let det = cc * ss - cs * cs;
        let (a, b) = ((c * ss - s * cs) / det, (s * cc - c * cs) / det);
        (a * c + b * s, rate, a, b)
    };
    let (told, rate, c, s) = (80..=160).map(|r| fit(f64::from(r) / 20.0)).max_by(|a, b| a.0.total_cmp(&b.0))?;
    let depth = c.hypot(s);
    // sin(wt + phase) = sin(wt) cos(phase) + cos(wt) sin(phase)
    let swings = depth > 1.5 && told > 0.35 * whole;
    Some(if swings { [rate, depth, (c.atan2(s) / TAU).rem_euclid(1.0)] } else { [0.0; 3] })
}

/// The intonation: the tempered pitch as place, what stands beside it as residue.
fn intonation(semitones: u16) -> [u8; 12] {
    let midi = f64::from(semitones) / 256.0;
    let near = midi.round();
    let mut out = [0; 12];
    out[0] = near as u8 % 12;
    out[1] = near as u8 / 12;
    out[6..].copy_from_slice(&helix::signed(near as u8, 2.0 * (midi - near)));
    out
}

fn middle(mut v: Vec<u16>) -> u16 {
    v.sort_unstable();
    v.get(v.len() / 2).copied().unwrap_or(0)
}

/// The notes of a passage as rows, with what the lifted line alone says.
pub fn rows(p: &Passage) -> Vec<NodeRow> {
    let sung = &p.track.sung;
    let knots = &p.knots[..p.knots.len().min(65535)];
    // a recording is recognised by its own line
    let name =
        sung.iter().fold(0x811c_9dc5u32, |h, s| (h ^ u32::from(semitones(f64::from(s.hz)))).wrapping_mul(0x0100_0193));
    let mint = |kind: usize, figure: usize, stroke: usize, note: usize| {
        let [a, b] = [(name >> 16) as u16, name as u16];
        let tail = ReadMode::PLUG_AND_PLAY_V3.tail_variant;
        NodeRow {
            key: NodeGuid::mint_for(tail, classid(kind), a, b, figure as u16, stroke as u16, 0, note as u32),
            edges: EdgeBlock::default(),
            value: [0; 480],
        }
    };
    // the recording itself, under a classid of its own
    let mut first = mint(FACETS, 0, 0, 0);
    put(&mut first, 1, rails([0, u16::from(!knots.is_empty()), 0, 0, 0, 0]));
    put(&mut first, PLACE, rails([0, sung.len().min(65535) as u16, 0, 0, 0, 0]));
    let mut recipe = [0; 16];
    recipe[..4].copy_from_slice(&classid(RECIPE).to_le_bytes());
    recipe[4] = SCHEMA;
    recipe[5..9].copy_from_slice(&INSTRUMENT);
    first.value[16 * (MEMORY - 2)..][..16].copy_from_slice(&recipe);
    let mut rows = vec![first];

    let tune = p.track_to_play().tune(Clock::Pal, 0);
    let mut next = tune.iter().peekable();
    let mut regs = Registers::default();
    let hz: Vec<f64> = sung.iter().map(|s| f64::from(s.hz)).collect();
    let mut back = vec![0; knots.len()];
    for (i, k) in knots.iter().enumerate() {
        if let Some(j) = k.same {
            back[j] = back[j].max(i + 1);
        }
    }
    let mut stroke = 0;
    for (i, k) in knots.iter().enumerate() {
        if k.stroke {
            stroke = i + 1;
        }
        let mut figure = i;
        while let Some(j) = knots[figure].same {
            figure = j;
        }
        let mut row = mint(0, figure + 1, stroke, i + 1);
        let after = if i + 1 < knots.len() { i + 2 } else { 0 };
        let to = [i, after, k.same.map_or(0, |j| j + 1), back[i], stroke, 0];
        put(&mut row, 1, rails(to.map(|r| r as u16)));

        let [from, end] = k.span;
        let of = &sung[from..end];
        let top = of.iter().enumerate().max_by(|a, b| a.1.level.total_cmp(&b.1.level)).map_or(0, |(t, _)| t);
        put(&mut row, PLACE, rails([from, end, from + top, 0, 0, 0].map(|t| t.min(65535) as u16)));
        let heights: Vec<u16> = hz[from..end].iter().map(|h| semitones(*h)).collect();
        let pitch = middle(heights.clone());
        let least = heights.iter().copied().min().unwrap_or(0);
        let most = heights.iter().copied().max().unwrap_or(0);
        put(&mut row, PITCH, rails([pitch, heights[0], heights[heights.len() - 1], least, most, 0]));
        let high: Vec<f64> = hz[from..end].iter().map(|h| height(*h)).collect();
        // a single wild look is no motion, and no vibrato
        let mut high: Vec<f64> = (0..high.len())
            .map(|t| {
                let a = t.saturating_sub(1).min(high.len().saturating_sub(3));
                let mut near = high[a..high.len().min(a + 3)].to_vec();
                near.sort_by(f64::total_cmp);
                if near.len() == 3 && (high[t] - near[1]).abs() > 1.0 { near[1] } else { high[t] }
            })
            .collect();
        if let Some([rate, depth, phase]) = vibrato(&high) {
            for (t, h) in high.iter_mut().enumerate() {
                *h -= 0.01 * depth * (TAU * (phase + rate * t as f64 / 100.0)).sin();
            }
            let mut b = [0; 12];
            b[0] = (20.0 * rate).round() as u8;
            b[1] = (2.0 * depth).round().min(255.0) as u8;
            b[2] = (256.0 * phase) as u8;
            put(&mut row, VIBRATO, b);
        }
        contours(&mut row, LINE + 1, sung, k);
        moves(&mut row, 0, &high);
        moves(&mut row, 1, &of.iter().map(|s| f64::from(s.level)).collect::<Vec<_>>());
        put(&mut row, HELIX, intonation(pitch));
        put(&mut row, CERTAINTY, along(sung, k, |s| f64::from(s.clear), |x| share(0.5 * x)));
        let now = ((LEAD + 10 * from as u64 + 1) as f64 * Clock::Pal.hz() / 1000.0) as u64;
        while let Some(w) = next.next_if(|w| w.cycle < now) {
            regs.store(w.reg, w.value);
        }
        // frequency, width, control, envelope, and the volume the line is carried by
        let mut b = [0; 12];
        b[..7].copy_from_slice(&regs.0[..7]);
        b[7] = regs.0[24];
        put(&mut row, REGISTERS, b);
        rows.push(row);
    }
    rows
}

fn contours(row: &mut NodeRow, at: usize, sung: &[Sung], k: &Knot) {
    let there = |s: &Sung, x: f32| if s.hz > 0.0 { f64::from(x) } else { f64::NAN };
    put(row, at, along(sung, k, |s| there(s, s.level), loud));
    put(row, at + 1, along(sung, k, |s| there(s, s.bright), share));
}

/// Twelve partials of `hz` in the last 43 ms, the strongest full.
fn partials(pcm: impl ExactSizeIterator<Item = f64> + Clone, hz: f64) -> [u8; 12] {
    const N: usize = 2048;
    let skip = pcm.len().saturating_sub(N);
    let size: [f64; 12] = core::array::from_fn(|h| {
        let w = TAU * hz * (h + 1) as f64 / RATE;
        if w > 3.0 {
            return 0.0;
        }
        let (mut a, mut b) = (0.0, 0.0);
        for (i, x) in pcm.clone().skip(skip).enumerate() {
            let hann = 0.5 - 0.5 * (TAU * (i as f64 + 0.5) / N as f64).cos();
            (a, b) = (x * hann + 2.0 * w.cos() * a - b, a);
        }
        (a * a + b * b - 2.0 * w.cos() * a * b).max(0.0).sqrt()
    });
    let top = size.iter().copied().fold(1e-9, f64::max);
    size.map(|s| loud(20.0 * (s / top).max(1e-9).log10()))
}

/// Add what the sound itself says: partials, the two openings, and the cochlea.
pub fn heard(row: &mut NodeRow, moment: &[[f32; 2]]) {
    let Some(f) = facet(row, PITCH) else { return };
    let hz = 440.0 * 2f64.powf((f64::from(f.tiers[0].as_u16()) / 256.0 - 69.0) / 12.0);
    let mono = moment.iter().map(|s| 0.5 * f64::from(s[0] + s[1]));
    put(row, PARTIALS, partials(mono.clone(), hz));
    let mut ears: [Cochlea; 3] = Default::default();
    let speed = rates();
    for (s, m) in moment.iter().zip(mono) {
        for (ear, x) in ears.iter_mut().zip([f64::from(s[0]), f64::from(s[1]), m]) {
            ear.hear(x, speed);
        }
    }
    let size = |z: Complex| loud(20.0 * z.re.hypot(z.im).max(1e-9).log10());
    for (side, ear) in ears[..2].iter().enumerate() {
        put(row, WATER + side, core::array::from_fn(|k| size(ear.place(place(k)))));
    }
    const { assert!(WAVES == 12) };
    put(
        row,
        WATER + 2,
        core::array::from_fn(|k| {
            let (l, r) = (ears[0].place(place(k)), ears[1].place(place(k)));
            let turn = (l.im * r.re - l.re * r.im).atan2(l.re * r.re + l.im * r.im) / TAU;
            (turn.rem_euclid(1.0) * 256.0) as u8
        }),
    );
    for third in 0..3 {
        let cell = |k: usize| if 12 * third + k < PLACES { size(ears[2].place(12 * third + k)) } else { 0 };
        put(row, COCHLEA + third, core::array::from_fn(cell));
    }
}

/// Add how she played it.
pub(crate) fn played(row: &mut NodeRow, k: &Knot, take: &Take) {
    let finger: Vec<f64> = take.bow.iter().map(|b| f64::from(b.pitch_hz)).collect();
    put(row, BOW, line(&finger, k));
    put(row, BOW + 1, along(&take.bow, k, |b: &BowFrame| f64::from(b.speed), |x| side(100.0 * x)));
    put(row, BOW + 2, along(&take.bow, k, |b| f64::from(b.force), |x| share(x / 5.0)));
    put(row, BOW + 3, along(&take.bow, k, |b| f64::from(b.contact), |x| share(4.0 * x)));
    let sung = &take.track.sung;
    let hz: Vec<f64> = sung.iter().map(|s| f64::from(s.hz)).collect();
    put(row, HERS, line(&hz, k));
    contours(row, HERS + 1, sung, k);
    let of = hz.get(k.span[0]..k.span[1].min(hz.len())).unwrap_or(&[]);
    let pitch = middle(of.iter().filter(|h| **h > 0.0).map(|h| semitones(*h)).collect());
    if pitch > 0 {
        let end = (usize::midpoint(k.span[0], k.span[1]) * HOP + 1024).min(take.sound.len());
        let pcm = take.sound[end.saturating_sub(2048)..end].iter().map(|x| f64::from(*x));
        put(row, HER_PARTIALS, partials(pcm, 440.0 * 2f64.powf((f64::from(pitch) / 256.0 - 69.0) / 12.0)));
        put(row, HER_HELIX, intonation(pitch));
    }
}

/// Add what she learned.
pub(crate) fn learned(row: &mut NodeRow, k: &Knot, why: &[CausalEdge64; 3], passes: &[u8; 12]) {
    let m = k.memory;
    let mut b = [0; 12];
    // cents, sixths of a dB, ms
    b[0] = side(f64::from(m.cents));
    b[1] = side(6.0 * f64::from(m.level));
    b[2] = side(f64::from(m.start));
    put(row, MEMORY, b);
    for (i, e) in why.iter().enumerate() {
        let mut b = [0; 12];
        b[..8].copy_from_slice(&e.to_le_bytes());
        put(row, WHY + i, b);
    }
    put(row, PASSES, *passes);
}

/// Add what her bow arm knows of the tone of this note: four bytes behind the three
/// corrections, as in [`Muscle::to_bytes`]. Zeros are "not known", as in rows that were
/// written before there was such a memory.
pub fn feels(row: &mut NodeRow, hand: &[u8; Muscle::BYTES]) {
    let Some(at) = tone(row) else { return };
    let here = &hand[Muscle::EACH * at..][..Muscle::EACH];
    if here.iter().any(|b| *b > 0) {
        let mut b = facet(row, MEMORY).map_or([0; 12], |f| f.payload());
        if facet(row, MEMORY).is_none() {
            b[..3].fill(128); // nothing to correct
        }
        b[3..3 + Muscle::EACH].copy_from_slice(here);
        put(row, MEMORY, b);
    }
}

/// Facets of row 0 that hold the title, and how many bytes that are.
const TITLE: core::ops::Range<usize> = PITCH..HELIX - 2;
const LETTERS: usize = 12 * (TITLE.end - TITLE.start);

/// Give the recording a title. What does not fit is left out.
pub fn entitle(first: &mut NodeRow, title: &str) {
    let end = title.floor_char_boundary(LETTERS);
    let mut letters = [0; LETTERS];
    letters[..end].copy_from_slice(&title.as_bytes()[..end]);
    for (f, b) in TITLE.zip(letters.as_chunks::<12>().0) {
        put(first, f, *b);
    }
}

/// The title, if it has one.
pub fn title(first: &NodeRow) -> Option<String> {
    let letters: Vec<u8> = TITLE.filter_map(|f| facet(first, f)).flat_map(|f| f.payload()).collect();
    let end = letters.iter().position(|b| *b == 0).unwrap_or(letters.len());
    core::str::from_utf8(&letters[..end]).ok().filter(|t| !t.is_empty()).map(str::to_owned)
}

/// What the rows of a piece know of the violin, for an arm.
pub fn feel(rows: &[NodeRow]) -> [u8; Muscle::BYTES] {
    let mut hand = [0; Muscle::BYTES];
    for row in rows.iter().skip(1) {
        if let (Some(at), Some(m)) = (tone(row), facet(row, MEMORY)) {
            let kept = &m.payload()[3..3 + Muscle::EACH];
            if kept.iter().any(|b| *b > 0) {
                hand[Muscle::EACH * at..][..Muscle::EACH].copy_from_slice(kept);
            }
        }
    }
    hand
}

fn tone(row: &NodeRow) -> Option<usize> {
    facet(row, PITCH).map(|f| Muscle::place(f64::from(f.tiers[0].as_u16()) / 256.0))
}

const _: () = assert!(PASSES + 1 == FACETS && FRAME * 100 == MOMENT);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ear::centre;
    use crate::lift::Track;
    use crate::passage::Coach;
    use lance_graph_contract::canonical_node::{NodeRowPacket, node_rows_from_le_bytes};
    use lance_graph_contract::facet::SemanticPrefix;
    use lance_graph_contract::soa_envelope::SoaEnvelope;

    fn line(notes: &[f32]) -> Track {
        let look = |m: f32, i: usize| Sung {
            hz: 440.0 * 2f32.powf((m - 69.0) / 12.0),
            level: -6.0,
            bright: 0.2,
            clear: 1.0,
            stroke: i == 0,
        };
        let sung = notes.iter().flat_map(|&m| (0..30).map(move |i| look(m, i))).collect();
        Track { sung, picture: Vec::new() }
    }

    /// A figure, something else, and the figure a fourth higher.
    fn piece() -> Vec<NodeRow> {
        let notes = [69.0, 71.0, 72.0, 76.0, 74.0, 69.0, 60.0, 60.0, 67.0, 74.0, 76.0, 77.0, 81.0, 79.0, 74.0];
        rows(&Passage::new(line(&notes)))
    }

    #[test]
    fn the_rows_are_lance_graphs_and_the_edges_go_through_the_piece_and_back() {
        let rows = piece();
        let bytes = NodeRowPacket::new(&rows, 0).as_le_bytes().to_vec();
        assert_eq!(bytes.len(), 16 * 512);
        // copied to where a row may lie, and read without decoding
        let mut home = rows.clone();
        let room = unsafe { core::slice::from_raw_parts_mut(home.as_mut_ptr().cast::<u8>(), bytes.len()) };
        room.copy_from_slice(&bytes);
        let again = node_rows_from_le_bytes(room).unwrap();
        let (mut at, mut seen) = (edges(&again[0])[1], Vec::new());
        while at != 0 {
            seen.push(at);
            at = edges(&again[at])[1];
        }
        assert_eq!(seen, (1..16).collect::<Vec<_>>());
        assert!((2..16).all(|i| edges(&again[edges(&again[i])[0]])[1] == i));
    }

    #[test]
    fn a_prefix_finds_the_same_moment_of_a_figure_and_nothing_else() {
        let rows = piece();
        let key = |i: usize| FacetCascade::from_bytes(rows[i].key.as_bytes());
        // classid is two tiles, the recording two, the figure one
        let moment = SemanticPrefix::of(key(3), 5);
        let found: Vec<_> = (0..rows.len()).filter(|i| moment.matches(key(*i))).collect();
        assert_eq!(found, [3, 12]);
        assert_eq!((edges(&rows[3])[3], edges(&rows[12])[2]), (12, 3));
        let recording = SemanticPrefix::of(key(3), 4);
        assert_eq!((0..rows.len()).filter(|i| recording.matches(key(*i))).count(), 15);
    }

    #[test]
    fn what_the_arm_has_felt_survives_in_the_rows() {
        let mut coach = Coach::new(Passage::new(line(&[69.0, 76.0, 72.0])));
        coach.pass();
        let rows = coach.graph();
        let hand = feel(&rows);
        // both ways on the tones that were played, and no others
        let known: Vec<usize> = (0..hand.len()).filter(|i| hand[*i] > 0).map(|i| i / Muscle::EACH).collect();
        assert!(!known.is_empty() && known.iter().all(|t| [36, 43, 39].contains(t)), "{known:?}");
        let mut arm = Muscle::default();
        arm.learn(&hand);
        assert_eq!(arm.to_bytes(), hand);
        // and her corrections are still beside it
        assert!((0..3).any(|i| facet(&rows[1], MEMORY).unwrap().payload()[i] != 128));
        // rows that know nothing of it are still good
        let old = piece();
        assert!(check(&old).is_ok() && feel(&old) == [0; Muscle::BYTES]);
    }

    #[test]
    fn a_recording_has_a_title() {
        let mut rows = piece();
        assert_eq!(title(&rows[0]), None);
        entitle(&mut rows[0], "Dorisch, über Wasser");
        assert_eq!(title(&rows[0]).as_deref(), Some("Dorisch, über Wasser"));
        entitle(&mut rows[0], &"ü".repeat(200));
        assert_eq!(title(&rows[0]).unwrap().len(), LETTERS);
        assert!(check(&rows).is_ok());
    }

    #[test]
    fn one_wild_look_makes_neither_a_vibrato_nor_a_glide() {
        let mut track = line(&[69.0, 76.0]);
        // the last look of the first note is an octave off, as if it were the next one's
        track.sung[29].hz = 880.0;
        let rows = rows(&Passage::new(track));
        assert_eq!(facet(&rows[1], VIBRATO).unwrap().payload()[1], 0);
        let k = kept(&rows[1], 1).unwrap();
        assert!(k.line.parts::<30>(k.looks).iter().all(|m| (m - 69.0).abs() < 0.05), "{:?}", k.line);
    }

    #[test]
    fn all_thirty_two_facets_are_there_once_it_was_heard_and_practised() {
        let p = Passage::new(line(&[69.0, 76.3, 72.0]));
        let mut coach = Coach::new(p);
        coach.pass();
        coach.pass();
        let mut rows = coach.graph();
        let row = &mut rows[2];
        assert!((PARTIALS..HELIX).all(|f| facet(row, f).is_none()));
        // an E with a strong third partial, its right channel a quarter turn behind
        let hz = 440.0 * 2f64.powf(7.3 / 12.0);
        let tone = |t: f64| ((TAU * hz * t).sin() + 0.5 * (TAU * 3.0 * hz * t).sin()) * 0.3;
        let pcm: Vec<[f32; 2]> = (0..MOMENT)
            .map(|i| i as f64 / RATE)
            .map(|t| [tone(t) as f32, tone(t - 0.25 / centre(place(6))) as f32])
            .collect();
        heard(row, &pcm);
        for (f, name) in NAMES.iter().enumerate().skip(1) {
            let id = if f == LINE || f == LINE + 1 { MOTION[f - LINE] } else { f };
            assert_eq!(facet(row, f).map(|x| x.facet_classid), Some(0x1000 + id as u32), "{name}");
        }
        let p = facet(row, PARTIALS).unwrap().payload();
        assert!(p[0] == 255 && (236..244).contains(&p[2]) && p[1] < 120, "{p:?}");
        let between = facet(row, WATER + 2).unwrap().payload()[6];
        assert!(between.abs_diff(64) < 8, "{between}");
        // 76.3 stands 30 cents above its place: upper half of the sphere, the E above
        // middle C; what she played stands there too
        for f in [HELIX, HER_HELIX] {
            let h = facet(row, f).unwrap().payload();
            assert!(h[0] == 4 && h[1] == 6 && h[9] >= 128, "{h:?}");
        }
    }
}
