//! What she learnt from seven concerts, tried on the eighth: does it come true, and does it
//! come true as often as she says? `belief [out]` keeps what was learnt, for `insight::known`.
use strada::belief::{HERE, NEXT, expect, learn, rows};
use strada::reason::think;
use strada::score::CONCERTS;

fn main() {
    let all: Vec<Vec<[u32; 5]>> = CONCERTS.iter().map(|c| rows(&think(&c.score()).beats)).collect();
    for (gap, name) in [(NEXT, "what comes next"), (HERE, "what lies between two")] {
        let (mut n, mut hit, mut usual) = (0usize, 0usize, 0usize);
        let mut bins = [[0.0f64; 3]; 10];
        for (i, piece) in all.iter().enumerate() {
            let others: Vec<Vec<[u32; 5]>> = all.iter().enumerate().filter(|o| o.0 != i).map(|o| o.1.clone()).collect();
            let beliefs = learn(&others, gap, 3);
            let count = |v: u32| others.iter().flatten().filter(|r| r[gap] == v).count();
            let most = (0..24).max_by_key(|v| count(*v)).unwrap_or(0);
            for row in piece {
                n += 1;
                usual += usize::from(row[gap] == most);
                let Some(b) = expect(&beliefs, row) else { continue };
                let came = b.says == row[gap];
                hit += usize::from(came);
                let bin = &mut bins[((b.likely * 20.0) as usize).min(9)];
                *bin = [bin[0] + 1.0, bin[1] + b.likely, bin[2] + f64::from(u8::from(came))];
            }
        }
        println!(
            "{name}: right {:.1} % of {n}, always the same answer {:.1} %",
            100.0 * hit as f64 / n as f64,
            100.0 * usual as f64 / n as f64
        );
        for b in bins.iter().filter(|b| b[0] >= 20.0) {
            println!("   said {:3.0} %, came {:3.0} % of {}", 100.0 * b[1] / b[0], 100.0 * b[2] / b[0], b[0]);
        }
    }
    if let Some(out) = std::env::args().nth(1) {
        let mut bytes = Vec::new();
        for but in (0..all.len()).map(Some).chain([None]) {
            let b = strada::insight::learnt(but);
            bytes.extend((b.len() as u16).to_le_bytes());
            b.iter().for_each(|b| bytes.extend(b.to_bytes()));
        }
        println!("{} bytes", bytes.len());
        std::fs::write(out, bytes).unwrap();
    }
}
