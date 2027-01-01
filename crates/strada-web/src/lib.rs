//! The director behind plain WebAssembly exports: numbers in, samples out.
//!
//! One performance per instance. Memory is read by the caller at the returned
//! addresses right after the call; nothing is serialised.

use std::cell::RefCell;
use strada::FRAME;
use strada::director::{Director, Piece};
use strada::sid::Write;
use strada::stage::LOOK;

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
