//! `strada [folder]` renders every listening example into `folder` (default `out`)
//! and prints what was measured on them.
//!
//! `strada [folder] circle` renders STRADA I only.

use ndarray::hpc::audio::bowed::{Articulation::*, Dynamic, Pattern, Phrase, Player, ViolinPreset};
use std::fmt::Write as _;
use std::fs;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use strada::aperture::Scene;
use strada::circle::{COMMA, Fifths};
use strada::manner::Manner;
use strada::observe::{beating, cents, db, partial, pitch, rms};
use strada::sid::Clock;
use strada::stage::{Mix, Stage, perform_circle};
use strada::tune::{ACT_NAMES, ACTS, Instrument, Line, PULSE, SAW, TRIANGLE, Tune, unclosed_circle};
use strada::wood::{Wood, helmholtz_force};
use strada::{FRAME, RATE};

/// Write a line into the report. Writing into a `String` cannot fail.
macro_rules! say {
    ($log:expr $(, $($x:tt)*)?) => {
        let _ = writeln!($log $(, $($x)*)?);
    };
}

type Stereo = Vec<[f32; 2]>;

/// FNV-1a over the samples: the same number means the same sound, bit by bit.
fn print(x: &[[f32; 2]]) -> u64 {
    x.iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn ear(x: &[[f32; 2]], e: usize) -> Vec<f64> {
    x.iter().map(|s| f64::from(s[e])).collect()
}

fn level(x: &[[f32; 2]]) -> f64 {
    rms(&x.iter().flatten().map(|&v| f64::from(v)).collect::<Vec<_>>())
}

struct Folder(PathBuf);

impl Folder {
    /// 16-bit stereo WAV at the level it was played, turned down only if it would clip.
    fn save(&self, log: &mut String, name: &str, x: &[[f32; 2]]) -> Result<()> {
        let peak = x.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()));
        if !x.iter().flatten().all(|v| v.is_finite()) {
            return Err(Error::other(format!("{name}: not a sound")));
        }
        let g = 32767.0 * (0.98 / peak.max(1e-9)).min(1.0);
        let size = (x.len() * 4) as u32;
        let mut w = Vec::with_capacity(44 + x.len() * 4);
        w.extend(b"RIFF");
        w.extend((36 + size).to_le_bytes());
        w.extend(b"WAVEfmt ");
        w.extend(16u32.to_le_bytes());
        w.extend(1u16.to_le_bytes());
        w.extend(2u16.to_le_bytes());
        w.extend((RATE as u32).to_le_bytes());
        w.extend((RATE as u32 * 4).to_le_bytes());
        w.extend(4u16.to_le_bytes());
        w.extend(16u16.to_le_bytes());
        w.extend(b"data");
        w.extend(size.to_le_bytes());
        for v in x.iter().flatten() {
            w.extend(((v * g) as i16).to_le_bytes());
        }
        fs::write(self.0.join(format!("{name}.wav")), w)?;
        say!(
            log,
            "{name:<30} {:6.1} s  rms {:6.1} dB  peak {:5.2}  {:016x}",
            x.len() as f64 / RATE,
            db(level(x)),
            peak,
            print(x)
        );
        Ok(())
    }
}

/// Bring every take to the same RMS, so that loudness does not decide a comparison.
fn matched(takes: &mut [Stereo], to: f64) {
    let worst = takes
        .iter()
        .map(|t| t.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs())) as f64 / level(t))
        .fold(0.0, f64::max);
    let to = to.min(0.95 / worst);
    for t in takes {
        let g = (to / level(t)) as f32;
        t.iter_mut().flatten().for_each(|v| *v *= g);
    }
}

fn play(tune: &Tune, seed: u64, ms: u64, mut mix: impl FnMut(&mut Stage, u64)) -> Stereo {
    let mut s = Stage::with_tune(tune, seed);
    let mut out = [[0.0; 2]; FRAME];
    let mut all = Vec::with_capacity(ms as usize * FRAME);
    for t in 0..ms {
        mix(&mut s, t);
        s.render(&mut out);
        all.extend(out);
    }
    all
}

/// The study of ndarray's `examples/bowed_violin.rs`, note for note and with the
/// same player. It is the approved sound everything else is held against.
fn reference(f: &Folder, log: &mut String) -> Result<()> {
    let trill = Trill { semitones: 1.0, rate: 7.5 };
    let phrase = Phrase::new(84.0)
        .dynamic(0.45)
        .arpeggio(&[57.0, 62.0, 65.0, 69.0], Pattern::Golden, 8, 0.25, Spiccato)
        .arpeggio(&[58.0, 62.0, 65.0, 70.0], Pattern::UpDown, 8, 0.25, Spiccato)
        .dynamic(0.55)
        .notes(&[(69.0, 1.5), (70.0, 0.5), (69.0, 0.5), (67.0, 0.5), (65.0, 1.0)], Legato)
        .notes(&[(64.0, 0.5), (65.0, 0.5), (67.0, 0.5), (64.0, 0.5)], Detache)
        .dynamic(0.6)
        .notes(&[(62.0, 0.5), (62.0, 0.25), (63.0, 0.25), (65.0, 0.5), (63.0, 0.5)], Staccato)
        .dynamic(0.75)
        .notes(&[(74.0, 1.0), (72.0, 1.0), (70.0, 1.0), (69.0, 1.0)], Martele)
        .dynamic(0.5)
        .note(63.0, 2.0, Tremolo(8.0))
        .note(64.0, 1.0, trill)
        .rest(0.25)
        .dynamic(0.5)
        .vibrato(17.0)
        .note(62.0, 4.0, Detache)
        .shaped(Dynamic::PP, Dynamic::FF, 0.9);
    let mut player = Player::confident(ViolinPreset::golden().with_rosin(0.82), 107);
    player.rehearse(&phrase, 3);
    let take = player.play(&phrase);
    // written by ndarray itself, so that the file can be compared byte by byte
    fs::write(f.0.join("reference-ndarray-study.wav"), take.to_wav())?;
    say!(
        log,
        "{:<30} {:6.1} s  {:016x}",
        "reference-ndarray-study",
        take.audio.len() as f64 / RATE,
        print(&take.audio)
    );
    Ok(())
}

/// An original phrase that says something different in every register.
fn phrase() -> Tune {
    let lead = Instrument { vibrato: [22.0, 5.6, 0.25], ..SAW };
    let notes = [
        (440.0, 60, 9),
        (495.0, -15, 9),
        (528.0, 30, 10),
        (660.0, -45, 11),
        (594.0, 60, 10),
        (528.0, -15, 9),
        (495.0, 30, 9),
        (440.0, -45, 9),
        (396.0, 30, 8),
        (495.0, 30, 9),
        (586.7, 120, 10),
    ];
    Tune::compile(Clock::Pal, &[Line::new(0, lead, 10, &notes)], &[(0, 12), (220, 14), (340, 12)], 560)
}

fn four_ways(f: &Folder, log: &mut String) -> Result<()> {
    let tune = phrase();
    let only = |chip, wood, bow| Mix {
        chip: [chip, 0.0, 0.0],
        wood: [wood, 0.0, 0.0],
        bow: [bow, 0.0, 0.0],
        room: 0.5,
        ..Mix::CHIP
    };
    let ms = (tune.seconds() * 1000.0) as u64 + 800;
    let take = |m: Mix| play(&tune, 7, ms, |s, _| s.target = m);
    let mut takes = vec![take(only(1.0, 0.0, 0.0)), take(only(0.0, 1.0, 0.0)), take(only(0.0, 0.0, 1.0))];
    takes.push(play(&tune, 7, ms, |s, t| {
        // the chip walks into the wood, and the wood is taken over by the bow
        let (a, b, c) = (only(1.0, 0.0, 0.0), only(0.2, 1.0, 0.0), only(0.0, 0.0, 1.0));
        let u = t as f64 / 1000.0;
        s.target = if u < 4.0 { a.towards(&b, (u - 1.0) / 2.5) } else { b.towards(&c, (u - 4.0) / 3.5) };
    }));
    // the first bridge: pitch at every gate, nothing of what happens inside a note
    let mut pitch_only = Phrase::new(60.0).vibrato(12.0);
    let notes = [
        (440.0, 60),
        (495.0, 15),
        (528.0, 30),
        (660.0, 45),
        (594.0, 60),
        (528.0, 15),
        (495.0, 30),
        (440.0, 45),
        (396.0, 30),
        (495.0, 30),
        (586.7, 120),
    ];
    for (hz, frames) in notes {
        pitch_only = pitch_only.note(69.0 + 12.0 * (hz as f32 / 440.0).log2(), frames as f32 / 50.0, Detache);
    }
    takes.push(Player::confident(ViolinPreset::golden().with_rosin(0.82), 107).play(&pitch_only).audio);
    matched(&mut takes, 0.08);
    for (name, t) in ["sid-chip", "sid-wood", "sid-bow", "sid-chip-wood-bow", "sid-pitch-only"].iter().zip(&takes) {
        f.save(log, name, t)?;
    }

    // how the same note is built up, partial by partial
    say!(log, "\npartials of a held 440 Hz against the first, dB");
    let held = Tune::compile(
        Clock::Pal,
        &[Line::new(0, Instrument { vibrato: [0.0; 3], ..SAW }, 5, &[(440.0, 150, 10)])],
        &[(0, 15)],
        160,
    );
    for (name, m) in [("chip", only(1.0, 0.0, 0.0)), ("wood", only(0.0, 1.0, 0.0)), ("bow", only(0.0, 0.0, 1.0))] {
        let m = Mix { room: 0.0, ..m };
        let y = play(&held, 7, 2600, |s, _| s.target = m);
        let y = ear(&y[48_000..], 0);
        let hz = pitch(&y, 440.0);
        let first = partial(&y, hz).norm();
        let row: Vec<String> =
            (2..=10).map(|k| format!("{:6.1}", db(partial(&y, hz * f64::from(k)).norm() / first))).collect();
        say!(log, "  {name:<5} {:+5.1} cents {}", cents(hz, Clock::Pal.pitch(Clock::Pal.word(440.0))), row.join(" "));
    }
    // the unit test of section 5: an ideal Helmholtz force is a sawtooth
    let force = helmholtz_force(0.34, 0.4, 0.15);
    let mut wood = Wood::new(&ViolinPreset::golden());
    (0..48_000).for_each(|i| {
        let phase = (440.0 * f64::from(i) / RATE).fract();
        wood.push(force * (2.0 * phase - 1.0));
    });
    say!(log, "  a sawtooth of {force:.2} N at the bridge hands {:.1} mW to the body", 1000.0 * wood.work());
    Ok(())
}

fn doppelspalt(f: &Folder, log: &mut String) -> Result<()> {
    say!(log, "\ntwo openings 1.08 m apart, listener 2 m away, bowed A4, openings only");
    let plain = Instrument { vibrato: [0.0; 3], ..SAW };
    let tune = Tune::compile(Clock::Pal, &[Line::new(0, plain, 5, &[(440.0, 250, 9)])], &[(0, 15)], 260);
    let wide = Scene { spread: 12.0, ..Scene::default() };
    let hz = Clock::Pal.pitch(Clock::Pal.word(440.0));
    let dark = wide.first_silence(hz, wide.z).ok_or_else(|| Error::other("openings too close"))?;
    let quiet = Scene { x: dark - 0.085, ..wide };
    let take = |scene: Scene, scrambled: bool| {
        play(&tune, 7, 5200, |s, _| {
            s.scrambled = scrambled;
            s.target = Mix { chip: [0.0; 3], bow: [1.0, 0.0, 0.0], plate: 0.0, room: 0.0, scene, ..Mix::CHIP };
        })
    };
    let arms = [
        ("middle", wide, false),
        ("half-a-wave-aside", quiet, false),
        ("same-place-one-closed", Scene { open: [1.0, 0.0], ..quiet }, false),
        ("same-place-scrambled", quiet, true),
        ("middle-opposite-phase", Scene { phase: core::f64::consts::PI, ..wide }, false),
    ];
    let mut all = Stereo::new();
    say!(log, "  {:<24}{:>9}{:>9}{:>9}  predicted", "", "1st dB", "2nd dB", "3rd dB");
    let mut zero = None;
    for (name, scene, scrambled) in arms {
        let y = take(scene, scrambled);
        // the right ear stands exactly on the spot
        let part = ear(&y[96_000..216_000], 1);
        let p = [1.0, 2.0, 3.0].map(|k| {
            // mean power over short windows, because the scrambled arm never holds still
            let w: Vec<f64> = part.as_chunks::<4800>().0.iter().map(|c| partial(c, hz * k).norm().powi(2)).collect();
            (w.iter().sum::<f64>() / w.len() as f64).sqrt()
        });
        let want = [1.0, 2.0, 3.0].map(|k| {
            let i = scene.intensity(hz * k, scene.x + 0.085, scene.z);
            if scrambled { i[1].sqrt() } else { i[0].sqrt() }
        });
        let (p0, w0) = *zero.get_or_insert((p, want));
        let cell = |a: [f64; 3], b: [f64; 3]| -> Vec<String> {
            a.iter().zip(b).map(|(a, b)| format!("{:9.1}", db(a / b).max(-60.0))).collect()
        };
        say!(log, "  {name:<24}{}  {}", cell(p, p0).concat(), cell(want, w0).concat());
        all.extend(&y[24_000..168_000]);
    }
    f.save(log, "doppelspalt-five-places", &all)
}

fn comma(f: &Folder, log: &mut String) -> Result<()> {
    say!(log, "\nthe comma: {:.6} Hz on 220 Hz, {:.2} cents", 220.0 * (COMMA - 1.0), 1200.0 * COMMA.log2());
    let plain = Instrument { ad: 0x6A, vibrato: [0.0; 3], ..SAW };
    let mut all = Stereo::new();
    for (name, back) in [("pure fifths", 220.0 * COMMA), ("tempered", 220.0)] {
        let lines = [Line::new(1, plain, 5, &[(back, 400, 9)]), Line::new(2, plain, 5, &[(220.0, 400, 9)])];
        let tune = Tune::compile(Clock::Pal, &lines, &[(0, 15)], 420);
        let words = Clock::Pal.pitch(Clock::Pal.word(back)) - Clock::Pal.pitch(Clock::Pal.word(220.0));
        for (who, chip, bow, sway) in
            [("chip", 1.0, 0.0, 0.0), ("steady violins", 0.0, 1.0, 0.0), ("two players", 0.0, 1.0, 1.0)]
        {
            let m = Mix { chip: [chip; 3], bow: [0.0, bow, bow], room: 0.0, ..Mix::CHIP };
            let y = play(&tune, 7, 8000, |s, _| {
                s.target = m;
                s.touch.sway = sway;
            });
            let both: Vec<f64> = y[72_000..360_000].iter().map(|s| f64::from(s[0] + s[1])).collect();
            let (rate, depth) = beating(&both, 220.0 + 0.5 * words, 1.0, 5.5);
            say!(log, "  {name:<12} {who:<14} registers {words:5.3} Hz, heard {rate:5.3} Hz, depth {depth:4.2}");
            all.extend(&y[24_000..312_000]);
        }
    }
    f.save(log, "comma-pure-then-tempered", &all)
}

fn circle(f: &Folder, log: &mut String, name: &str, fifths: Fifths) -> Result<()> {
    let tune = unclosed_circle(fifths);
    let mut all = Stereo::new();
    let mut clipped = 0;
    perform_circle(&tune, 7, |s, out| {
        clipped = s.clipped();
        all.extend(out);
    });
    say!(log);
    f.save(log, name, &all)?;
    say!(log, "  {} register writes, {clipped} clipped samples", tune.writes.len());
    let frame = tune.clock.frame() as f64 / tune.clock.hz() * RATE;
    for (i, n) in ACT_NAMES.iter().enumerate() {
        let part =
            &all[(f64::from(ACTS[i]) * frame) as usize..((f64::from(ACTS[i + 1]) * frame) as usize).min(all.len())];
        say!(log, "  {n:<20} {:6.1} dB", db(level(part)));
    }
    let held = &all[(4760.0 * frame) as usize..(4990.0 * frame) as usize];
    let both: Vec<f64> = held.iter().map(|s| f64::from(s[0] + s[1])).collect();
    let (rate, depth) = beating(&both, 221.5, 1.0, 5.5);
    say!(log, "  beating in act V: {rate:.2} Hz, depth {depth:.2}");
    Ok(())
}

fn memory(f: &Folder, log: &mut String) -> Result<()> {
    // the chip sings one tune; the performer then plays another one in its manner
    let chip = Instrument { vibrato: [34.0, 7.4, 0.12], ad: 0x29, ..PULSE };
    let heard = Tune::compile(
        Clock::Pal,
        &[Line::new(0, chip, 5, &[(440.0, 50, 9), (528.0, 50, 9), (594.0, 50, 10), (495.0, 100, 9)])],
        &[(0, 13)],
        270,
    );
    let m = Manner::of(&heard, 0);
    say!(
        log,
        "\nmanner heard: {:.0} cents at {:.1} Hz after {:.2} s, {:.0} % held",
        m.depth,
        m.rate,
        m.delay,
        100.0 * m.held
    );
    let other = |sound| {
        let notes = [(330.0, 75, 9), (396.0, 25, 9), (371.25, 50, 9), (330.0, 50, 9), (293.3, 150, 9)];
        Tune::compile(Clock::Pal, &[Line::new(0, sound, 5, &notes)], &[(0, 14)], 370)
    };
    let bow = Mix { chip: [0.0; 3], bow: [1.0, 0.0, 0.0], room: 0.5, ..Mix::CHIP };
    let plain = Instrument { vibrato: [0.0; 3], ..TRIANGLE };
    let mut takes = vec![
        play(&heard, 7, 5600, |s, _| s.target = Mix { room: 0.5, ..Mix::CHIP }),
        play(&other(plain), 7, 7800, |s, _| s.target = bow),
        play(&other(m.sound(plain)), 7, 7800, |s, _| s.target = bow),
    ];
    matched(&mut takes, 0.08);
    f.save(log, "memory-chip-plain-remembered", &takes.concat())
}

fn starwake_reference(f: &Folder, log: &mut String) -> Result<()> {
    let words = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/starwake.words"))?;
    let words: Vec<u16> = words.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    let mut all = Stereo::new();
    for (section, w) in words.as_chunks::<16>().0.iter().enumerate() {
        let take = starwake::perform(w, section as u32).ok_or_else(|| Error::other("pitch out of range"))?;
        all.extend(take.as_chunks::<2>().0);
    }
    f.save(log, "reference-starwake-violin", &all)
}

type Part = fn(&Folder, &mut String) -> Result<()>;

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let f = Folder(args.next().unwrap_or_else(|| "out".into()).into());
    fs::create_dir_all(&f.0)?;
    let pure: Part = |f, log| circle(f, log, "strada-1-unclosed-circle", Fifths::Pure);
    let closed: Part = |f, log| circle(f, log, "strada-1-closed-control", Fifths::Tempered);
    let parts: Vec<Part> = match args.next().as_deref() {
        Some("circle") => vec![pure],
        _ => vec![reference, starwake_reference, four_ways, doppelspalt, comma, memory, pure, closed],
    };
    // each part on its own thread, each report whole and in order
    std::thread::scope(|scope| {
        let running: Vec<_> = parts
            .into_iter()
            .map(|part| {
                let f = &f;
                scope.spawn(move || {
                    let mut log = String::new();
                    part(f, &mut log).map(|()| log)
                })
            })
            .collect();
        for r in running {
            print!("{}", r.join().map_err(|_| Error::other("a part panicked"))??);
        }
        Ok(())
    })
}
