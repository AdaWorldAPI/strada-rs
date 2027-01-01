//! The game's own writes, as written and improvised upon. `game writes.f64 out-prefix`
use strada::observe::{db, rms};
use strada::qualia::STATES;
use strada::sid::{Clock, Write};
use strada::stage::{Mix, Stage};

fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let raw = std::fs::read(&a[0])?;
    let n: Vec<f64> = raw.as_chunks::<8>().0.iter().map(|b| f64::from_le_bytes(*b)).collect();
    // as written, freely, and in a state if its number is given
    let state = a.get(2).and_then(|k| STATES.get(k.parse::<usize>().ok()?));
    for (on, state) in [(false, None), (true, state)] {
        let mut s = Stage::new(Clock::Pal, 7);
        s.target = Mix { chip: [0.0; 3], bow: [1.0, 0.8, 0.7], room: 0.8, ..Mix::CHIP };
        s.hand_over(2, strada::bow::Size::Cello);
        s.hand(2).bear = std::env::var("BIRD").is_err();
        s.improvise(on, state);
        for &[cycle, reg, value] in n.as_chunks::<3>().0 {
            s.write(Write { cycle: cycle as u64, reg: reg as u8, value: value as u8 });
        }
        let mut out = [[0.0; 2]; 48];
        let x: Vec<[f32; 2]> = (0..38_000)
            .flat_map(|_| {
                s.render(&mut out);
                out
            })
            .collect();
        let m: Vec<f64> = x[48_000..].iter().map(|s| f64::from(s[0])).collect();
        let level: Vec<f64> = m.as_chunks::<12_000>().0.iter().map(|w| db(rms(w))).collect();
        let mean = level.iter().sum::<f64>() / level.len() as f64;
        let spread = rms(&level.iter().map(|l| l - mean).collect::<Vec<_>>());
        // slope of the wave against its size: where the middle of the sound lies
        let steps: Vec<f64> = m.windows(2).map(|w| w[1] - w[0]).collect();
        let bright = rms(&steps) / rms(&m) * 48_000.0 / core::f64::consts::TAU;
        let name = state.map_or(if on { "free" } else { "written" }, |s| s.id);
        println!("{name}: level {mean:.1} dB, moves {spread:.1} dB, bright {bright:.0} Hz, clipped {}", s.clipped());
        let pcm: Vec<u8> = x.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(format!("{}-{name}.f32", a[1]), pcm)?;
    }
    Ok(())
}
