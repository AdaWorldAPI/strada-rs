//! What follows what, learnt from pieces: subject, predicate, object, and how true it is.
//!
//! Every change of chord is a row: step of the chord in its key, its sort, the mode, the step
//! before it, and where it goes. lance-graph's `arm-discovery` finds the rules in such rows
//! by counting, in whole numbers. A rule becomes a belief: the subject is the chord's
//! function, the object the next one, and the predicate says what that step *is* to a
//! musician, for instance that a dominant resolves or deceives. Its frequency is how often
//! it came true, its confidence how much was seen.

use crate::reason::{Beat, Chord, Key, asked};
use lance_graph_arm_discovery::{
    CandidateRule, Dataset, ExtractParams, FeatureSpec, Item, MatrixDistance, NARS_PERSONALITY_K, arm_to_truth_u8,
    extract_rules,
};

/// Evidence that what is known in general counts for, against what was seen in a place.
const DOUBT: f64 = 20.0;

/// As much as one piece can say about one question.
const ONE_PIECE: f64 = 6.0;

/// Columns of a row: step, sort, mode, step before (12 is none), next.
const COLUMNS: [u32; 5] = [12, 3, 2, 13, 24];
/// The column that says where it goes.
pub const NEXT: usize = 4;
/// The column of the chord itself.
pub const HERE: usize = 0;

/// What a step from one chord to another is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Predicate {
    /// A dominant reaches its tonic.
    Resolves,
    /// A dominant goes elsewhere.
    Deceives,
    /// Something goes to the dominant.
    Prepares,
    /// The subdominant goes home by itself.
    Returns,
    /// The tonic sets out.
    Departs,
    /// Anything else.
    Moves,
}

/// All of them, as they are written in an edge, and as they are said.
pub const PREDICATES: [(&str, Predicate); 6] = [
    ("resolves to", Predicate::Resolves),
    ("deceives with", Predicate::Deceives),
    ("prepares", Predicate::Prepares),
    ("returns to", Predicate::Returns),
    ("departs for", Predicate::Departs),
    ("moves to", Predicate::Moves),
];

/// Sort of a chord: major, minor, or with a tritone.
fn sort(c: Chord) -> u32 {
    if c.tritone() { 2 } else { u32::from(c.dark()) }
}

fn step(root: usize, key: Key) -> u32 {
    ((root + 12 - key.0) % 12) as u32
}

/// Rows of a piece.
pub fn rows(beats: &[Beat]) -> Vec<[u32; 5]> {
    placed(beats).into_iter().map(|r| r.1).collect()
}

/// The same with the beat in which each chord begins.
pub fn placed(beats: &[Beat]) -> Vec<(usize, [u32; 5])> {
    let mut before = 12;
    asked(beats)
        .into_iter()
        .map(|(at, a, b, key)| {
            let next = 2 * step(b.root, key) + u32::from(b.dark());
            let row = [step(a.root, key), sort(a), u32::from(key.1), before, next];
            before = row[0];
            (at, row)
        })
        .collect()
}

/// A belief: for which rows it holds, and what it says.
#[derive(Clone, Debug)]
pub struct Belief {
    /// Column and value that have to be there.
    pub given: Vec<(usize, u32)>,
    /// What the missing column holds. For [`NEXT`] twice the step above the tonic, and one
    /// more if the chord is minor; for [`HERE`] the step.
    pub says: u32,
    /// How often it came true, and how much was seen, each of 255.
    pub truth: [u8; 2],
    /// How likely it is to come true next time, 0..1. Not the frequency: three times out of
    /// three is no certainty. What a special belief saw is revised with the more general one
    /// it belongs to, and that with how common the answer is anyway.
    pub likely: f64,
}

impl Belief {
    fn holds(&self, row: &[u32; 5]) -> bool {
        self.given.iter().all(|(k, v)| row[*k] == *v)
    }
}

/// Find the rules in these rows that fill in column `gap`, with `deep` conditions at most:
/// [`NEXT`] from what came before, [`HERE`] from both sides.
pub fn learn(pieces: &[Vec<[u32; 5]>], gap: usize, deep: usize) -> Vec<Belief> {
    let rows: Vec<[u32; 5]> = pieces.concat();
    if rows.is_empty() {
        return Vec::new();
    }
    let spec = FeatureSpec::new(COLUMNS.to_vec());
    let n = spec.dim();
    // near to something is what is there when it is: the distance is the share of times it is not
    let (mut both, mut one) = (vec![0u64; n * n], vec![0u64; n]);
    for r in &rows {
        let at: Vec<usize> = r.iter().enumerate().map(|(f, c)| spec.slot(Item::new(f as u32, *c))).collect();
        for a in &at {
            one[*a] += 1;
            at.iter().for_each(|b| both[a * n + b] += 1);
        }
    }
    let far = |a: usize, b: usize| 1_000_000 - (1_000_000 * both[a * n + b] / one[a].max(1)) as u32;
    let table = (0..n * n).map(|i| if i / n == i % n { 0 } else { far(i / n, i % n) }).collect();
    let oracle = MatrixDistance::new(&spec, table);
    let data = Dataset::new(spec, rows.iter().map(|r| r.to_vec()).collect());
    let params =
        ExtractParams { theta: u32::MAX, max_antecedent: deep, min_support_ppm: 2_000, min_confidence_ppm: 200_000 };
    let rules: Vec<CandidateRule> = extract_rules(&oracle, &data, &params)
        .into_iter()
        .filter(|r| {
            let needs = if gap == NEXT { HERE } else { NEXT };
            // the sort of a chord gives the chord itself away
            r.consequent[0].feature as usize == gap
                && r.antecedent.iter().any(|i| i.feature as usize == needs)
                && (gap == NEXT || r.antecedent.iter().all(|i| i.feature != 1))
        })
        .collect();
    // thirty times the same turn in one piece are not thirty witnesses
    let witness = |given: &dyn Fn(&[u32; 5]) -> bool, says: &dyn Fn(&[u32; 5]) -> bool| {
        pieces.iter().fold((0.0, 0.0), |(seen, came), p| {
            let n = p.iter().filter(|r| given(r)).count() as f64;
            let m = p.iter().filter(|r| given(r) && says(r)).count() as f64;
            let w = n.min(ONE_PIECE) / n.max(1.0);
            (seen + w * n, came + w * m)
        })
    };
    let mut out: Vec<Belief> = rules
        .iter()
        .map(|r| {
            let says = r.consequent[0].category;
            let given: Vec<(usize, u32)> = r.antecedent.iter().map(|i| (i.feature as usize, i.category)).collect();
            let needs = if gap == NEXT { HERE } else { NEXT };
            let main = given.iter().find(|g| g.0 == needs).map_or(0, |g| g.1);
            // as much as anybody would say, then this chord, then this chord in this place
            let usual = rows.iter().filter(|x| x[gap] == says).count() as f64 / rows.len() as f64;
            let (seen, came) = witness(&|x| x[needs] == main, &|x| x[gap] == says);
            let general = (came + DOUBT * usual) / (seen + DOUBT);
            let likely = if given.len() == 1 {
                general
            } else {
                let (seen, came) = witness(&|x| given.iter().all(|(k, v)| x[*k] == *v), &|x| x[gap] == says);
                (came + DOUBT * general) / (seen + DOUBT)
            };
            let t = arm_to_truth_u8(r, NARS_PERSONALITY_K);
            Belief { given, says, truth: [t.frequency, t.confidence], likely }
        })
        .collect();
    out.sort_by(|a, b| b.likely.total_cmp(&a.likely));
    out
}

/// The strongest belief about the missing column of this row, which is not looked at.
pub fn expect<'a>(beliefs: &'a [Belief], row: &[u32; 5]) -> Option<&'a Belief> {
    beliefs.iter().find(|b| b.holds(row))
}

/// Bytes of a belief, as it is kept: step, sort, mode and step before of the chord, each 255
/// where it does not matter, what it says, how likely in 255ths, frequency, confidence.
pub const BYTES: usize = 8;

impl Belief {
    /// As it is kept.
    pub fn to_bytes(&self) -> [u8; BYTES] {
        let mut out = [255; BYTES];
        self.given.iter().filter(|g| g.0 < 4).for_each(|(k, v)| out[*k] = *v as u8);
        out[4..].copy_from_slice(&[self.says as u8, (255.0 * self.likely).round() as u8, self.truth[0], self.truth[1]]);
        out
    }

    /// From what was kept, for the question [`NEXT`].
    pub fn from_bytes(b: &[u8; BYTES]) -> Belief {
        let given = (0..4).filter(|k| b[*k] != 255).map(|k| (k, u32::from(b[k]))).collect();
        Belief { given, says: u32::from(b[4]), truth: [b[6], b[7]], likely: f64::from(b[5]) / 255.0 }
    }

    /// What the step from this row's chord to the one it says is to a musician.
    pub fn predicate(&self, row: &[u32; 5]) -> &'static str {
        let (here, sort, next) = (row[0], row[1], self.says / 2);
        let dominant = here == 7 && sort != 1 || here == 11 && sort == 2;
        let kind = match (here, next) {
            (_, 0) if dominant => Predicate::Resolves,
            _ if dominant => Predicate::Deceives,
            (5, 0) => Predicate::Returns,
            (_, 7 | 11) => Predicate::Prepares,
            (0, _) => Predicate::Departs,
            _ => Predicate::Moves,
        };
        PREDICATES.iter().find(|p| p.1 == kind).map_or("moves to", |p| p.0)
    }
}
