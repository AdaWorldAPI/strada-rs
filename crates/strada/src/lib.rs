//! One stream of SID register writes, heard through several bodies.
//!
//! ```text
//! register writes ─┬─► Chip ───────────────► electronic voice ──────────┐
//!                  │     └─► force at the bridge ─► Wood ─┐             ├─► listener
//!                  └─► Bowing ─► BowFrame ─► ndarray Violin ─► two apertures ─► room
//! ```
//!
//! The writes are the only score. [`stage::Stage`] plays them, and everything that
//! can be seen is measured on the way, before it disappears into the final sound.

pub mod aperture;
pub mod band;
pub mod belief;
pub mod bow;
pub mod circle;
pub mod company;
pub mod compose;
pub mod curve;
pub mod director;
pub mod ear;
pub mod finale;
pub mod gesture;
pub mod graph;
pub mod guitar;
pub mod harmony;
pub mod hearing;
pub mod helix;
pub mod impromptu;
pub mod improvise;
pub mod insight;
pub mod lift;
pub mod manner;
pub mod motion;
pub mod mouths;
pub mod observe;
pub mod orchestra;
pub mod part;
pub mod passage;
pub mod performer;
pub mod qualia;
pub mod reader;
pub mod reason;
pub mod recall;
pub mod resonance;
pub mod room;
pub mod score;
pub mod sid;
pub mod solo;
pub mod stage;
pub mod stereo;
pub mod tune;
pub mod voice;
pub mod wood;

/// Output samples per second.
pub const RATE: f64 = ndarray::hpc::audio::bowed::SAMPLE_RATE as f64;
/// Output samples per control step of one millisecond.
pub const FRAME: usize = ndarray::hpc::audio::bowed::FRAME;
/// Speed of sound in air, m/s.
pub const SOUND: f64 = 343.0;
