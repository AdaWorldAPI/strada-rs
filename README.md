# strada-rs

A Commodore 64 sound chip, a bow and a wooden body perform one stream of register
writes. The water shows the field they make.

![Four frames: the old machine, two openings, the circle that stays open, and the game on the water](docs/img/strada.jpg)

`dist/strada.html` is the whole thing in one offline file of 456 KiB: instrument,
score, picture and a playable 6502 game. Nothing in it is recorded.

| | |
|---|---|
| **The unclosed circle** | Two minutes for three voices. A chip tune finds a bow, two openings answer each other, twelve pure fifths climb and come back a comma too high. |
| **The machine that dreamed it was wood** | Starwake from [C64-rs](https://github.com/AdaWorldAPI/C64-rs), unchanged and playable. One slider leads from its own bitmap and chip to water and violin. |
| **Long notes** | The laboratory. Walk through the interference, draw the bow by hand, close an opening, scramble the phase, change the wood. |
| **The comma** | 220 Hz against 223 Hz, and the tempered control. |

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
| `stage.rs`, `director.rs` | everybody together; every control is a numbered action |
| `web/water.js` | the picture, from partials and travel time |
| `web/world.js` | what the guest's events mean to the instrument |

Piece, seed and the list of actions are a whole performance and repeat it sample
by sample in the same build. What was measured, what is an artistic choice and
what is open: [docs/NOTES.md](docs/NOTES.md).

MIT
