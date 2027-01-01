//! Think the concerts through: `reason [number]`, or all of them in a line each.
use lance_graph_contract::qualia_profile::named;
use strada::reason::{KINDS, think};
use strada::score::CONCERTS;

fn main() {
    let only = std::env::args().nth(1).and_then(|n| n.parse::<usize>().ok());
    for (i, c) in CONCERTS.iter().enumerate().filter(|c| only.is_none_or(|o| o == c.0)) {
        let r = think(&c.score());
        let t = r.tally;
        let found = r.beats.iter().filter(|b| b.chord.is_some()).count();
        println!(
            "{i} {}: chords in {found} of {} beats; {} tritones, {:.0} % got what they wanted, by chance {:.0} %",
            c.name,
            r.beats.len(),
            t.asked,
            100.0 * t.came as f64 / t.asked.max(1) as f64,
            100.0 * t.chance
        );
        let counts: Vec<String> =
            KINDS.iter().map(|k| format!("{} {}", k.0, r.moments.iter().filter(|m| m.kind == k.1).count())).collect();
        println!("   {}", counts.join(", "));
        if only.is_some() {
            for m in &r.moments {
                let b = m.span[0] / r.split;
                let name = KINDS.iter().find(|k| k.1 == m.kind).map_or("", |k| k.0);
                println!(
                    "{:>4}.{} {name:15} {} [{}]",
                    b / 4 + 1,
                    b % 4 + 1,
                    m.why,
                    named(m.state).map_or("", |n| n.label)
                );
            }
        }
    }
}
