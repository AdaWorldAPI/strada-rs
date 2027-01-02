//! Sing what was said: `voice in.i16 rate out.i16 [seed [glad [awake [own [ear [hum]]]]]]`, one channel each, out at 24 kHz.
//! With `same` in place of a seed it is only taken apart and put together.
use strada::impromptu::Mood;
use strada::voice::{RATE, Speech, at_rate};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [from, rate, to, rest @ ..] = &args[..] else {
        panic!("voice in.i16 rate out.i16 [seed [glad [awake [own [ear [hum]]]]]]")
    };
    let bytes = std::fs::read(from).expect("the voice");
    let pcm: Vec<i16> = bytes.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    let begun = std::time::Instant::now();
    let speech = Speech::of(&at_rate(&pcm, rate.parse().expect("samples a second")));
    let number = |i: usize, d: f64| rest.get(i).map_or(d, |s| s.parse().expect("a number"));
    let sound = if rest.first().is_some_and(|s| s == "same") {
        let way: Vec<(f64, f64)> = speech.pitch.iter().enumerate().map(|(i, p)| (i as f64, *p)).collect();
        std::fs::write(format!("{to}.pitch"), speech.pitch.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>())
            .unwrap();
        speech.say(&way, 1).iter().map(|v| (v * 32_767.0) as i16).collect()
    } else {
        let key = speech.key().unwrap_or(57.0);
        let mut curve = speech.curve(number(0, 1.0) as u64, Mood { glad: number(1, 0.3), awake: number(2, 0.4) });
        curve.own = number(3, curve.own);
        (curve.ear, curve.hum) = (number(4, curve.ear), number(5, curve.hum));
        println!("speaks around key {key:.1}, led over {:.2?}, below {:.0?}", curve.lands, curve.parts);
        speech.sing(&curve).sound
    };
    let long = sound.len() as f64 / f64::from(RATE);
    println!("{long:.1} s in {:.2} s", begun.elapsed().as_secs_f64());
    std::fs::write(to, sound.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
}
