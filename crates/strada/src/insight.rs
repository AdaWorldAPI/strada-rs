//! Playing with the music's own reasons: theory, method, feeling.
//!
//! [`crate::reason`] has read the score to its end, so a player need not guess whether a
//! resolution comes. She knows, as one does who has practised, and plans every arrival from
//! behind ([`plan`]): the way to it begins at the last arrival of the same weight, grows, drives
//! on and gives way at the end. Before a deception she plays as if the wish came true.
//!
//! What was learnt from other pieces ([`crate::belief`]) is what somebody expects who does not know
//! the end. The player does not need it for herself, but for them: what they do not see
//! coming weighs more and gets more room.
//!
//! The plan says how it must land. Whether it does is for the ear ([`Ear`]): registers, stops and
//! the room do with a plan what they like, and the nuance comes from what is heard.
//!
//! An ascent grows from its first tone, one voice alone is free in time, all voices in one
//! tone get everything there is. The state out of the 219 colours it: arousal the tempo,
//! dominance the force, brightness and sacredness the stops.
//!
//! These rules are this instrument's reading of common practice. Nobody has compared them with
//! recordings of players.

use crate::band::*;
use crate::belief::{self, Belief, NEXT};
use crate::reason::{Kind, Reason};
use lance_graph_contract::qualia_profile::named;

/// How one beat is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// Factor on the tempo.
    pub pace: f32,
    /// Factor on the loudness.
    pub swell: f32,
    /// Organ stops.
    pub stops: u16,
    /// Where the music breaks, the curve of the tempo and that of the loudness do not run on
    /// into this beat but begin anew with it.
    pub lift: [bool; 2],
    /// Key the beat stands in: semitones above C, and whether it is minor.
    pub home: (usize, bool),
    /// Whether a sweep over the strings of a harp fills this beat and ends on the next.
    pub sweep: bool,
}

impl Touch {
    /// As written.
    pub const PLAIN: Touch =
        Touch { pace: 1.0, swell: 1.0, stops: EIGHT | FOUR, lift: [false; 2], home: (0, false), sweep: false };
}

/// A curve ruler: the smooth line through the beats, at `at` between them. It touches the beats
/// to come as well as those that were, so it is never late.
fn ruler(v: impl Fn(usize) -> f64, lift: impl Fn(usize) -> bool, n: usize, at: f64) -> f64 {
    let b = (at.max(0.0) as usize).min(n - 1);
    let u = (at - b as f64).clamp(0.0, 1.0);
    let next = if b + 1 < n && !lift(b + 1) { b + 1 } else { b };
    let last = if b > 0 && !lift(b) { b - 1 } else { b };
    let after = if next > b && next + 1 < n && !lift(next + 1) { next + 1 } else { next };
    let (p, q) = (v(b), v(next));
    // where it turns it lies flat, so that it never goes beyond the beats
    let slope = |a: f64, c: f64| if a * c > 0.0 { 2.0 * a * c / (a + c) } else { 0.0 };
    let (s, t) = (slope(p - v(last), q - p), slope(q - p, v(after) - q));
    let (u2, u3) = (u * u, u * u * u);
    p + (q - p) * (3.0 * u2 - 2.0 * u3) + s * (u3 - 2.0 * u2 + u) + t * (u3 - u2)
}

/// The touch at any moment, `at` in beats.
pub fn along(touches: &[Touch], at: f64) -> Touch {
    let n = touches.len();
    if n == 0 {
        return Touch::PLAIN;
    }
    let pace = ruler(|b| f64::from(touches[b].pace), |b| touches[b].lift[0], n, at) as f32;
    let swell = ruler(|b| f64::from(touches[b].swell), |b| touches[b].lift[1], n, at) as f32;
    Touch { pace, swell, ..touches[(at.max(0.0) as usize).min(n - 1)] }
}

/// From one stop to nearly all of them.
const LADDER: [u16; 7] = [
    EIGHT | FOUR,
    EIGHT | FOUR | TWO,
    SIXTEEN | EIGHT | FOUR | TWELFTH | TWO,
    PLENUM,
    PLENUM | TRUMPET,
    PLENUM | TRUMPET | TROMBONE,
    PLENUM | TRUMPET | TROMBONE | CLARION | BOMBARDE,
];

/// How little a listener who knows other pieces sees coming what follows each beat, 0..1.
pub fn surprise(r: &Reason, beliefs: &[Belief]) -> Vec<f64> {
    let mut out = vec![0.5; r.beats.len()];
    for (beat, row) in belief::placed(&r.beats) {
        if let Some(b) = belief::expect(beliefs, &row) {
            out[beat] = if b.says == row[NEXT] { 1.0 - b.likely } else { 1.0 };
        }
    }
    out
}

/// An arrival and the way to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal {
    /// First beat of the way.
    pub from: usize,
    /// Beat of the arrival.
    pub at: usize,
    /// What arrives.
    pub kind: Kind,
    /// How much it weighs, 0..1.
    pub weight: f64,
}

/// Every arrival of the piece, planned from its outcome. Two that fall on one beat are one.
pub fn plan(r: &Reason, beliefs: &[Belief]) -> Vec<Goal> {
    let surprise = surprise(r, beliefs);
    let mut goals: Vec<Goal> = Vec::new();
    for m in &r.moments {
        let weight = match m.kind {
            Kind::Reunion => 0.9,
            Kind::Union => 0.7,
            Kind::Release => 0.6,
            Kind::Deceive => 0.45,
            Kind::Resolve => 0.25,
            _ => continue,
        };
        let at = m.span[0] / r.split;
        if at == 0 || at >= r.beats.len() {
            continue;
        }
        goals.push(Goal { from: 0, at, kind: m.kind, weight: weight * (0.8 + 0.4 * surprise[at - 1]) });
    }
    // where nothing arrives there is no way to the end either, and a page is read in time
    if !goals.is_empty() {
        goals.push(Goal { from: 0, at: r.beats.len() - 1, kind: Kind::Release, weight: 1.0 });
    }
    goals.sort_by(|a, b| a.at.cmp(&b.at).then(b.weight.total_cmp(&a.weight)));
    goals.dedup_by_key(|g| g.at);
    for i in 0..goals.len() {
        let g = goals[i];
        // small arrivals lie on the way to great ones, and not the other way round
        let last = goals[..i].iter().rev().find(|o| o.weight >= g.weight).map_or(0, |o| o.at);
        goals[i].from = last.max(g.at.saturating_sub(2 + (30.0 * g.weight) as usize));
    }
    goals
}

/// A touch for every beat.
pub fn touches(r: &Reason, beliefs: &[Belief]) -> Vec<Touch> {
    let n = r.beats.len();
    let (mut pace, mut level, mut add, mut only) = (vec![1.0f64; n], vec![0.0f64; n], vec![0u16; n], vec![0u16; n]);
    // the tension of the next two bars is already in the hand
    let ahead = |b: usize| {
        let w = &r.beats[b..(b + 8).min(n)];
        w.iter().map(|x| x.tension).sum::<f64>() / w.len() as f64
    };
    let calm: f64 = (0..n).map(ahead).sum::<f64>() / n.max(1) as f64;
    for (b, l) in level.iter_mut().enumerate() {
        *l = 9.0 * (ahead(b) - calm) + 2.0 * (r.beats[b].tension - ahead(b));
    }
    let mut lift = vec![[false; 2]; n];
    let goals = plan(r, beliefs);
    for g in &goals {
        // time gives way up to the arrival, and there it goes on as before
        lift[g.at][0] |= g.weight > 0.35;
        lift[g.at][1] |= matches!(g.kind, Kind::Deceive | Kind::Union);
        let long = (g.at - g.from) as f64;
        // the last beats before the arrival, in which time gives way
        let bend = (1.0 + 3.0 * g.weight).min(long);
        for b in g.from..g.at {
            let u = (b - g.from + 1) as f64 / long;
            level[b] += 5.0 * g.weight * (u * u - 1.0 / 3.0);
            pace[b] *= 1.0 + 0.06 * g.weight * (core::f64::consts::PI * u).sin();
            let near = 1.0 - ((g.at - b) as f64 - 1.0) / bend;
            // who knows that it will not come does not let on
            if near > 0.0 && g.kind != Kind::Deceive {
                pace[b] *= 1.0 - 0.22 * g.weight * near * near;
            }
        }
    }
    for m in &r.moments {
        let (from, to) = (m.span[0] / r.split, (m.span[1] / r.split).min(n));
        if from >= n || from >= to {
            continue;
        }
        let long = (to - from) as f64;
        // what the state adds to the technique, each axis against the middle of all
        let axis = |i: usize, mean: f64| named(m.state).map_or(0.0, |q| f64::from(q.pcs[i]) / 100.0 - mean);
        let (aroused, strong, bright, sacred) = (axis(1, 0.36), axis(2, 0.56), axis(4, 0.57), axis(9, 0.45));
        match m.kind {
            // what it wishes for is planned from where it comes
            Kind::Expect => {}
            Kind::Suspend => {
                pace[from] *= 0.94;
                level[from] += 1.5;
            }
            Kind::Resolve => level[from] -= 1.0,
            Kind::Deceive => {
                // the floor is gone: a moment of time, and quiet
                pace[from] *= 0.86;
                (from..(from + 3).min(n)).for_each(|b| level[b] -= 4.0 - (b - from) as f64);
                only[from] |= CELESTE | FOUR;
            }
            Kind::Release => {
                pace[from] *= 0.94;
                (from..to).for_each(|b| level[b] -= 1.5 * (b - from) as f64 / long);
            }
            Kind::Ascend => {
                for b in from..to {
                    let u = (b - from + 1) as f64 / long;
                    pace[b] *= 1.0 + 0.06 * u;
                    level[b] += 5.0 * u;
                    add[b] |= if u > 0.6 { TWO | MIXTURE } else { TWO };
                }
                pace[to - 1] *= 0.88;
            }
            Kind::Depart => {
                // other ground, another colour
                (from..(from + 4).min(n)).for_each(|b| add[b] |= GALLERY);
                level[from] -= 1.0;
            }
            Kind::Reunion => {
                (from..(from + 8).min(n)).for_each(|b| level[b] += 5.0 - 0.5 * (b - from) as f64);
            }
            Kind::Union => {
                (from..to).for_each(|b| (only[b], level[b]) = (TUTTI, level[b] + 4.0));
                pace[from] *= 0.90;
            }
            Kind::Freedom => {
                for b in from..to {
                    // it hesitates, runs, and comes to rest
                    let u = (b - from) as f64 / long;
                    pace[b] *= 0.86 + 0.34 * (core::f64::consts::PI * u.powf(0.8)).sin();
                    level[b] -= 4.0;
                    only[b] |= if sacred > 0.1 { CELESTE | HUMMINGBIRD } else { EIGHT | HUMMINGBIRD };
                }
            }
            Kind::Stand => (from..to).for_each(|b| {
                level[b] += 4.0 * (b - from) as f64 / long;
                add[b] |= SIXTEEN | IMAGINED;
            }),
            Kind::Answer => (from..to).for_each(|b| add[b] |= GALLERY),
        }
        for b in from..to {
            pace[b] *= 1.0 + 0.05 * aroused;
            level[b] += 2.0 * strong;
            if bright > 0.15 {
                add[b] |= TWELFTH | TWO;
            }
        }
    }
    // the end
    if n > 4 {
        pace[n - 1] *= 0.70;
    }
    // what is taken is given back: the piece as a whole lasts as long as it is written
    if !goals.is_empty() {
        let time = pace.iter().map(|p| 1.0 / p).sum::<f64>() / n as f64;
        pace.iter_mut().for_each(|p| *p *= time);
    }
    // round off what stands alone, looking as far ahead as back
    for _ in 0..2 {
        let was = level.clone();
        for b in 0..n {
            let before = if b > 0 && !lift[b][1] { was[b - 1] } else { was[b] };
            let after = if b + 1 < n && !lift[b + 1][1] { was[b + 1] } else { was[b] };
            level[b] = 0.25 * before + 0.5 * was[b] + 0.25 * after;
        }
    }
    // a great arrival may be swept into, but not one right after another
    let mut sweep = vec![false; n];
    for g in goals.iter().filter(|g| g.weight > 0.5 && matches!(g.kind, Kind::Release | Kind::Reunion | Kind::Union)) {
        if g.at > 0 && !sweep[g.at.saturating_sub(12)..g.at].contains(&true) {
            sweep[g.at - 1] = true;
        }
    }
    let mut out = Vec::with_capacity(n);
    let (mut rung, mut since) = (1usize, 0);
    for b in 0..n {
        // loudness is a curve, stops are drawn at most once a bar
        let want = (2.0 + 0.55 * level[b]).round().clamp(0.0, 6.0) as usize;
        since += 1;
        if want != rung && since >= 4 {
            (rung, since) = (want, 0);
        }
        let stops = if only[b] != 0 { only[b] } else { LADDER[rung] | add[b] };
        let swell = 10f64.powf(bent(level[b], if level[b] > 0.0 { 4.0 } else { 7.0 }) / 20.0);
        out.push(Touch {
            pace: pace[b].clamp(0.55, 1.3) as f32,
            swell: swell as f32,
            stops,
            lift: lift[b],
            home: r.beats[b].key,
            sweep: sweep[b],
        });
    }
    out
}

/// Never more than `most` either way, and never cut off flat.
fn bent(x: f64, most: f64) -> f64 {
    most * (x / most).tanh()
}

/// The ear of who plays. It knows what was planned for the moment it hears, and asks for a
/// little more or less. The plan stays what it is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ear {
    heard: f64,
    meant: f64,
    /// How loud a plan of 0 dB has been of late.
    usual: f64,
    since: u32,
    nuance: f64,
}

impl Ear {
    /// One millisecond: the power that was heard and the loudness that was planned for it.
    /// Gives a factor on the loudness, at most `most` dB either way.
    pub fn listen(&mut self, power: f64, planned: f64, most: f64) -> f64 {
        let db = |p: f64| 10.0 * p.max(1e-12).log10();
        // both through the same quarter of a second, so that like is compared with like
        self.heard += 0.004 * (power - self.heard);
        self.meant += 0.004 * (planned * planned - self.meant);
        let gap = db(self.heard) - db(self.meant);
        // a rest is not a mistake
        if self.heard > 1e-7 && (self.since < 1000 || gap > self.usual - 15.0) {
            self.since = self.since.saturating_add(1);
            self.usual += (gap - self.usual) / f64::from(self.since.clamp(1, 8000));
            self.nuance += 0.004 * (bent(1.5 * (self.usual - gap), most.max(1e-9)) - self.nuance);
        }
        10f64.powf(self.nuance / 20.0)
    }
}

/// What is known from all concerts but number `but`, so that she has not heard the piece
/// she is asked about.
pub fn learnt(but: Option<usize>) -> Vec<Belief> {
    let pieces: Vec<_> = crate::score::CONCERTS
        .iter()
        .enumerate()
        .filter(|c| Some(c.0) != but)
        .map(|(_, c)| belief::rows(&crate::reason::think(&c.score()).beats))
        .collect();
    belief::learn(&pieces, NEXT, 3)
}

/// What [`learnt`] says for every concert left out in turn, and last for none, made by
/// `examples/belief.rs`: thinking all of them through takes too long while music plays.
static KEPT: &[u8] = include_bytes!("../scores/beliefs.bin");

/// [`learnt`] as it was kept.
pub fn known(but: Option<usize>) -> Vec<Belief> {
    let mut rest = KEPT;
    let mut nth = but.unwrap_or(crate::score::CONCERTS.len());
    while let Some((head, tail)) = rest.split_first_chunk::<2>() {
        let (these, after) = tail.split_at(usize::from(u16::from_le_bytes(*head)) * belief::BYTES);
        if nth == 0 {
            return these.as_chunks::<{ belief::BYTES }>().0.iter().map(Belief::from_bytes).collect();
        }
        (nth, rest) = (nth - 1, after);
    }
    Vec::new()
}

/// Everything there is to say about a piece, for somebody who reads along. A line each, its
/// fields parted by tabs: first how often the dominants got what they wanted, then `beat`
/// with what it is, its tension, its key, what other pieces do here and the greatest arrival
/// this beat is on the way to with the beats until then, then `moment` with its steps, its name, its reason and its state.
pub fn told(r: &Reason, beliefs: &[Belief]) -> String {
    use core::fmt::Write;
    let t = r.tally;
    let share = |n: usize| 100 * n / t.asked.max(1);
    let mut s = format!("tally\t{}\t{}\t{:.0}\n", t.asked, share(t.came), 100.0 * t.chance);
    let rows = belief::placed(&r.beats);
    let mut row = rows.iter().peekable();
    let goals = plan(r, beliefs);
    let name = |k: Kind| crate::reason::KINDS.iter().find(|x| x.1 == k).map_or("", |x| x.0);
    for (i, b) in r.beats.iter().enumerate() {
        let mut others = String::new();
        if let Some((_, x)) = row.next_if(|x| x.0 == i)
            && let Some(e) = belief::expect(beliefs, x)
        {
            // home is as bright or dark as the key
            let says = if e.says < 2 { u32::from(b.key.1) } else { e.says };
            others =
                format!("{} {}, {:.0} in 100", e.predicate(x), crate::reason::step_name(says, b.key), 100.0 * e.likely);
        }
        let way = goals.iter().filter(|g| (g.from..g.at).contains(&i)).max_by(|a, b| a.weight.total_cmp(&b.weight));
        let (goal, left) =
            way.map_or(("", 0), |g| (if g.at + 1 == r.beats.len() { "End" } else { name(g.kind) }, g.at - i));
        let key = b.key.0 + 12 * usize::from(b.key.1);
        let _ = writeln!(s, "beat\t{}\t{:.3}\t{key}\t{others}\t{goal}\t{left}", r.now(i), b.tension);
    }
    for m in &r.moments {
        let state = named(m.state).map_or("", |n| n.label);
        let _ = writeln!(s, "moment\t{}\t{}\t{}\t{}\t{state}", m.span[0], m.span[1], name(m.kind), m.why);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reason::think;
    use crate::score::{CONCERTS, Note as Written, deal};

    #[test]
    fn what_is_kept_is_what_was_learnt() {
        let (kept, now) = (known(Some(1)), learnt(Some(1)));
        assert!(!now.is_empty());
        assert_eq!(
            kept.iter().map(Belief::to_bytes).collect::<Vec<_>>(),
            now.iter().map(Belief::to_bytes).collect::<Vec<_>>()
        );
        assert!(!known(None).is_empty());
    }

    #[test]
    fn the_hand_knows_what_is_coming() {
        let r = think(&CONCERTS[1].score());
        let t = touches(&r, &known(Some(1)));
        assert_eq!(t.len(), r.beats.len());
        assert!(t.iter().all(|t| (0.55..=1.3).contains(&t.pace) && (0.4..1.6).contains(&t.swell) && t.stops != 0));
        // it gives way in the beat before a reunion, and all voices in one tone get everything
        let at = |k: Kind| r.moments.iter().find(|m| m.kind == k).unwrap().span[0] / r.split;
        assert!(t[at(Kind::Reunion) - 1].pace < 0.9);
        assert_eq!(t[at(Kind::Union)].stops, TUTTI);
        // a piece does not get longer by it than a player would make it
        let time = t.iter().map(|t| 1.0 / f64::from(t.pace)).sum::<f64>() / t.len() as f64;
        assert!((0.99..1.01).contains(&time), "{time}");
    }

    /// The same beginning twice. Only the last chord differs, and the way there with it.
    #[test]
    fn the_way_is_planned_from_the_outcome() {
        const C: &[u8] = &[48, 64, 67, 72];
        const F: &[u8] = &[53, 65, 69, 72];
        const G7: &[u8] = &[43, 65, 71, 74];
        const A: &[u8] = &[45, 64, 69, 72];
        let play = |end: &[u8]| {
            let all = [C, F, G7, C, C, F, C, C, F, F, G7, end, end, F, G7, C, C, C];
            let notes = all
                .iter()
                .enumerate()
                .flat_map(|(i, c)| c.iter().map(move |k| Written { from: 4 * i, long: 4, key: *k }));
            let r = think(&deal(notes.collect(), 4, 100.0));
            (plan(&r, &[]), touches(&r, &[]))
        };
        let ((came, slow), (not, straight)) = (play(C), play(A));
        let at = |g: &[Goal]| g.iter().find(|g| g.at == 11).copied().unwrap();
        assert_eq!((at(&came).kind, at(&not).kind), (Kind::Release, Kind::Deceive));
        assert!(at(&came).from < 9);
        // one chord before, where both have sounded the same
        assert!(slow[10].pace < 0.9 * slow[9].pace && straight[10].pace > 0.97 * straight[9].pace);
        assert!(slow[10].swell > slow[at(&came).from].swell);
    }

    /// It goes through every beat, never beyond two of them, and jumps nowhere but where it is
    /// lifted.
    #[test]
    fn the_ruler_touches_what_is_to_come() {
        let r = think(&CONCERTS[1].score());
        let t = touches(&r, &known(Some(1)));
        let (mut free, mut jumps) = (0.0f32, 0);
        for b in 0..t.len() - 1 {
            assert_eq!(along(&t, b as f64), t[b]);
            let (lo, hi) = (t[b].swell.min(t[b + 1].swell), t[b].swell.max(t[b + 1].swell));
            for i in 0..50 {
                let (x, y) = (along(&t, b as f64 + f64::from(i) / 50.0), along(&t, b as f64 + f64::from(i + 1) / 50.0));
                assert!((lo - 1e-6..=hi + 1e-6).contains(&x.swell));
                let step = (x.swell - y.swell).abs();
                if t[b + 1].lift[1] && i == 49 {
                    jumps += usize::from(step > 0.05);
                } else {
                    free = free.max(step);
                }
            }
        }
        assert!(free < 0.05 && jumps > 3, "{free} {jumps}");
        // half a beat early it already leans to the next one
        let rise = (0..t.len() - 1).find(|b| !t[b + 1].lift[1] && t[b + 1].swell > 1.05 * t[*b].swell).unwrap();
        assert!(along(&t, rise as f64 + 0.5).swell > 1.02 * t[rise].swell);
    }

    #[test]
    fn small_arrivals_lie_on_the_way_to_great_ones() {
        let r = think(&CONCERTS[0].score());
        let goals = plan(&r, &known(Some(0)));
        let home = goals.iter().find(|g| g.kind == Kind::Reunion && g.at > 300).unwrap();
        assert!(home.at - home.from > 16, "{home:?}");
        assert!(goals.iter().filter(|g| (home.from + 1..home.at).contains(&g.at)).count() > 2);
        for (i, g) in goals.iter().enumerate() {
            assert!(g.from < g.at);
            assert!(goals[..i].iter().all(|o| o.at <= g.from || o.weight < g.weight));
        }
    }

    #[test]
    fn the_ear_asks_for_what_is_missing_and_no_more() {
        // the same plan throughout; after six seconds the room swallows 6 dB
        let mut ear = Ear::default();
        let mut now = 1.0;
        for ms in 0..7_000 {
            let room = if ms < 6_000 { 1e-3 } else { 0.25e-3 };
            now = ear.listen(room * now * now, 1.0, 2.5);
            if ms == 5_999 {
                assert!((now - 1.0).abs() < 0.01, "{now}");
            }
        }
        assert!(now > 1.2 && now < 10f64.powf(2.5 / 20.0), "{now}");
        // planned quiet is heard quiet, and nothing is asked for
        let mut ear = Ear::default();
        for ms in 0..9_000 {
            let plan: f64 = if ms < 6_000 { 1.0 } else { 0.5 };
            now = ear.listen(1e-3 * plan * plan, plan, 2.5);
            assert!((now - 1.0).abs() < 0.02, "{ms} {now}");
        }
    }
}
