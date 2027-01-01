//! Practise passages of a recording. Learns on some seeds, is judged on others.
//! `passes in.wav second length passes`
use strada::{lift::Track, passage::Passage};
fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let raw = std::fs::read(&a[0])?;
    let data = raw.windows(4).position(|w| w == b"data").map_or(44, |p| p + 8);
    let mono: Vec<f32> = raw[data..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| [0, 2].map(|i| f32::from(i16::from_le_bytes([b[i], b[i + 1]])) / 65536.0).iter().sum())
        .collect();
    let track = Track::of(&mono);
    let whole = Passage::new(track.clone());
    println!(
        "{} notes, {} of them in a figure that was there before",
        whole.knots.len(),
        whole.knots.iter().filter(|k| k.same.is_some()).count()
    );
    let n = |i: usize| a[i].parse::<usize>().unwrap();
    let judge = |p: &Passage| {
        std::thread::scope(|s| {
            let h: Vec<_> = (900..904).map(|x| s.spawn(move || p.distance(x))).collect();
            h.into_iter().map(|j| j.join().unwrap()).sum::<f32>() / 4.0
        })
    };
    for hand_on in [false, true] {
        let mut p = Passage::cut(&track, n(1) * 100, (n(1) + n(2)) * 100);
        print!(
            "{} notes, {} returning, figures {}: fresh takes {:.3}",
            p.knots.len(),
            p.knots.iter().filter(|k| k.same.is_some()).count(),
            if hand_on { "shared" } else { "alone" },
            judge(&p)
        );
        for pass in 0..n(3) {
            p.practise(pass as u64, hand_on);
            print!(" {:.3}", judge(&p));
        }
        println!();
    }
    Ok(())
}
