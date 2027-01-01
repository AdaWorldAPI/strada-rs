//! What the page plays, as a file: `page piece seconds out.f32 [seed [from]]`, 48 kHz stereo.
//! Pieces are numbered as in `Piece::at`.
use strada::director::{Director, Piece};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let piece = Piece::at(a[0].parse().unwrap()).expect("no such piece");
    let seed = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(7);
    let mut d = Director::new(piece, seed);
    if let Some(from) = a.get(4).and_then(|s| s.parse::<u64>().ok()) {
        d.jump(1000 * from);
    }
    let mut out = [[0.0f32; 2]; 48];
    let pcm: Vec<u8> = (0..a[1].parse::<usize>().unwrap() * 1000)
        .flat_map(|_| {
            d.render(&mut out);
            out.as_flattened().to_vec()
        })
        .flat_map(f32::to_le_bytes)
        .collect();
    println!("{} samples clipped", d.stage.clipped());
    std::fs::write(&a[2], pcm).unwrap();
}
