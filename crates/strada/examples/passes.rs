//! Practise a passage of a recording. Learns on some seeds, is judged on others. `passes in.wav second length passes`
use strada::lift::Track;
use strada::passage::{Coach, Passage};

fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let raw = std::fs::read(&a[0])?;
    let data = raw.windows(4).position(|w| w == b"data").map_or(44, |p| p + 8);
    let side = |b: &[u8; 4], i: usize| f32::from(i16::from_le_bytes([b[i], b[i + 1]])) / 65536.0;
    let n = |i: usize| a[i].parse::<usize>().unwrap();
    let pcm: Vec<f32> = raw[data..].as_chunks::<4>().0.iter().map(|b| side(b, 0) + side(b, 2)).collect();
    let track = Track::of(&pcm);
    let passage = Passage::cut(&track, n(1) * 100, (n(1) + n(2)) * 100);
    println!("{} notes, {} returning", passage.knots.len(), passage.knots.iter().filter(|k| k.same.is_some()).count());
    let judge = |p: &Passage| -> f32 {
        let takes: Vec<f32> = std::thread::scope(|s| {
            let jobs: Vec<_> = (900..908).map(|x| s.spawn(move || p.distance(x))).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        takes.iter().sum::<f32>() / takes.len() as f32
    };
    let plain = judge(&passage);
    let mut coach = Coach::new(passage.clone());
    let passes: Vec<String> = (0..n(3)).map(|_| format!("{:.3}", coach.pass())).collect();
    println!("{plain:.3} -> {:.3} ({})", judge(coach.best()), passes.join(" "));
    Ok(())
}
