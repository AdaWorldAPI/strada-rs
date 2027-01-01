//! Every state's piece, chip and bows, read by an ear that knows neither key nor piece.
//! `read seed`, or `read seed file.f32` for 48 kHz interleaved stereo.
use lance_graph_contract::qualia_profile::{index_of, named};
use strada::compose::compose;
use strada::harmony::{Harmony, Listener};
use strada::qualia::{STATES, State};
use strada::reader::{HOP, MODES, Reader};
use strada::stage::{Mix, Stage};

const KEYS: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

fn say(r: &Reader) -> String {
    r.now().map_or("nothing".into(), |r| {
        let near = r.near.map(|n| named(n.0).map_or("", |n| n.id));
        format!("{:2} {:10} {:.2}  {}", KEYS[r.home], MODES[r.mode].0, r.sure, near.join(", "))
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed = args.first().and_then(|a| a.parse().ok()).unwrap_or(7);
    if let Some(file) = args.get(1) {
        let x: Vec<f32> = std::fs::read(file).unwrap().as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        let (mut r, mut all) = (Reader::default(), Listener::default());
        for (n, hop) in x.as_chunks::<{ 2 * HOP }>().0.iter().enumerate() {
            let x = core::array::from_fn(|i| 0.5 * (hop[2 * i] + hop[2 * i + 1]));
            r.hear(&x);
            all.hear(&x);
            if n % 500 == 499 {
                println!("{:4} s  {}", (n + 1) / 100, say(&r));
            }
        }
        let h = all.finish();
        for s in &h.sections {
            println!(
                "{:4}..{:4} s  {:2} {:10} {:.2}",
                s.span[0] / 100,
                s.span[1] / 100,
                KEYS[s.home],
                MODES[s.mode].0,
                s.sure
            );
        }
        return;
    }
    let (mut home, mut mode, mut near, mut n) = (0, 0, 0, 0);
    let mut late = [0; 5];
    let read = |s: &State| {
        [false, true].map(|bow| {
            let tune = compose(s, seed);
            let mut stage = Stage::with_tune(&tune, seed);
            let on = [1.0, 0.75, 0.8];
            let (chip, bow_) = if bow { ([0.0; 3], on) } else { (on, [0.0; 3]) };
            stage.target = Mix { chip, bow: bow_, room: 0.0, ..Mix::CHIP };
            let (mut r, mut out) = (Reader::default(), [[0.0; 2]; 48]);
            let mut all = Listener::default();
            for _ in 0..(tune.seconds() * 100.0) as usize {
                let mut hop = [0.0; HOP];
                for part in hop.as_chunks_mut::<48>().0 {
                    stage.render(&mut out);
                    part.iter_mut().zip(&out).for_each(|(p, o)| *p = 0.5 * (o[0] + o[1]));
                }
                r.hear(&hop);
                all.hear(&hop);
            }
            (r, all.finish())
        })
    };
    let all: Vec<[(Reader, Harmony); 2]> = std::thread::scope(|scope| {
        let jobs: Vec<_> = STATES.iter().map(|s| scope.spawn(move || read(s))).collect();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    for (s, both) in STATES.iter().zip(&all) {
        for ((r, h), bow) in both.iter().zip([false, true]) {
            println!("{:28} {}  {}", s.id, if bow { "bow " } else { "chip" }, say(r));
            // all of it heard: does the longest section have the right key?
            if let Some(x) = h.sections.iter().max_by_key(|x| x.span[1] - x.span[0]) {
                let m = s.mode.iter().map(|t| *t as usize).eq(MODES[x.mode].1);
                late[0] += usize::from(x.home == 2);
                late[1] += usize::from(x.home == 2 && m);
                late[2] += h.sections.len();
                let time = |ok: &dyn Fn(usize, usize) -> bool| {
                    h.sections.iter().filter(|x| ok(x.home, x.mode)).map(|x| x.span[1] - x.span[0]).sum::<usize>()
                };
                late[3] += time(&|_, _| true);
                late[4] += time(&|home, mode| home == 2 && s.mode.iter().map(|t| *t as usize).eq(MODES[mode].1));
            }
            if let Some(x) = r.now() {
                n += 1;
                let m = s.mode.iter().map(|t| *t as usize).eq(MODES[x.mode].1);
                home += usize::from(x.home == 2);
                mode += usize::from(x.home == 2 && m);
                near += usize::from(x.near.iter().any(|k| Some(k.0) == index_of(s.id)));
            }
        }
    }
    println!(
        "of {n}: home {home} (by chance {:.0}), home and mode {mode}, the state among three {near} (by chance {:.1})",
        n as f64 / 12.0,
        3.0 * n as f64 / strada::reader::KNOWN as f64
    );
    println!(
        "all heard: home {}, home and mode {}, sections {}, {} % of the time in the right key",
        late[0],
        late[1],
        late[2],
        100 * late[4] / late[3].max(1)
    );
}
