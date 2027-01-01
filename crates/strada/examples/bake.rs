//! Puts a MIDI file on the band's page: `bake in.mid out.page split from-beat to-beat [track ...]`.
//! With tracks named, each has a line of its own, the last one the bass; otherwise the
//! tones are dealt out.
use strada::band::{HOLD, LINES, STEPS, empty};
use strada::score::{Note, deal, tracks};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n = |i: usize| a[i].parse::<usize>().unwrap();
    let (split, from, to) = (n(2), n(3), n(4));
    let all = tracks(&std::fs::read(&a[0]).unwrap(), split).expect("no MIDI file");
    let cut = |v: &[Note]| -> Vec<Note> {
        v.iter()
            .filter(|n| (from * split..to * split).contains(&n.from))
            .map(|n| Note { from: n.from - from * split, long: n.long.min(to * split - n.from), key: n.key })
            .collect()
    };
    let steps = (to - from) * split;
    assert!(steps <= STEPS);
    let named: Vec<usize> = a[5..].iter().map(|t| t.parse().unwrap()).collect();
    let page = if named.is_empty() {
        deal(cut(&all.concat()), split, 100.0).page
    } else {
        let mut page = empty();
        for (i, t) in named.iter().enumerate() {
            let line = if i + 1 == named.len() { LINES - 1 } else { i };
            for x in cut(&all[*t]) {
                page[line][x.from] = x.key;
                page[line][x.from + 1..x.from + x.long].fill(HOLD);
            }
        }
        page
    };
    // runs of a key, or of silence, and how long they last
    let mut out = vec![split as u8];
    out.extend((steps as u16).to_le_bytes());
    for l in page.iter() {
        for run in l[..steps].chunk_by(|a, b| *b == (*a).min(HOLD)) {
            out.push(run[0]);
            out.extend((run.len() as u16).to_le_bytes());
        }
    }
    std::fs::write(&a[1], out).unwrap();
}
