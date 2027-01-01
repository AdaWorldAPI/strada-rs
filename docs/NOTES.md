# Notes

Measured means: printed by `cargo run --release -p strada-cli` or checked by a test.
Nobody has judged the sound by ear yet.

## References kept

| reference | result |
|---|---|
| ndarray's approved study | `reference-ndarray-study.wav` is byte for byte the file that ndarray's own example writes at the pinned revision |
| Starwake at `6a966fe` | rebuilt: 439 winning frames match py65, its instrument test passes, its eight phrases are rendered by its own `perform` |
| the guest inside this page | 65 536 bytes equal to an untouched C64-rs machine in each of 700 frames, with both renderers reading it |

## The bow reads registers

Starwake plays the pitch found at each gate. Here the hand sees every write, so
vibrato, slides and pulse width arrive as movement. Held notes from G3 to A5:

* one slip per period (1.0 to 1.1 on most notes; the worst measured was 3.4, a loud
  G3 pressed 15 % harder),
* within 4 cents of the register word.

Two things had to be learned. The chip's envelope overshoots, and an arm that
follows it pulls too fast before the string has caught: 2 to 4 slips per period.
Now a fast attack is anticipated and its peak is a third as high. And a turn of the
bow inside a note needs the same preparation as a new note.

The pressure law and the shape of a stroke come from ndarray's `Player`, which
works on finished phrases only. This hand draws up to 1.1 m before it turns; a real
bow has about 0.62 m.

## Sawtooth and horsehair

An ideal bowed string pushes the bridge with a sawtooth of height `Z v / β`, here
0.91 N at 0.4 m/s. So a SID sawtooth can be given to the wood in newtons and compared.
Partials of a held A4 against the first, in dB:

| | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|
| chip | −6.0 | −9.6 | −12.1 | −14.1 | −15.7 | −17.0 |
| chip in the wood | −8.9 | −16.4 | −6.8 | −16.3 | −22.6 | −20.2 |
| bow | −14.2 | −33.2 | −12.7 | −29.9 | −39.2 | −27.3 |

The body already decides which partials stand out: the fourth is strong in both. What
the hair and the string's losses do is the difference between the last two rows.

The body is linear. Crossfading the two outputs is therefore the same as crossfading
the two forces at the bridge, except that the bowed string also feels the body move.

## Two openings

**What the engine knows.** The air in ndarray's violin is one signal. The far ear
hears half of it 0.19 ms later. The openings share their source, and their separate
fields here are rebuilt from it; they are not two observations. The copy of that air
and of the open strings matches the original sample by sample (test).

**What follows.** With the openings 1.08 m apart, twelve times wider than on a violin,
and the listener 2 m away, level at the right ear against the middle:

| place | 1st | 2nd | 3rd partial | `\|P1+P2\|²` says |
|---|---|---|---|---|
| half a wave aside | −21.5 | +0.1 | −20.3 | −21.5, +0.1, −20.3 |
| same place, one closed | −7.2 | −6.7 | −6.0 | −7.2, −6.8, −6.0 |
| middle, opposite phase | −14.9 | −8.6 | −4.5 | −14.9, −8.6, −4.5 |

**A step to the side turns the note into its octave.** Odd partials vanish and even
ones arrive in step. At the true 9 cm no low note can be silenced; the first silence
needs more than about 1.9 kHz.

The silence was missing at first. The open A string rings along at 440 Hz and filled
it. In the laboratory "Wooden front" turns wood and open strings down together.

With the phase scrambled the levels scatter by several dB around the sum without the
cross term. The run is too short to call that agreement.

## The comma

| | registers | heard | depth |
|---|---|---|---|
| chip | 2.995 Hz | 2.995 Hz | 1.01 |
| violins, steady hands | 2.995 Hz | 3.015 Hz | 1.02 |
| violins, human hands | 2.995 Hz | 3.31 Hz | 0.71 |
| tempered, steady | 0 | 1.7 Hz | 0.13 |
| act V, everything | 2.995 Hz | 3.06 Hz | 0.87 |

A register step is 0.059 Hz, so 3.0015 becomes 2.995. Two people drift by a cent or
two each. That moved the beat by a tenth in this take.

A violin body hardly radiates 220 Hz; its lowest resonance is at 273 Hz. Much of the
beating of two violins is therefore 6 Hz in the octave. In act V the chip's triangles
carry the slow 3 Hz underneath.

## The picture

The water is the sound field with its clock slowed: wavelengths stay `c / f`, waves
run at 1.15 m/s instead of 343, and a point at distance `r` shows what left the source
`r / 1.15` seconds ago. Interference depends on lengths, so it is the audible one.
Real time is kept for loudness, beats and the edges of notes.

Not acoustics: amplitude falls with the square root of the distance, exposure adapts
to each player, high partials are drawn lower, the string's swing is enlarged. The
corner on the string is the one that runs round a bowed string once per period, slowed.

## The game

The guest decides, the instrument interprets: prism, open string; mine, blow on the
bridge; shield, one opening turning against the other; change of direction, change of
bow; a mine nearby, bow towards the bridge; faster sky, other wood. None of it is
written back. The browser does not lift code: the block graph is built there from rows
that C64-rs lifted during the build.

## Cost

One thread of this 4-core cloud machine, WebAssembly with `simd128`:

| | × real time |
|---|---|
| chip only | 15 |
| one violin in the game | 6.4 |
| three violins, wood, room | 3.2 |

The instrument is 132 KiB of WebAssembly and uses 3 to 6 MiB of memory. Not measured:
phones, real graphics cards, battery. Where an AudioWorklet is refused, a worker
renders ahead, and its lead grows if it was late. A machine slower than real time
will stutter; nothing thins out the ensemble for it yet.

## Local smoothing

Found, not read: reports that OpenAI published a proof with a Lean formalisation in
October 2026, and an exposition, [arXiv 2611.30274](https://arxiv.org/abs/2611.30274).
The original manuscript still has to be read. Nothing here uses the theorem or gains from
it. The finite object that could be compared is already here: a sum of six waves per
source with known travel times against a dense solution of the wave equation.

## Not built

**A neural picture.** Download sizes checked on 1 January 2027: NanoDiffuser 272 MB,
SDXS DreamShaper 882 MB, DreamShaper 8 LCM INT8 1.03 GB, SD-Turbo Q8 1.61 GiB. No model
was run. There was no graphics card to measure on, and software rendering would say
nothing about memory or speed. The place for it is the distant picture, made well before
it is needed: `compose()` in `web/app.js` already separates what happens from how it
looks.

Byte products in FP32: 2²⁴ holds 258 products of 255 × 255, so sums of up to 256 are
exact as long as no scale is applied before the end.

**A2UI.** The actions have its shape: an address, arguments, no handlers. The smallest
missing connection is a class whose `ActionDef` ordinals are `Action::ALL` and whose
fields are the eighteen numbers of a `Mix`. Then Ada can send one changed field, "the
openings further apart", as a `NodeDelta` of a few bytes. Minting that class belongs to
OGAR and was not done here.

**A performer who learns.** `manner.rs` measures and imitates. Claims about practice need
the controls of the performer-memory contract (EXO-667).

Also open: PSID and RSID files, lifting arbitrary programs in the browser, double
stops, measured bridge admittance of a real instrument.
