# strada-rs

A Commodore 64 sound chip, a bow and a wooden body perform one stream of register
writes. The water shows the field they make.

![Four frames: the old machine, two openings, the circle that stays open, and the game on the water](docs/img/strada.jpg)

`dist/strada.html` is the whole thing in one offline file of 1 MiB: instrument,
score, picture and a playable 6502 game. Nothing in it is recorded.

![A recording on the desk: its line in cyan, Strada's string in gold, the movement of her bow below](docs/img/desk.jpg)

| | |
|---|---|
| **The unclosed circle** | Two minutes for three voices. A chip tune finds a bow, two openings answer each other, twelve pure fifths climb and come back a comma too high. A violin alone reads the chip's arpeggios and slides as gestures. Then a concerto: a C64 and an orchestra call and answer, play a canon, and walk the circle again together. |
| **The band** | Eight short concerts for piano, organ, flute and strings, from a parlour to a cathedral, in a tracker that can be written in. Opens MIDI files. |
| **The machine that dreamed it was wood** | Starwake from [C64-rs](https://github.com/AdaWorldAPI/C64-rs), unchanged and playable. One slider leads from its own bitmap and chip to water and violin. |
| **Your own music** | Any recording through the two openings, left channel left, right channel right, in six waters. Its leading voice is lifted into register writes, and Strada plays along: crossfader, split monitor, practice. Save what she knows, and she plays it later without the recording, softer or with more longing, or plays Starwake in that manner. Or share another tab and let her learn from what it plays, held in memory only. One fader can move just the part she plays and leave the rest of the song as it is. |
| **Long notes** | The laboratory. Walk through the interference, draw the bow by hand, close an opening, scramble the phase, change the wood. |
| **The comma** | 220 Hz against 223 Hz, on equal strings or an open D against a stopped G, and the tempered control. |
| **States** | Eleven of lance-graph's 219 named musical states as small pieces, each with its mode, progression and the tone it does not let go. |

## Build

Needs Rust (`rust-toolchain.toml`), a C++ compiler for SLEIGH, Python 3 with
`py65==1.2.0`, and Node 20 with Playwright for the page test.

```sh
python web/build.py                      # dist/strada.html
cargo run --release -p strada-cli        # out/*.wav and the measurements
cargo test                               # sound, 4 s
node web/test.cjs                        # the page in Chromium, 20 s
node web/still.cjs docs circle:96000     # an exact frame at 96 s
```

ndarray and C64-rs are fetched at pinned revisions and called, not copied.

`Dockerfile` builds the page and serves it as one static file.

The page needs no server. `server/` serves it and can keep songs she has learnt, as rows in
lance-graph: `STRADA_KEEP` is a folder that outlives the process, on Railway the volume,
and `STRADA_KEY` the key that whoever lists, opens or saves songs has to know. Without a
key nobody can. It needs lance-graph and ndarray checked out beside this repository; the
`Dockerfile` does that.

## How it hangs together

```text
register writes ─┬─► Chip ──────────────────► electronic voice ───────┐
                 │     └─► newtons at the bridge ─► Wood ─┐           ├─► listener
                 └─► Bowing ─► BowFrame ─► ndarray Violin ┴► openings ─► room
                                                            └─► partials ─► water
```

| file | what it is |
|---|---|
| `sid.rs` | the chip from single cycles; PAL and NTSC |
| `tune.rs` | music as register writes; STRADA I |
| `bow.rs` | a hand that reads registers every millisecond, 30 ms ahead |
| `wood.rs` | ndarray's body table as a bank that anything can push |
| `aperture.rs` | the two openings, the listener, `|P1 + P2|²` |
| `manner.rs` | vibrato and articulation taken from one tune and given to another |
| `ear.rs` | the players' cochlea, and what the finger does about it |
| `stereo.rs` | any music as twelve waves from two openings |
| `lift.rs` | the leading voice of a recording as pitch, strokes and registers |
| `curve.rs` | a line as motion: a few places with their speeds |
| `harmony.rs` | the way through the keys, when all of it has been heard |
| `part.rs` | the voice she follows, taken out of the recording |
| `passage.rs` | the notes of a passage, and practising it |
| `graph.rs`, `helix.rs` | every note as a 512 byte node of lance-graph |
| `recall.rs`, `performer.rs` | playing from those nodes alone, and carrying a manner to another piece |
| `qualia.rs`, `compose.rs` | named musical states, and a piece from each |
| `gesture.rs` | the chip's curves as a bow means them: runs, glides, late vibrato |
| `finale.rs`, `orchestra.rs` | the concerto; sections, two cellos and a kettledrum that read chips of their own |
| `improvise.rs` | the violins fill the gaps of the game |
| `reader.rs` | which home, mode and named states a sound resembles, live |
| `stage.rs`, `director.rs` | everybody together; every control is a numbered action |
| `web/water.js` | the picture, from partials and travel time |
| `web/desk.js` | two decks and a monitor |
| `web/world.js` | what the guest's events mean to the instrument |

Piece, seed and the list of actions are a whole performance and repeat it sample
by sample in the same build. What was measured, what is an artistic choice and
what is open: [docs/NOTES.md](docs/NOTES.md).

MIT
