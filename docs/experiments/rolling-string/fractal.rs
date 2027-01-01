use ndarray::hpc::audio::bowed::{BowFrame, FRAME, Violin, ViolinPreset};
use strada::{
    bow::{Size, flowing_force},
    stage::rooted,
};
const N: usize = 90;
const EPS: [f64; 4] = [0.1, 0.01, 0.001, 0.0001];
/// (clean at the end, ms until it slips once a period for good or 700)
fn play(p: &ViolinPreset, hz: f64, pull: f64, speed: f64, beta: f64) -> (bool, f64) {
    let z = Size::Violin.string(hz);
    let mut v = Violin::new(p, 5);
    let mut out = [[0.0; 2]; FRAME];
    let (mut last, mut bad) = (0, 0.0);
    let w = (4000.0 / hz).round().max(8.0) as u32;
    for ms in 0..700u32 {
        let e = (f64::from(ms) / 25.0).min(1.0);
        v.render(
            BowFrame {
                pitch_hz: hz as f32,
                speed: (speed * e) as f32,
                force: (pull * flowing_force(hz, z, speed, beta) * e.max(0.4)) as f32,
                contact: beta as f32,
                string: z as f32,
            },
            &mut out,
        );
        if ms % w == w - 1 {
            let n = (v.slips() - last) as f64;
            last = v.slips();
            if (n - f64::from(w) * 1e-3 * hz).abs() > 1.01 {
                bad = f64::from(ms);
            }
        }
    }
    (bad < 450.0, bad)
}
fn main() {
    let base = ViolinPreset { room: 0.0, f_holes: 0.0, open_strings: 0.0, ..rooted(ViolinPreset::golden_earth()) };
    let kinds = [
        ("does not roll", [0.0, 1.0]),
        ("gives way only", [5.2, 0.2]),
        ("rolls, Q 17", [5.2, 17.0]),
        ("rolls, Q 100", [5.2, 100.0]),
    ];
    let tones = [196.0, 293.7, 440.0, 659.3];
    let mut dice = 7u64;
    let mut r = move || {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        (dice >> 11) as f64 / (1u64 << 53) as f64
    };
    let pts: Vec<[f64; 3]> = (0..N).map(|_| [0.5 * 6f64.powf(r()), 0.2 + 0.4 * r(), 0.08 + 0.12 * r()]).collect();
    for (name, roll) in kinds {
        let p = ViolinPreset { roll, ..base.clone() };
        let (p, pts) = (&p, &pts);
        let res: Vec<Vec<(bool, f64, [bool; 4])>> = std::thread::scope(|s| {
            let js: Vec<_> = tones
                .map(|hz| {
                    s.spawn(move || {
                        pts.iter()
                            .map(|q| {
                                let a = play(p, hz, q[0], q[1], q[2]);
                                (a.0, a.1, EPS.map(|e| play(p, hz, q[0] * (1.0 + e), q[1], q[2]).0 != a.0))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .into_iter()
                .collect();
            js.into_iter().map(|j| j.join().unwrap()).collect()
        });
        let all: Vec<_> = res.iter().flatten().collect();
        let n = all.len() as f64;
        let clean = all.iter().filter(|a| a.0).count() as f64 / n;
        let mut t: Vec<f64> = all.iter().filter(|a| a.0).map(|a| a.1).collect();
        t.sort_by(f64::total_cmp);
        let flips: Vec<String> =
            (0..4).map(|k| format!("{:4.1}", 100.0 * all.iter().filter(|a| a.2[k]).count() as f64 / n)).collect();
        let per: Vec<String> =
            res.iter().map(|r| format!("{:.0}", 100.0 * r.iter().filter(|a| a.0).count() as f64 / N as f64)).collect();
        println!(
            "{name:16} clean {:4.1} % ({})  settles in {:3.0} ms (median)  other outcome when the force differs by 10, 1, .1, .01 %: {}",
            100.0 * clean,
            per.join(" "),
            t[t.len() / 2],
            flips.join(" ")
        );
    }
}
