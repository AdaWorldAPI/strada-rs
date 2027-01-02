//! The director behind plain WebAssembly exports: numbers in, samples out.
//!
//! One performance per instance. Memory is read by the caller at the returned
//! addresses right after the call; nothing is serialised.

use lance_graph_contract::canonical_node::{NodeGuid, NodeRow};
use std::cell::{Cell, RefCell};
use std::sync::LazyLock;
use strada::FRAME;
use strada::band::PLAYERS;
use strada::bow::Muscle;
use strada::director::{Director, Piece};
use strada::graph;
use strada::harmony::Listener;
use strada::lift::{Lifter, Sung, Track};
use strada::passage::{Coach, Passage};
use strada::performer::{self, Performer};
use strada::reader::{self, Reader};
use strada::recall::Feeling;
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
    let Some(piece) = Piece::at(piece) else { return 0 };
    let mut director = Director::new(piece, u64::from(seed));
    if from_ms > 0 {
        director.jump(u64::from(from_ms));
    }
    let length = i32::try_from(director.length()).unwrap_or(-1);
    HOUSE.set(Some(Box::new(House { director, sound: [[0.0; 2]; FRAME], look: [0.0; LOOK] })));
    length
}

thread_local! {
    static TAPE: RefCell<Vec<[i16; 2]>> = const { RefCell::new(Vec::new()) };
}

/// Play the low strings and the drum of a piece beforehand. Returns how many stereo
/// samples of two bytes lie at [`tape_at`]; 0 if the piece has none.
#[unsafe(no_mangle)]
pub extern "C" fn rehearse(piece: usize, seed: u32) -> usize {
    let Some(piece) = Piece::at(piece) else { return 0 };
    let mut director = Director::new(piece, u64::from(seed));
    let span = director.pit_span();
    let tape = director.stage.pit().map(|p| p.rehearse(span.start, span.end)).unwrap_or_default();
    TAPE.replace(tape);
    TAPE.with_borrow(Vec::len)
}

/// Address of the tape, or of room for a part of it.
#[unsafe(no_mangle)]
pub extern "C" fn tape_at() -> usize {
    TAPE.with_borrow(|t| t.as_ptr() as usize)
}

/// Room for `n` stereo samples of a tape. Returns where to put them.
#[unsafe(no_mangle)]
pub extern "C" fn tape_room(n: usize) -> usize {
    TAPE.replace(vec![[0; 2]; n]);
    tape_at()
}

/// Hand what was put there to the piece that is playing, part after part.
#[unsafe(no_mangle)]
pub extern "C" fn tape_load() {
    with(|h| {
        let span = h.director.pit_span();
        if let Some(pit) = h.director.stage.pit() {
            TAPE.with_borrow(|t| pit.load(span.start, t));
        }
    });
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
    with(|h| h.director.now() as f64)
}

/// Measurements of this moment. Returns the address of [`look_len`] floats.
#[unsafe(no_mangle)]
pub extern "C" fn look() -> usize {
    with(|h| {
        h.director.look(&mut h.look);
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

thread_local! {
    static FILE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static SUNG: RefCell<Vec<i16>> = const { RefCell::new(Vec::new()) };
    static BAND: RefCell<[f32; 11 + 2 * PLAYERS]> = const { RefCell::new([0.0; 11 + 2 * PLAYERS]) };
    static TOLD: RefCell<String> = const { RefCell::new(String::new()) };
    static CONCERT_NAMES: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Room for a MIDI file of `n` bytes. Returns where to put it.
#[unsafe(no_mangle)]
pub extern "C" fn midi_room(n: usize) -> usize {
    FILE.replace(vec![0; n]);
    FILE.with_borrow(|f| f.as_ptr() as usize)
}

/// Sing the speech in the file: one channel of 16 bits at `rate`, with others humming as loud as `hum`, by who
/// longs to be home as much as `longs`, 0 to 1. The next
/// five are what she feels and the five after them what is there, each -7 to 7 or -8 for not known, in the
/// order of [`strada::resonance::AXES`]. Returns how many samples there are at [`strada::voice::RATE`]; they are
/// at [`sung_at`]; its chords and what is heard in its three parts are [`said`] bytes at [`reasons_at`].
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn say(
    rate: u32,
    seed: u32,
    hum: f64,
    longs: f64,
    a: i32,
    b: i32,
    c: i32,
    d: i32,
    e: i32,
    f: i32,
    g: i32,
    h: i32,
    i: i32,
    j: i32,
) -> usize {
    use strada::resonance::{NOBODY, Resonance64, Side};
    use strada::voice::{Curve, Speech, at_rate};
    let bytes = FILE.take();
    let pcm: Vec<i16> = bytes.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    let speech = Speech::of(&at_rate(&pcm, rate));
    let felt = Resonance64::new([f, g, h, i, j].map(|v| v as i8), [a, b, c, d, e].map(|v| v as i8), NOBODY);
    let curve = Curve { hum: hum.clamp(0.0, 4.0), ..speech.longing(u64::from(seed), felt, longs) };
    let chords: Vec<&str> = curve.chords().iter().map(|c| c.name).collect();
    let read = Side::ALL.map(|s| curve.read().side(s).map(|v| v.to_string()).join(" "));
    TOLD.replace(format!("{}\n{}", chords.join(" "), read.join("\n")));
    SUNG.replace(speech.sing(&curve).sound);
    SUNG.with_borrow(Vec::len)
}

/// Hear the music in the file: one channel of 16 bits at `rate`. What is heard is text at [`reasons_at`]: its chords,
/// its home, the five axes of all of it, and whether it was one line alone. Returns how many bytes.
#[unsafe(no_mangle)]
pub extern "C" fn listen(rate: u32) -> usize {
    use strada::hearing::{ALONE, hear};
    const NAMES: [&str; 12] = ["C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B"];
    let bytes = FILE.take();
    let pcm: Vec<i16> = bytes.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
    let h = hear(&pcm, rate);
    let chords: Vec<&str> = h.path().iter().map(|c| c.0.name).collect();
    let whole = h.says().whole().map(|v| v.to_string()).join(" ");
    let alone = u8::from(h.chordal < ALONE);
    TOLD.replace(format!("{}\n{}\n{whole}\n{alone}", chords.join(" "), h.home().map_or("", |k| NAMES[k])));
    TOLD.with_borrow(String::len)
}

/// Bytes there are to say about what [`say`] has sung.
#[unsafe(no_mangle)]
pub extern "C" fn said() -> usize {
    TOLD.with_borrow(String::len)
}

/// What the piece on the stand says to who hears it: axis `a` of it as a whole, or -8.
#[unsafe(no_mangle)]
pub extern "C" fn heard(a: usize) -> i32 {
    with(|h| h.director.band().map_or(-8, |b| i32::from(b.heard().whole().get(a).copied().unwrap_or(-8))))
}

/// Where [`say`] has put it.
#[unsafe(no_mangle)]
pub extern "C" fn sung_at() -> usize {
    SUNG.with_borrow(|s| s.as_ptr() as usize)
}

/// Put the file on the band's stand. Nothing happens if it is none.
#[unsafe(no_mangle)]
pub extern "C" fn midi() -> bool {
    let score = strada::score::read(&FILE.take());
    with(|h| match (h.director.band(), score) {
        (Some(band), Some(score)) => {
            band.stand(score);
            true
        }
        _ => false,
    })
}

/// Address of the band's notes: [`page_lines`] lines of [`page_steps`] bytes.
#[unsafe(no_mangle)]
pub extern "C" fn page_at() -> usize {
    with(|h| h.director.band().map_or(0, |b| b.page().as_ptr() as usize))
}

/// Lines of the page.
#[unsafe(no_mangle)]
pub extern "C" fn page_lines() -> usize {
    strada::band::LINES
}

/// Steps of a line.
#[unsafe(no_mangle)]
pub extern "C" fn page_steps() -> usize {
    strada::band::STEPS
}

/// How the band plays: first step, the one after the last, steps of silence, steps in a
/// beat, beats a minute, how many times faster at the end, a level and a part for each player, the
/// stops, whether they are drawn by themselves, the room from 0 to 1, its seconds, and whether
/// she plays by what she understands.
#[unsafe(no_mangle)]
pub extern "C" fn page_state() -> usize {
    with(|h| {
        let Some(b) = h.director.band() else { return };
        let ([from, to, rest], [tempo, faster], (stops, alone), p) = (b.round(), b.pace(), b.drawn(), b.players());
        let flag = |on: bool| f64::from(u8::from(on));
        let head = [from as f64, to as f64, rest as f64, b.split() as f64, tempo, faster];
        let tail = [f64::from(stops), flag(alone), b.size(), b.seconds(), flag(b.understands())];
        let all = head.into_iter().chain(p.iter().map(|p| p.0)).chain(p.iter().map(|p| p.1 as f64)).chain(tail);
        BAND.with_borrow_mut(|s| s.iter_mut().zip(all).for_each(|(s, v)| *s = v as f32));
    });
    BAND.with_borrow(|b| b.as_ptr() as usize)
}

/// Length of the concerts' names in UTF-8, a line each.
#[unsafe(no_mangle)]
pub extern "C" fn concerts() -> usize {
    CONCERT_NAMES.set(strada::score::CONCERTS.each_ref().map(|c| c.name).join("\n"));
    CONCERT_NAMES.with_borrow(String::len)
}

/// Address of the names.
#[unsafe(no_mangle)]
pub extern "C" fn concerts_at() -> usize {
    CONCERT_NAMES.with_borrow(|n| n.as_ptr() as usize)
}

/// Think the piece on the band's stand through. Returns the length of what there is to say, in
/// UTF-8, see `strada::insight::told`.
#[unsafe(no_mangle)]
pub extern "C" fn reasons() -> usize {
    let told = with(|h| h.director.band().map(|b| b.told()).unwrap_or_default());
    TOLD.set(told);
    TOLD.with_borrow(String::len)
}

/// Address of it.
#[unsafe(no_mangle)]
pub extern "C" fn reasons_at() -> usize {
    TOLD.with_borrow(|t| t.as_ptr() as usize)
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

/// Somebody who compares what sounds with the named states.
struct Attention {
    reader: Reader,
    pcm: [f32; reader::HOP],
    look: [f32; reader::LOOK],
}

thread_local! {
    static ATTENTION: RefCell<Option<Box<Attention>>> = const { RefCell::new(None) };
}

thread_local! {
    static HAND: RefCell<[u8; Muscle::BYTES]> = const { RefCell::new([0; Muscle::BYTES]) };
}

/// Where the bytes of a bow arm's memory lie, [`hand_len`] of them. They are only moved
/// by the functions below, by [`meet`] and [`practise`].
#[unsafe(no_mangle)]
pub extern "C" fn hand_at() -> usize {
    HAND.with_borrow(|h| h.as_ptr() as usize)
}

/// Bytes of it.
#[unsafe(no_mangle)]
pub extern "C" fn hand_len() -> usize {
    Muscle::BYTES
}

/// The first player learns them.
#[unsafe(no_mangle)]
pub extern "C" fn hand_give() {
    with(|h| HAND.with_borrow(|hand| h.director.stage.hand(0).recall(hand)));
}

/// Write them into the rows at [`keep`].
#[unsafe(no_mangle)]
pub extern "C" fn hand_write() {
    KEPT.with_borrow_mut(|k| HAND.with_borrow(|hand| k.iter_mut().skip(1).for_each(|r| graph::feels(r, hand))));
}

/// Room for a title of `n` bytes in UTF-8. Returns where to write it.
#[unsafe(no_mangle)]
pub extern "C" fn letters(n: usize) -> usize {
    TITLE.with_borrow_mut(|t| {
        *t = vec![0; n];
        t.as_ptr() as usize
    })
}

/// Write it into the rows at [`keep`].
#[unsafe(no_mangle)]
pub extern "C" fn entitle() {
    TITLE.with_borrow(|t| {
        KEPT.with_borrow_mut(|k| {
            if let (Some(first), Ok(t)) = (k.first_mut(), core::str::from_utf8(t)) {
                graph::entitle(first, t);
            }
        });
    });
}

thread_local! {
    static TITLE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Read them out of the rows at [`keep`].
#[unsafe(no_mangle)]
pub extern "C" fn hand_read() {
    KEPT.with_borrow(|k| HAND.set(graph::feel(k)));
}

/// Forget what was heard. Returns where 10 ms of mono sound have to be written.
#[unsafe(no_mangle)]
pub extern "C" fn attentive() -> usize {
    let fresh = Attention { reader: Reader::default(), pcm: [0.0; reader::HOP], look: [0.0; reader::LOOK] };
    ATTENTION.with_borrow_mut(|a| a.insert(Box::new(fresh)).pcm.as_ptr() as usize)
}

/// Hear what was written there.
#[unsafe(no_mangle)]
pub extern "C" fn notice() {
    ATTENTION.with_borrow_mut(|a| {
        if let Some(a) = a.as_deref_mut() {
            a.reader.hear(&a.pcm);
        }
    });
}

/// What it resembles: address of seven floats, see `strada::reader`.
#[unsafe(no_mangle)]
pub extern "C" fn reading() -> usize {
    ATTENTION.with_borrow_mut(|a| {
        a.as_deref_mut().map_or(0, |a| {
            a.reader.read(&mut a.look);
            a.look.as_ptr() as usize
        })
    })
}

/// The labels of all named states, a line each, in the order of their numbers from 1.
static LABELS: LazyLock<String> = LazyLock::new(|| {
    lance_graph_contract::qualia_profile::NAMED.iter().map(|n| n.label).collect::<Vec<_>>().join("\n")
});

/// Address of the labels in UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn labels_at() -> usize {
    LABELS.as_ptr() as usize
}

/// Their length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn labels() -> usize {
    LABELS.len()
}

/// A recording on the desk and what was understood of it.
#[derive(Default)]
struct Desk {
    pcm: Vec<f32>,
    lifter: Lifter,
    listener: Listener,
    track: Track,
    lanes: Vec<f32>,
    sure: Vec<u8>,
    writes: Vec<f64>,
    rows: Vec<NodeRow>,
    moment: Vec<[f32; 2]>,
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
        // first the keys, a minute at a time, then the line
        const MINUTE: usize = 6_000;
        const KEYS: f64 = 0.2;
        if !d.pcm.is_empty() {
            let (hops, _) = d.pcm.as_chunks::<{ strada::reader::HOP }>();
            let at = d.listener.looks();
            if at == 0 {
                d.lifter = Lifter::new(&d.pcm);
            }
            hops.iter().skip(at).take(MINUTE).for_each(|x| d.listener.hear(x));
            let now = d.listener.looks();
            if now < hops.len() {
                return KEYS * now as f64 / hops.len() as f64;
            }
            d.pcm = Vec::new();
        }
        d.lifter.more();
        let done = d.lifter.done();
        if done < 1.0 {
            return KEYS + (1.0 - KEYS) * done;
        }
        if done >= 1.0 {
            d.track = core::mem::take(&mut d.lifter).finish();
            d.lanes =
                d.track.sung.iter().flat_map(|s| [s.hz, s.level, s.bright, f32::from(u8::from(s.stroke))]).collect();
            d.sure = d.track.sung.iter().map(|s| (127.0 * s.clear).clamp(0.0, 255.0) as u8).collect();
            let tune = d.track.tune(Clock::Pal, 0);
            d.writes = tune.iter().flat_map(|w| [w.cycle as f64, f64::from(w.reg), f64::from(w.value)]).collect();
            d.rows = graph::rows(&Passage::new(d.track.clone()));
            core::mem::take(&mut d.listener).finish().write(&mut d.rows);
        }
        done
    })
}

/// Replace the sound written at [`desk`] by the voice that was followed in it. One
/// channel at a time, after [`lift`] has finished.
#[unsafe(no_mangle)]
pub extern "C" fn voice() -> usize {
    DESK.with_borrow_mut(|d| {
        let Desk { pcm, track, .. } = d;
        strada::part::voice(pcm, &track.sung);
        pcm.as_ptr() as usize
    })
}

/// How many rows of 512 bytes the graph has, see `strada::graph`.
#[unsafe(no_mangle)]
pub extern "C" fn rows() -> usize {
    DESK.with_borrow(|d| d.rows.len())
}

/// Address of the rows.
#[unsafe(no_mangle)]
pub extern "C" fn rows_at() -> usize {
    DESK.with_borrow(|d| d.rows.as_ptr() as usize)
}

thread_local! {
    static STANDS: RefCell<[f32; 9]> = const { RefCell::new([0.0; 9]) };
}

/// Where the note of a row at [`keep`] stands in the harmony: whether that is known,
/// home, mode, how sure, three named states, the bass in semitones above home or -1, and
/// the row of the first note of the section. Returns the address of nine floats.
#[unsafe(no_mangle)]
pub extern "C" fn stands(row: usize) -> usize {
    let s = KEPT.with_borrow(|k| k.get(row).and_then(graph::standing));
    STANDS.with_borrow_mut(|out| {
        *out = s.map_or([0.0; 9], |s| {
            let near = s.near.map(f32::from);
            let bass = s.bass.map_or(-1.0, |b| b as f32);
            [1.0, s.home as f32, s.mode as f32, s.sure as f32, near[0], near[1], near[2], bass, s.first as f32]
        });
        out.as_ptr() as usize
    })
}

/// Where 100 ms of interleaved stereo up to the middle of a note have to be written.
#[unsafe(no_mangle)]
pub extern "C" fn moment() -> usize {
    DESK.with_borrow_mut(|d| {
        d.moment = vec![[0.0; 2]; graph::MOMENT];
        d.moment.as_ptr() as usize
    })
}

/// Add what those say to a row.
#[unsafe(no_mangle)]
pub extern "C" fn attend(row: usize) {
    DESK.with_borrow_mut(|d| {
        let Desk { rows, moment, .. } = d;
        if let Some(row) = rows.get_mut(row) {
            graph::heard(row, moment);
        }
    });
}

/// A byte per look: how clearly the leading voice stood out, 127 is clear.
#[unsafe(no_mangle)]
pub extern "C" fn sure() -> usize {
    DESK.with_borrow(|d| d.sure.as_ptr() as usize)
}

thread_local! {
    static KEPT: RefCell<Vec<NodeRow>> = const { RefCell::new(Vec::new()) };
}

/// Room for `n` rows that were kept. Returns where to write their bytes.
#[unsafe(no_mangle)]
pub extern "C" fn keep(n: usize) -> usize {
    let blank = NodeRow { key: NodeGuid::local(0), edges: Default::default(), value: [0; 480] };
    KEPT.with_borrow_mut(|k| {
        *k = vec![blank; n];
        k.as_ptr() as usize
    })
}

/// Put the melody of Starwake in their place, played the way they were played. Returns
/// the number of rows, 0 if there was nobody to learn from.
#[unsafe(no_mangle)]
pub extern "C" fn carry_over(looks: usize) -> usize {
    KEPT.with_borrow_mut(|k| {
        if graph::check(k).is_err() {
            return 0;
        }
        *k = Performer::of(k).play(&graph::rows(&Passage::new(performer::starwake(looks.clamp(10, 100)))));
        k.len()
    })
}

/// Where the kept rows lie.
#[unsafe(no_mangle)]
pub extern "C" fn kept_at() -> usize {
    KEPT.with_borrow(|k| k.as_ptr() as usize)
}

/// Play them from memory: softer, more hesitant, with more longing, lingering at the
/// end, each 0..1, and with this eccentricity of the vibrato. Afterwards [`looks`], [`lanes`], [`registers`] and [`rows`] are
/// those of this performance. Returns 0, or the length of a complaint that lies where
/// [`complaint`] says.
#[unsafe(no_mangle)]
pub extern "C" fn recall(soft: f64, hesitant: f64, longing: f64, linger: f64, rotor: f64) -> usize {
    let feeling = Feeling { soft, hesitant, longing, linger, rotor };
    match KEPT.with_borrow(|k| strada::recall::recall(k, &feeling)) {
        Ok((track, rows)) => DESK.with_borrow_mut(|d| {
            d.lanes =
                track.sung.iter().flat_map(|s| [s.hz, s.level, s.bright, f32::from(u8::from(s.stroke))]).collect();
            d.writes = track
                .tune(Clock::Pal, 0)
                .iter()
                .flat_map(|w| [w.cycle as f64, f64::from(w.reg), f64::from(w.value)])
                .collect();
            d.track = track;
            d.rows = rows;
            0
        }),
        Err(why) => {
            COMPLAINT.set(why);
            why.len()
        }
    }
}

thread_local! {
    static COMPLAINT: Cell<&'static str> = const { Cell::new("") };
}

/// Where the last complaint lies, in UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn complaint() -> usize {
    COMPLAINT.get().as_ptr() as usize
}

/// What the 32 facets of a row are called, a line each.
static NAMES: LazyLock<String> = LazyLock::new(|| graph::NAMES.join("\n"));

/// The musical states, a line each: what the archive calls it, and its feeling as four
/// shares from 0 to 1, divided by tabs.
static STATES: LazyLock<String> = LazyLock::new(|| {
    let line = |s: &strada::qualia::State| {
        let f = s.feeling();
        format!("{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}", s.label(), f.soft, f.hesitant, f.longing, f.linger)
    };
    strada::qualia::STATES.iter().map(line).collect::<Vec<_>>().join("\n")
});

/// Address of the states in UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn states_at() -> usize {
    STATES.as_ptr() as usize
}

/// Their length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn states() -> usize {
    STATES.len()
}

/// Address of the names in UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn names_at() -> usize {
    NAMES.as_ptr() as usize
}

/// Their length in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn names() -> usize {
    NAMES.len()
}

thread_local! {
    static COACH: RefCell<Option<Coach>> = const { RefCell::new(None) };
}

/// Room for `n` looks of a passage, four numbers each as in [`lanes`].
#[unsafe(no_mangle)]
pub extern "C" fn passage(n: usize) -> usize {
    DESK.with_borrow_mut(|d| {
        d.lanes = vec![0.0; 4 * n];
        d.lanes.as_ptr() as usize
    })
}

/// Put what the coach knows where [`registers`] and [`rows`] find it.
fn show(coach: &Coach) {
    DESK.with_borrow_mut(|d| {
        let tune = coach.best().tune(Clock::Pal);
        d.writes = tune.iter().flat_map(|w| [w.cycle as f64, f64::from(w.reg), f64::from(w.value)]).collect();
        d.rows = coach.graph();
    });
    HAND.set(coach.best().hand);
}

/// Begin to practise the looks written there. Returns how far the plain hand is from
/// the recording.
#[unsafe(no_mangle)]
pub extern "C" fn meet() -> f32 {
    let sung = DESK.with_borrow(|d| {
        let look = |l: &[f32; 4]| Sung { hz: l[0], level: l[1], bright: l[2], clear: 1.0, stroke: l[3] > 0.0 };
        d.lanes.as_chunks::<4>().0.iter().map(look).collect()
    });
    let mut passage = Passage::new(Track { sung, picture: Vec::new() });
    passage.hand = HAND.with_borrow(|h| *h);
    let coach = Coach::new(passage);
    show(&coach);
    let d = coach.distance;
    COACH.set(Some(coach));
    d
}

/// One pass of practice. Returns the distance it reached; the best state is kept.
#[unsafe(no_mangle)]
pub extern "C" fn practise() -> f32 {
    COACH.with_borrow_mut(|c| {
        c.as_mut().map_or(0.0, |c| {
            let d = c.pass();
            show(c);
            d
        })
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
