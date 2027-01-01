//! The director behind plain WebAssembly exports: numbers in, samples out.
//!
//! One performance per instance. Memory is read by the caller at the returned
//! addresses right after the call; nothing is serialised.

use std::cell::RefCell;
use strada::FRAME;
use strada::director::{Director, Piece};
use strada::lift::{Lifter, Track};
use strada::sid::{Clock, Write};
use strada::stage::LOOK;
use strada::stereo::{self, Stereo};

struct House {
    director: Director,
    sound: [[f32; 2]; FRAME],
    look: [f32; LOOK],
}

thread_local! {
    static HOUSE: RefCell<Option<Box<House>>> = const { RefCell::new(None) };
}

fn with<T: Default>(f: impl FnOnce(&mut House) -> T) -> T {
    HOUSE.with_borrow_mut(|h| h.as_deref_mut().map(f).unwrap_or_default())
}

/// Start a piece by number. Returns its length in milliseconds, or 0 if there is no
/// such piece. A live piece answers -1.
#[unsafe(no_mangle)]
pub extern "C" fn start(piece: usize, seed: u32, from_ms: u32) -> i32 {
    let Some(&piece) = Piece::ALL.get(piece) else { return 0 };
    let mut director = Director::new(piece, u64::from(seed));
    if from_ms > 0 {
        director.jump(u64::from(from_ms));
    }
    let length = i32::try_from(director.length()).unwrap_or(-1);
    HOUSE.set(Some(Box::new(House { director, sound: [[0.0; 2]; FRAME], look: [0.0; LOOK] })));
    length
}

/// Play one millisecond. Returns the address of 48 stereo samples.
#[unsafe(no_mangle)]
pub extern "C" fn render() -> usize {
    with(|h| {
        h.director.render(&mut h.sound);
        h.sound.as_ptr() as usize
    })
}

/// Milliseconds played.
#[unsafe(no_mangle)]
pub extern "C" fn now() -> f64 {
    with(|h| h.director.stage.now() as f64)
}

/// Measurements of this moment. Returns the address of [`look_len`] floats.
#[unsafe(no_mangle)]
pub extern "C" fn look() -> usize {
    with(|h| {
        h.director.stage.look(&mut h.look);
        h.look.as_ptr() as usize
    })
}

/// Number of floats in [`look`].
#[unsafe(no_mangle)]
pub extern "C" fn look_len() -> usize {
    LOOK
}

/// Carry out the action at this address.
#[unsafe(no_mangle)]
pub extern "C" fn act(ordinal: usize, a: f64, b: f64, c: f64) -> bool {
    with(|h| h.director.act(ordinal, a, b, c))
}

/// Tell the chip something at a cycle, in order of time.
#[unsafe(no_mangle)]
pub extern "C" fn tell(cycle: f64, reg: u32, value: u32) {
    with(|h| h.director.write(Write { cycle: cycle as u64, reg: reg as u8, value: value as u8 }));
}

/// Ears on somebody else's music.
struct Radio {
    ears: Stereo,
    pcm: [[f32; 2]; stereo::HOP],
    look: [f32; stereo::LOOK],
}

thread_local! {
    static RADIO: RefCell<Option<Box<Radio>>> = const { RefCell::new(None) };
}

/// Fresh ears. Returns where 10 ms of interleaved stereo have to be written.
#[unsafe(no_mangle)]
pub extern "C" fn tune_in() -> usize {
    let radio = Radio { ears: Stereo::default(), pcm: [[0.0; 2]; stereo::HOP], look: [0.0; stereo::LOOK] };
    RADIO.with_borrow_mut(|r| r.insert(Box::new(radio)).pcm.as_ptr() as usize)
}

/// Hear what was written there. Returns the address of 75 floats, see `strada::stereo`.
#[unsafe(no_mangle)]
pub extern "C" fn overhear() -> usize {
    RADIO.with_borrow_mut(|r| {
        r.as_deref_mut().map_or(0, |r| {
            r.ears.hear(&r.pcm, &mut r.look);
            r.look.as_ptr() as usize
        })
    })
}

/// A recording on the desk and what was understood of it.
#[derive(Default)]
struct Desk {
    pcm: Vec<f32>,
    lifter: Lifter,
    track: Track,
    lanes: Vec<f32>,
    writes: Vec<f64>,
}

thread_local! {
    static DESK: RefCell<Desk> = RefCell::default();
}

/// Room for `n` samples of 48 kHz mono sound. Returns where to put them.
#[unsafe(no_mangle)]
pub extern "C" fn desk(n: usize) -> usize {
    DESK.with_borrow_mut(|d| {
        d.pcm = vec![0.0; n];
        d.pcm.as_ptr() as usize
    })
}

/// Listen to one more minute of it. Returns the share heard so far; at 1 the results
/// below are ready.
#[unsafe(no_mangle)]
pub extern "C" fn lift() -> f64 {
    DESK.with_borrow_mut(|d| {
        if !d.pcm.is_empty() {
            d.lifter = Lifter::new(&core::mem::take(&mut d.pcm));
        }
        d.lifter.more();
        let done = d.lifter.done();
        if done >= 1.0 {
            d.track = core::mem::take(&mut d.lifter).finish();
            d.lanes =
                d.track.sung.iter().flat_map(|s| [s.hz, s.level, s.bright, f32::from(u8::from(s.stroke))]).collect();
            let tune = d.track.tune(Clock::Pal, 0);
            d.writes = tune.iter().flat_map(|w| [w.cycle as f64, f64::from(w.reg), f64::from(w.value)]).collect();
        }
        done
    })
}

/// Looks, one per 10 ms.
#[unsafe(no_mangle)]
pub extern "C" fn looks() -> usize {
    DESK.with_borrow(|d| d.track.sung.len())
}

/// Address of pitch, level, brightness and stroke of every look.
#[unsafe(no_mangle)]
pub extern "C" fn lanes() -> usize {
    DESK.with_borrow(|d| d.lanes.as_ptr() as usize)
}

/// Address of the loudness picture, 120 bytes for every look.
#[unsafe(no_mangle)]
pub extern "C" fn picture() -> usize {
    DESK.with_borrow(|d| d.track.picture.as_ptr() as usize)
}

/// The line as register writes: how many numbers there are, three for each write,
/// its cycle, register and value.
#[unsafe(no_mangle)]
pub extern "C" fn registers() -> usize {
    DESK.with_borrow(|d| d.writes.len())
}

/// Address of those numbers.
#[unsafe(no_mangle)]
pub extern "C" fn registers_at() -> usize {
    DESK.with_borrow(|d| d.writes.as_ptr() as usize)
}
