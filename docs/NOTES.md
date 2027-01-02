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

## The edge of a standing wave

Everything here was asked for by ear and then measured.

**More hair did not help.** With the hair rougher and its rubbing three times as loud,
noise above 3 kHz rose by 9 dB and the overtones did not change at all. Twice as tight a
hair, tried inside ndarray: over eight players −1.4 ± 1.5 points of notes that slip once a
period, three times −3.8 ± 1.3. A first try with one player had promised 26 points; that
was chance. A rosin that holds a quarter harder: −6.4 ± 1.9. None of this was kept.

**Where the wave locks** (`cargo run --release --example edge`, force against what ndarray
calls flowing). A tone repeats itself best just above the lightest bow that still holds
the string, 3 to 4 dB better than with the force used until now, and worst when pressed.
So the hand eases off while the string slips once a period and presses again when it
breaks loose twice. It remembers this per semitone, for up and down bow apart, and stays
18 % above the place where it broke. The bow weighs 10 % more at the frog and less at the
tip, a guess. What it gains in a real line, four players, misses against the period four
turns later (`--example settle`):

| | pressed | learnt |
|---|---|---|
| lark, first violin | −19.2 ± 0.1 dB | −21.0 ± 0.1 dB |
| its weakest tenth | −13.8 ± 0.2 dB | −16.2 ± 0.2 dB |
| canon, third player | −21.3 ± 0.2 dB | −22.2 ± 0.2 dB |
| once a period, a state | 99 ± 0 % | 92 ± 3 % |

The last row is the price: it strays over the edge now and then. The states were liked as
they were, so there the old hand and the golden violin stay. The solo draws its bow faster
than before, as in the states, and came to −21.6 dB with 95 %.

**Two long tones** show every roughness. With the new body and the learning hand the lower
string of "The comma" slipped twice a period in 33 % of the moments, before in 12 %, and
there was 5 dB more noise between 2 and 5 kHz. Two cellos play it now, at home at 220 Hz,
with a slower bow: 96 % once a period. The chip beside them is at 0.15 instead of 0.5.

**A bear that played like a hummingbird.** The game gives its bass four notes a second,
200 ms each, and a cello turned its bow for every one. Below 75 Hz its string needs longer
than that to fall into its swing, with any force. Now four notes go on one long bow that
stays on the string through the gaps, light and far from the bridge: 68 % of the moments
once a period over several tries, where it was 36. The lowest tones are still rough.

**The body.** Once the string is locked its overtones are given; what is heard of them is
up to the wood. ndarray's golden violin on earthy ground, with the low resonances made
broad (one at 533 Hz made a single C roar by 8 dB), a hill an octave wide around 2.7 kHz,
and a third more air through the openings. Against the golden one the overtones from the
fourth on are 2 to 4 dB stronger on three of four strings, and a scale of 31 semitones is
as even (3.8 against 4.0 dB).

**A viola** plays the third part of the circle. Its box is too small for its tuning, a
fourth deeper than a violin's under strings a fifth deeper, and it has a broad hill near
1 kHz. Made by rule, not fitted to an instrument.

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

Measured before the players could hear themselves.

A register step is 0.059 Hz, so 3.0015 becomes 2.995. Two people drift by a cent or
two each. That moved the beat by a tenth in this take.

A violin body hardly radiates 220 Hz; its lowest resonance is at 273 Hz. Much of the
beating of two violins is therefore 6 Hz in the octave. In act V the chip's triangles
carry the slow 3 Hz underneath.

## The chip's curves as gestures

A chip composer wrote a chord as an arpeggio of 40 ms a tone, a glide as small steps, a
vibrato that starts on time. Copied to the letter, a bow sounds like the machine.
`gesture.rs` reads what was meant: each tone of an arpeggio once, 135 ms at first and down
to 64, and the last one stays; two tones in turn are a trill; steps are one glide; the
vibrato comes after 0.4 s and grows for 1.3. Used for the violin alone in act VII and for
the first violins after it. The line there is original. Nothing of this was checked
against a recording of a violinist.

## The concerto

The chip has its three voices to itself. Violins, low strings and a kettledrum read two
more chips, which are not heard. Call and answer have the same registers tone for tone; the
difference is who reads them. The canon is tested: the chip has four bars later what the
violins had, and where three phrases sound at once no strong beat rubs. In the circle of
chords every root is a pure fifth above the last, so home ends 21.5 cents higher still.

Weighed like an ear (A-weighting), chip and strings lie within 5 dB of each other wherever
both play. Five strings are bowed one by one; the rest of each section are late, wandering
copies, a studio's trick. The drum is five damped tones with textbook ratios.

One thread here renders this act at 1.7 times real time, too little for a phone. Low
strings and drum depend on nothing but their score, so a worker plays them beforehand, 72 s
in about 17 s and 14 MB, and the act then costs what the others do, 2.5 times real time.
Whoever jumps there at once hears them live. Not measured on a phone.

## Does hearing steady the hand?

The ear is the causal cochlea of lance-graph's `musical-resonance-lab`, equal to it to
1e-12. It compares with the intended phase, so that a vibrato is not an error. Judged by
ndarray's ear in 100 ms windows, each row on fresh seeds; "wins" counts takes that are
nearer to the written pitch than the same take played deaf.

| unsteadiness | deaf | hearing itself | wins |
|---|---|---|---|
| none | 1.9 cents | 1.8 | 7 of 12 |
| ordinary | 2.3 | 2.3 | 4 of 12 |
| three times that | 5.0 | 3.9 | 11 of 12 |

So it removes the mean error (−0.9 to 0.0 cents) and helps a truly unsteady hand. The
ordinary one trembles no more than string and body do by themselves. Hearing another
player instead is a disaster (40 cents), as it should be. On the eight seeds used while
building it, the ordinary hand had won 8 of 8; that did not hold.

The first version was worse than deafness: strong partials leaked into the places of
weak ones and pulled everybody two cents flat. It now thinks in whole periods.

Hair, rosin, force, contact and verve were tried by ear against ndarray's approved
player, distance counted in that player's own scatter. The hand as it is: 0.95. Best
found: 0.94, which is nothing. Half or one and a half times the rosin: 1.3 to 1.4. Force
up or down by 15 to 50 %: 1.0 to 2.4. ndarray's own measure of a full tone was not used
as the aim, because it counts all roughness as bad and would choose no rosin.

## From a recording to the bow

One minute is heard in a second. Where the truth is known, share of looks within 50
cents: our own bow alone over 90 %; fast figures up to D7 over a soft chord 93 %, above
1600 Hz 86 %; over a chord half as loud again as the violin 89 %, above 1600 Hz 67 %.

Two old public recordings (Heifetz in the Chaconne, a Mendelssohn concerto with
orchestra; not in this repository) were used for trying out. There is no score to check
them against. The notes found belong to the right keys. Played live in the page, the
bow's own sound follows the lifted line in 97 and 96 % of the looks without delay. That
says that Strada plays what was lifted, not that it was lifted rightly.

Pitch, time and loudness are in a recording. Strokes are guessed from dips. String,
position, force and contact are what this hand would do. One voice is followed; double
stops lose a note, and when the orchestra leads, the orchestra is followed.

## Practice

A passage is a graph: notes in order, arcs to where the same figure was before. In a
pass she plays, hears herself with the ear that heard the recording, and corrects every
note in pitch, loudness and start. What counts are takes with seeds she did not learn
from. The best state is kept. Distance 1 is a quarter tone and 6 dB off all the time.

| six seconds of | before | after six passes, best kept |
|---|---|---|
| Chaconne, 0:10 | 0.27 | 0.28 |
| Chaconne, 0:24 | 0.48 | 0.26 |
| Chaconne, 0:40 | 0.30 | 0.28 |
| Mendelssohn, 0:04 | 0.30 | 0.29 |
| Mendelssohn, 0:30 | 0.50 | 0.39 |

These are means over eight seeds that took no part, neither in learning nor in choosing
the best pass. What was far off comes closer; what was close already does not. After two
to five passes it gets no better. Sharing what was learned between returns of a figure
brought nothing. Nor did taking larger steps where a correction had proved itself (0.26,
0.26, 0.28, 0.29 and 0.39 in the same order).
The distance knows pitch and loudness; tone colour, vibrato and attack are not in it.

## Two strings

The comma on two equal strings beats in every partial. With the lower tone on an open
string and the other one stopped on its neighbour, an open D against a fingered G,
the partials differ: the bow then sits near a quarter of the shortened string, its 4th and
8th partial are hardly excited, and those two stand still (1 to 4 % depth against 35 to
45 %). An open string has no finger, so it has neither vibrato nor correction.
`cargo run --release --example strings`.

## How many resonances

The idea to test: a master's violin differs from a pupil's by 30 to 80 resonance angles
instead of 12. No record of that figure was found, so it stood as a hypothesis.
`Body::Few(n)` keeps the strongest mode of each of n bands. With 12, 30, 60, 80 and 131
modes the beating, the vibrato and the held tone did not differ. The loudness from note to
note did: over two chromatic octaves it spreads 5.5, 4.9, 4.9, 4.3 and 3.8 dB. More
resonances made the more even violin. One way of thinning, one run, nobody listened blind.

The dull game was something else. It plays all 131 resonances, but its driver sends every
note 0.2 s long, equally loud, without vibrato, with a gap of 0.04 s. `improvise.rs` binds
and shades that line as it arrives and adds a second violin in the gaps. It has nothing
learned; it knows only what was sent so far.

## A cello for the bass

The game's third voice goes down to 55 Hz. The violin model was bowed at those pitches and
only scratched. Moved up by octaves and bound in pairs, the whole game was 7 dB less noisy
between its partials. A violin now plays what lies under its G string an octave or more higher, and the third voice of the
game has ndarray's cello. Its strings share the bridge, so a note that an open string knows
swells, and it goes on after the stroke. It is scaled from the violin by rule and was not
compared with a real one. Measurements are in ndarray's pull request 493.

## On headphones

On headphones the sound was flat. The pieces had a correlation of 0.90 between left and
right, and a listening example of the states, rendered without the room, 0.99. A phone
may hide that with its own processing; that was not measured. Now the second player sits to
the left and the third to the right, heard 0.35 ms later by the far ear, and the room is
louder: 0.46 for the states.

## Musical states

`qualia.rs` takes eleven of the 219 named states of lance-graph: coordinates from its
table, motions, held tones and harmony from its musical file. `compose.rs` writes sixteen
bars from one, in pure ratios. Where the archive names a mode and no chords, the
progression is an interpretation. How a coordinate becomes bow and tempo is ours.

Can the states be told apart by ear, the players' ear? The chip played each one, the bows
then another melody of the same state, and the cochlea's pitch histories were compared:

| | seed 7 | seed 21 | by chance |
|---|---|---|---|
| the same state | 6 of 11 | 7 of 11 | 1 |
| the same mode | 9 of 11 | 8 of 11 | about 5, seven are Dorian |

Recognised is not distinct. Against the scatter between chip and bow and between two
melodies, 2 of 55 pairs of states are more than 3 σ apart and 15 more than 2 σ; the
median is 1.5 σ. Grief and anger share one progression and are confused.
`cargo run --release --example recognise 7`.

Three facts about the archive itself:

* **Fifths and brightness.** Over 43 states that name one mode, the mode's place on the
  circle of fifths follows brightness with a rank correlation of 0.82. Partly circular:
  one author gave both, and the axis is described as modal light.
* **Families in words.** The stored Jina v3 fingerprints differ by 279 bits within a
  family and 387 between families, 3.0 σ of the latter. Every label contains the
  name of its family, which the fingerprint has seen. Against the 17 coordinates the
  distances agree only weakly (rank correlation 0.20). Gromov-Wasserstein transport,
  which gets no names, finds 2 of 219 states again, as by chance. The same method
  recovers 55 % when noise of 0.1 is added to the coordinates, so the method works here.
  It had 5 to 16 starts instead of the 100 the authors of GWTune recommend.
* **It leans to the bright side.** 190 of 219 states have positive valence, 24 negative;
  the mean is 0.28 and the lowest value -0.40. "Ending" is pleasant (0.40 to 0.55). For
  death the archive asks for a single tone, a hard stop or silence, and no consolation.
  None of these is among the eleven here.

In the order in which the 219 were written down, a family reads like a course: Rebirth goes
new centre, Lydian hint, fresh key, plagal support, stable new tonic. What is carried on is
the function. The mode is not: neighbours share it in 19 % of cases, by chance 21 %. The file
in lance-graph is sorted by name and has lost that order.

`reader.rs` listens the other way round. 127 of the 219 say something about tones: 73 name a
mode or degrees, 54 only a cadence or a linked song. Those became tone profiles and steps,
and the page says while it plays which home, which mode and which states the last seconds
resemble, for its own pieces and for any recording. Told neither key nor piece, over 11
pieces, chip and bows, two seeds: home and mode right in 19 of 44 (by chance fewer than 1),
the state among its first three in 10 of 44 (by chance 1). Most errors are the same tones
with another home, D Dorian taken for G Mixolydian. The weight of the bass was chosen on
these same pieces. `cargo run --release --example read 7`.

None of this says that a listener feels what a state is called. That needs listeners who
do not know the names.

## Learning from a tab

What a shared tab plays can teach her, ten minutes at most. Its sound is held in this
page's memory and lies on the left deck like a file, so that she can play on top of it. It
is not saved and not sent anywhere, and it is gone when something else is put there or she
plays from memory. Nothing is fetched from a link. Tried in Chromium with a second tab
that played a sawtooth: 99.8 % of the pitches within 60 cents. Attacks of 10 ms, which no
bow makes, split every note in two; with a rise of 40 ms each tone is one note. Not tried
with a concert, where the orchestra plays along. Phones cannot share a tab.

## Fading only one part

A crossfader between recording and Strada turns down the whole song. `part.rs` takes out
only the voice she follows: each partial is turned to rest with the known pitch, kept if
it moves slowly, and turned back. On a made-up mix of a vibrato voice over two held tones
what is left of the voice lies more than 15 dB below it and the others change by less than
1 dB. Played upside down beside the recording it cancels there, so the fader moves from the song as it is
to the song without that part and with Strada in its place.

What to expect of a real song: an instrument that plays the same tone or its octave loses
it too, the noise of hammer or bow stays, and of a piano chord only the voice that was
followed goes. On 40 s each of two old recordings of a violin with company the strongest
partial fell by 13 and 14 dB in the median, and by nothing in more than a quarter of the
moments, where another voice was followed. So a trace of it remains. Four minutes at most.
`cargo run --release --example part`.

## The graph

Every note is one `NodeRow` of lance-graph: 512 bytes, key, edges and thirty facets of
`classid(4) | 12`. `graph.rs` has the list. Row 0 is the recording. Edges lead to the
notes before and after, to the same moment of a figure before and after, and to the
beginning of the stroke. The key runs recording, figure, stroke, note, so a prefix finds
every return of a moment.

No concept was minted in OGAR for this. All classids have the default class on the left
and a plain number on the right. That is a placeholder, one constant long.

The three corrections of a note are `CausalEdge64` edges: intervention, P and O active,
truth from the passes through the crate's own `revision`. The intonation is a residue in
the six bytes of `helix`. That crate needs its own checkout of ndarray beside it, so the
encoder was copied and is held to the original by 128 cases. Whether helix does more here
than plain cents was not tested. Cents would be shorter.

Rows are written and read in memory and as a file. Nothing goes through lance-graph's
`persist_cycle` yet, and no lane uses Codec9.

## What the arm knows

The hand's memory of how little force holds a tone goes from pass to pass of practice,
into the rows (four bytes behind the corrections of a note) and back, and stays for the
next recording. It was hoped to make her better. On two old recordings it does not: mean
over eight players of the distance from the recording, in percent, fresh and with memory
40.6 and 41.0, 26.8 and 27.6, and of the next passage 47.0 and 46.8. A tone also repeats
itself 0.2 to 0.4 dB less exactly. So it has to prove itself: she keeps it only from the
pass that came closest, and where it makes a new passage worse she begins without it.
Keeping slow and fast strokes apart was tried and made held tones slip 1.28 times a period.

## Songs that are kept

`server/` serves the page and keeps songs for whoever has the key, in lance-graph's own
cycle store: a note is a row of 512 bytes, a song is an owner, saving it is one cycle and
so one version. `web/kept.cjs` learns a song, keeps it, ends the server, starts it again
and plays the song from memory. Only rows are kept, never the sound of a recording. The
server is not part of the workspace, because lance-graph's storage needs lance-graph and
ndarray checked out beside this repository, and about seven minutes here to compile.

## A swelling tone is not a row of strokes

A violinist's vibrato swells and fades six or seven times a second, and every swell was
taken for a new stroke: a made-up tone of 3 s with 8 dB of it had twenty. Looks are 10 ms
apart and each hears 64 ms, so a slow swell and a bite look the same there. Where the
pitch stays, the voice itself is now looked at every millisecond: a stroke rises by more
than 5 dB within 10 ms and stays up for another 20, a vibrato of 16 dB reaches 3.3. The
same look finds strokes so quick that the looks show no valley between them. On two old
recordings there are now 6 and 72 strokes where there were 7 and 80; nobody has counted
the true ones.

Tritones as votes for a key were tried, as a pair of fixed tones that only one key of each
mode has. Home and mode were right 16 times of 22 instead of 15, but 70 % of the time
instead of 72. Not kept.

## Motion and not slices

A note's pitch was six means and its loudness twelve. Now both are motion, as in myth,
where a movement is predicted from place and speed and only what the prediction misses
costs something: a few places with a value and a speed, a cubic between them, and the
places where it would miss most. Mean error over the 98 longer notes of two old
recordings, before packing into the row:

| | bytes | pitch, all and typical note | bytes | loudness |
|---|---|---|---|---|
| means of equal parts | 12 | 69 and 4.3 cents | 12 | 1.09 and 0.71 dB |
| three, four places evenly | 10 | 49 and 3.6 | 10 | 1.04 and 0.53 |
| the same where they are needed | 10 | 6.7 and 2.2 | 10 | 0.88 and 0.42 |

What a speed is written in matters as much. With sign, exponent and mantissa apart, the
idea of CodecBF16 in one byte, nothing is lost against two bytes of BF16. Tanh, the way
of Codec9 and Fisher's z, does as well for loudness and makes the pitch five times worse,
because a slide is a thousand times faster than an intonation. Base17 and Helix keep one
place on a template and were not tried for a line; the octave and the halftone were in
the sixteen bits of a pitch already.

Played from memory, rows against the line that was heard, the second recording: 95 % of
the looks within 8.2 cents instead of 70.7, loudness 0.85 dB instead of 1.08. Part of
that is a mistake the means had too: one wild look at the end of a note was taken for a
vibrato of a semitone. Her own line and loudness are still means, and so is brightness.

## The way through the keys

`harmony.rs` hears the whole recording and then reads every second from both sides. The
sections are the likeliest path through 72 pairs of home and mode, where each change has a
price. Each note's row says which section it belongs to, its key, the states it resembles
and the bass under it, in bytes that were empty before.

Eleven states' pieces, by chip and by bow, all with home on D, home and mode right:

| | while it sounds | all heard |
|---|---|---|
| seed 7 | 10 of 22 | 15 of 22 |
| seed 21 | 10 of 22 | 16 of 22 |

By chance it would be less than one. It finds 28 sections where there are 22, and 73 % of
the time the right one. On made-up chords a change of key is found within three seconds.
The bass is not the chord: a chord that does not stand on its root is not recognised.
Tried on pieces from here and on made-up chords, not checked against a real score.

## From memory

`recall.rs` plays from the rows alone. The same passages, the same four seeds, distance
from the recording:

| eight seconds of | from every look | from the rows |
|---|---|---|
| Chaconne, 0:24 | 0.47 | 0.49 |
| Chaconne, 0:40 | 0.29 | 0.32 |
| Mendelssohn, 0:04 | 0.37 | 0.39 |
| Mendelssohn, 0:30 | 0.50 | 0.52 |

Loudness is 1 dB off, pitch 8 to 44 cents; the large ones are leaps inside what was taken
for one note. A whole row is no smaller than the looks it replaces: 18 KB against 16 KB
for eight seconds. Playing needs eight of the 32 facets, which would be 4 KB.

A vibrato of 3 cents at 220 Hz comes back with less than half a cent of error. A rail
of semitone and 256th has steps of 0.4 cents everywhere; BF16 in Hz has steps of 8 there
and loses it.

"Softer", "more hesitant", "more longing" and "lingering" are decisions written down in
`Feeling`. Nobody measured that they mean this.

`performer.rs` takes the manner of one piece to another: vibrato, loudness through short
and long notes, where strokes arrive, range. Read back from the other piece it is the
same manner, and somebody who plays straight teaches no vibrato. Timing is not carried
over, because without a score nobody can say what is rubato.

## The rotor

Vibrato can move like the corner of a Wankel rotor, `sin x + e sin 3x`. Up to e = 1/9 it
turns twice a period, beyond that six times; φ⁻⁵ = 0.090 is the first golden power below.
It is a control and not a finding. Recordings cannot answer yet whether violinists move
like that: the lifter looks through a window of 85 ms, which leaves about a fifth of a
movement at 16.5 Hz. With e = 0.09 and 15 cents that is 0.3 cents.

The same window takes about an eighth off a vibrato of 5.5 Hz. The depths in the rows are
what was heard, not corrected for it.

## Angle and logarithm in eight bits each

Tried on 400 pitches over 1000 looks of 10 ms. Turning by an angle of eight bits is exact
only for the pitches that fit, one every 0.39 Hz. For the others the median error after
ten seconds is 96 degrees, as good as no phase at all. With a step and a sum of sixteen
bits it is 1.3 degrees, also when it is then read as eight. So eight bits are enough to
keep a phase and not enough to turn it.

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

Notation (MIDI, MusicXML) cannot be read yet; a recording can. Also open: PSID and RSID files, lifting arbitrary programs in the browser, double
stops, measured bridge admittance of a real instrument.

## Can the ripples lead the bow?

The first brief wanted the phase behind the two openings to come back to the hand. So far it
did not: the ear hears the string before the openings and moves only the finger, and the
pressure learns from a count of slips inside the model, which nobody can hear.

`ripple.rs` labels 200 ms of held tones by those slips and judges them only by what reaches a
listener behind the openings, eight tones, ten forces. The phase of partial 1 plus k minus
k+1 does not change with any delay. Remembered from another player, those phases alone tell a
clean tone from a broken one 90 times in 100; the loudness of the partials 88, both 92.

`circle_ear.rs` lets that memory move the pressure, on held tones begun too lightly, right and
too heavily, 168 takes a row, fresh seeds:

| who leads the pressure | too light | right | too heavy | over a fixed hand |
|---|---|---|---|---|
| nobody | 70 % | 99 % | 85 % | |
| slip counter | 93 | 94 | 67 | +0.3 ± 2.4 |
| ear at the string | 88 | 97 | 78 | +2.8 ± 1.8 |
| ear behind the openings | 86 | 96 | 81 | +2.8 ± 1.7 |
| the same, ripples scrambled | 79 | 94 | 78 | −1.2 ± 1.5 |

With ordered ripples the circle closes better than with scrambled ones, +4.0 ± 1.7. The
openings add nothing of their own: an ear at the string does as well. From a heavy start every
ear is worse than leaving the hand alone. The pieces do not use this yet.

## A string that rolls under the hair

The string of the model moves sideways only. A bow also twists a real one, and that shear runs
along it as a second wave, about five times as fast. `docs/experiments/rolling-string` adds it
to a copy of ndarray; nothing here uses it yet.

360 held tones, force, speed and place by chance. The last columns say how often the outcome,
clean or not, changes when the force differs by so little:

| string | clean | settles in | 10 % | 1 % | 0.1 % | 0.01 % |
|---|---|---|---|---|---|---|
| sideways only | 52 % | 159 ms | 21 | 14 | 5 | 1 |
| gives way, no second wave | 18 | 39 | 4 | 1 | 0 | 0 |
| rolls, quality 17 | 65 | 125 | 29 | 19 | 11 | 1 |
| rolls, quality 100 | 48 | 159 | 28 | 24 | 20 | 6 |

Across a smooth border each column would be a tenth of the one before. Here clean and rough are
interleaved down to a thousandth of the force, and the second wave makes that stronger. It is a
border that looks fractal over two or three decades, no proof of a fractal.

With the circle of the last section, held tones: a fixed hand 92 % instead of 85, the ear behind
the openings 94 instead of 88, still +4.2 ± 1.5 over scrambled ripples, but only +1.8 ± 1.3
over the fixed hand.

Tones that swell go the other way, 32 takes each: at the usual force 79 % instead of 89
(−10 ± 6), at 1.4 times that 58 instead of 83 (−25 ± 6), at twice that 53 instead of 41
(+12 ± 7). The hand's forces were measured on the old string and would have to be measured again.

**A hand that learns the rolling string.** It tries 84 ways to play a swelling tone, a force, how
that force follows the speed, and a place on the string, and keeps the best of eight tones each.
Then other players use what it learnt, at three loudnesses:

| string | tones | hand as it was | learnt | gain |
|---|---|---|---|---|
| sideways only | practised | 87 % clean | 95 % | +8 ± 2 |
| rolling | practised | 73 | 97 | +24 ± 3 |
| sideways only | between them | 87 | 95 | +7 ± 3 |
| rolling | between them | 74 | 99 | +25 ± 5 |

So the rough swells came from the hand. The rolling string wants about half as much force again,
and relatively more of it when the bow is slow. With both hands taught it is ahead by 2 ± 2 and
4 ± 2 points, which is not settled. These tones swell and have a vibrato; whole pieces were not tried.

**An electric violin.** A body that gives way a seventh as much, and a pickup at the bridge. Fast notes of
125 ms, eight players; clean means one slip a period while the bow is on the string:

| stroke | best force | sideways only | rolling |
|---|---|---|---|
| springing bow | 2.5 | 36 % | 47 % |
| the same, lighter | 1.8 | 3 | 30 |
| hard accent | 1.4 | 45 | 48 |
| the same, lighter | 1.0 | 18 | 42 |

The shear helps short bowed notes speak, most where there is too little force. Brightness of the
attack moves by less than 1 dB. Plucked notes hardly change (1.3 dB softer): without a bow on the
string nothing couples the two waves. Long tones on this instrument are bad on either string.

## The band

Piano, organ, flute and bowed strings under a tracker. `band.rs` plays one fixed page, 8 lines
of 13 824 steps, a byte each: silence, "goes on", or a key. Nothing is allocated while it plays,
and edits, stops and MIDI files are numbered deeds like everything else, so a take can be
rendered again to the bit.

An organ is many pipes on one key: 23 ranks on 15 stops, at pure intervals, the big ones late,
each a little out of tune and trembling, and the wind sags when many speak. The first version had
ten ranks of eight partials and sounded like a MIDI file. A pipe of 37 Hz with eight partials
ends at 300 Hz, and a big organ roars above that: the reeds (trumpet, 16′, 32′) have 32 partials
now. A second organ stands across the nave and is heard mostly by way of the walls. Seven first
echoes and then sixteen that feed each other make the room, in stereo, 0.8 s in a parlour and
7.2 s in a cathedral, where the walls also give more of everything below 130 Hz back. A measured
cathedral was not the model.

Loudness alone does nothing for long. In BWV 1047 the soloists get a celeste and a 1′ that
flutters, at about −21 dB, the orchestra everything, at about −6; before three of the entries the stops are
drawn one a beat. At the loudest places 2 to 4 % of the samples lean against the soft ceiling.

Two things are done by the ear. 16′ and its fifth, 10⅔′, make it hear a 32′: on A2 there is less
than 2 % of 27.5 Hz in the sound. And it names an instrument by its first moments. Each
player can give the whole note, its beginning, or what follows after about 80 ms, as Yamaha's
SY99 joined sampled beginnings to computed tones. The Prelude in C begins as a piano and goes on
as an organ with a flute.

On one thread here the organ alone runs at about 10 times real time, with three bowed strings at
about 2 to 3, as the circle's last act. Not measured on a phone. Piano, flute and pipes
are sums of partials made to sound plausible, not simulations and not fitted to instruments.

Concerts are MIDI files of Mutopia's public domain editions, put on the page by
`examples/bake.rs`: BWV 1047, 565, 1050, 1043 and 846, Beethoven's Fifth, Grieg's Mountain King,
Mozart's Rondo alla Turca. BWV 1047's first movement, the Toccata and Fugue, the Mountain King and the Prelude are whole, the others are beginnings, Chords are dealt to eight lines, so the thickest lose a tone.

The Toccata and Fugue has 143 bars and lasts eight and a half minutes. Its runs and triplets need 24 steps a
beat; the tracker shows every third. Stops and tempo change at 29 places (`score::TOCCATA`),
in BWV 1047 at 41 (`score::BRANDENBURG`), where solo and orchestra alternate in the score.
Bach left no stops, so both are readings and not sources. In BWV 1047 a tone that two parts begin
together is played once.

## Music theory as reasoning

`reason.rs` reads a score beat by beat: the chord that explains the tones best, the key as the
likeliest path (Temperley's profiles), the chord's function in it. A dominant wants its tonic, and
that is said before the next chord is looked at. From what then comes, and from the voices, follow
twelve kinds of moments, each with its reason in words and the tones that prove it. BWV 1047 goes F,
C, D minor, C, B♭, C minor, G minor, A minor and is home in bar 103, where all play one line.

Dominants get what they want in 21 to 71 % of the cases, the same wish after any other chord comes
true in 12 to 17 %. Mostly the chord simply stays open for a beat; "Deception" is said only when a
tonic or subdominant chord comes instead.

**Subject, predicate, object, frequency, confidence.** `belief.rs` gives every change of chord to
lance-graph's `arm-discovery`, which finds rules by counting. Learnt from seven concerts and tried on
the eighth, never heard: 22.6 % of 1166 next chords right, among 24, against 12.7 % for always the same
answer. Filling in the chord between two known ones: 28.7 % against 21.5 %. Her first beliefs were far
too sure: said 79 %, came 12 %, because three of three is no certainty and thirty repeats in one
piece are not thirty witnesses. Now a special belief is revised with the general one and a piece counts
as six witnesses at most, and what she says is near what comes (27 and 27, 37 and 34, but 42 and 25).
The two constants were chosen on the same eight pieces.

**Qualia.** In the archive of 219 states the musical words and the 17 axes agree: "deceptive" goes with
tension +0.38 and hunger for resolution +0.31, minor modes with grief +0.33, rising lines with arousal
+0.19, each p < 0.001 in a shuffle test. "Return" goes with no axis. Words and numbers have one
author, so this is consistency and not evidence about listeners. A moment gets the nearest state among
those whose words name its technique.

**Playing it.** The first version leaned into a resolution the more, the surer she was that it would
come, and one beat before. That was an error in the idea: she has the whole score and knows. Now
`insight::plan` sets out from every arrival and lays the way to it back to the last one of the same weight,
34 beats at most. It grows, drives on and gives way at the end. Before a deception time does not give way, so
nobody is warned. What was learnt from other pieces stands for the listener, who does not know the end: what
they do not see coming weighs more.

The plan is a curve ruler and not a row of beats. Tempo and loudness are smooth lines that run through the
beats ahead as well as those behind, where a filter that only looked back came late. The ruler is lifted
where the music breaks. Time that is taken is given back.

**The mind plans, the ear decides the nuance.** `insight::Ear` hears what comes out of the room and
compares it with what was planned for that same moment, at most 2.5 dB more or less. Correlation of planned
and heard loudness, first 30 s, without and with the ear:

| Brandenburg 2 | Mountain King | Brandenburg 5 | Beethoven 5 | Rondo | Two violins | Prelude in C |
|---|---|---|---|---|---|---|
| 0.34, 0.35 | 0.67, 0.76 | 0.71, 0.67 | 0.55, 0.67 | 0.87, 0.90 | 0.68, 0.81 | 0.86, 0.83 |

Better in five, worse in two. In the Toccata it is −0.50 and −0.46: there the stops are written down and
decide, and the plan may move the loudness by about 1 dB only. It can be switched off on the page
under "Why". Nobody has compared it with recordings of players.

## Less than F64

A bowed string drives 131 resonances 192 000 times a second in F64, two to a register in a browser. In
F32 four fit. Measured in node with the page's own WebAssembly, one thread:

| | F64 | F32 body |
|---|---|---|
| last act of the circle | 1.24 times real time | 2.33 |
| three bowed strings | 4.3 | 6.1 |
| organ alone (F32 already) | 28 | 28 |

A low resonance stands at the edge of stability, its coefficients close to −2 and 1, and F32 would lose
it there. Kept as the distance from that edge it is off by less than a cent. The sound differs from
F64 by 88 dB less than itself, over eight seconds; the same strokes lock and the same fail. Dead
resonances are set to zero, because numbers near the smallest there are had made a silent string many times
slower. The change is in ndarray since `4b56b64`. She learns as
well with it: over 32 made-up passages six passes bring her 33.2 % closer on slow and 21.3 % on fast
ones, with F64 33.1 and 21.7 %.

What else was considered for this loop, where each sample needs the one before:

| format | in this loop | where it does fit here |
|---|---|---|
| CodecBF16 (8 bits of mantissa) | 20 cents off at 270 Hz, error as loud as the sound | speeds of motion curves, in use |
| Codec9 (8 bits and a sign) | the same | its sign of "never touched" for what was not learnt |
| helix, bgz17 | compare places, do not step a resonance | nearest state, key or figure among many |
| ONNX, TFLite kernels | are for whole layers known in advance, not for a loop | if a block of samples is computed at once |
| power sums | the repositories' are exact statistics of groups | Σ cᵢ·zᵢⁿ over all resonances is the answer of the body: in use, see below |
| lance-graph-nsl | picks neighbours in graphs for training | nowhere here |

**The body in blocks.** In ndarray since `c7c92d9` the body takes 32 samples at once. Left alone, a resonance
answers with cᵢ·zᵢⁿ, so a block of answers is one product of a fixed matrix with what the resonances hold, and
12 rows are enough because none is above 7 kHz. What the bridge feels of pushes within the block is added
exactly, so this has nothing to do with how long a wave is on its way, as was thought here before. Against
samples in F64 the bridge is off by 113 dB less than the sound, the ears by 74.

| times real time | F32 body | in blocks |
|---|---|---|
| last act of the circle | 2.38, 2.31 | 3.32, 3.22 |
| three bowed strings | 5.99, 6.07 | 8.01, 8.29 |

Most of what is left is the string: friction, rosin and waves, where every sample needs the one before.

## Harp, electric guitars, choir

`company.rs`. Each is checked by a test: in tune, sounds as long as it should, falls silent.

- **Harp.** 47 strings, each a loop of delay, on one soundboard of six resonances. All feel the board, and
  none gets back more than a part of what it loses, so nothing can grow. Pluck the A at 220 Hz and the A above
  it rings, the B hardly. Because she plans from the outcome, a glissando can begin early and end on the
  arrival. The pedals stand in the key `reason.rs` hears.
- **Guitars.** Three lines, two guitars each, every one through its own valve amplifier: distortion
  makes sums and differences of what goes through it, so chords stay clean only if each tone has its own. The
  ear of the player holds a tone by how much the loudspeaker gives back. A first version sent the sound
  through the air into the string; it caught on the third and fourth partial and lost the melody.
- **Choir.** Three singers a line, sums of partials with exact pitch. How loud each partial is comes from
  `mouths.rs`, measured by the Ada session on nine generic voices of Kokoro 82M (Apache-2.0) for eleven sounds,
  made brighter as singing is. They sing syllables without a meaning; the consonant comes up to 90 ms before the beat
  and the vowel on it, which is possible because the page is known ahead. A mouth is three numbers, jaw, pursed
  and wide, the same with which a face elsewhere moves its lips (myth, `deploy/face/web/voice.js`).
- **Strings swing in two directions.** Harp and guitar strings are two loops each: against the board (loud, soon
  spent) and along it (soft, lasting 3.4 times as long on the harp), 0.25 Hz + 0.0008 f apart. Hence the quick
  fall, the afterglow and the slow beating, as Weinreich described it for the piano in 1977. Shares and delay of the
  two are a point on a sphere; the page lets it be turned, and shows where the string plucked last is by now. "Let
  them decide" leaves one direction with all the energy, drawn with the energies as odds. That is a classical string
  and a die, nothing quantum. The life times, the distance in pitch and how much is heard of each are set by
  hand, not measured on an instrument. The harp costs 2.5 times what it did.
- **What hands do to a guitar string.** `guitar.rs`, twelve ways: pick, hammer-on, slide, bend, palm mute, pinch,
  harmonic, whammy bar, tremolo, scrape, feedback, swell. None is a sound of its own. A pick or a fingertip moves the
  string at a place, so partials that stand still there get nothing; a finger that rests at a place takes
  from all that move under it, which leaves a harmonic on a node and a dull thud near the bridge; the other hand sets the
  length, at once, fret by fret, or smoothly. How strong, how long and where is set by hand, not measured.
- **A solo nobody wrote.** `solo.rs`: first the places where each bar lands, from the last one back, then a way between
  them, as daring as asked for. However wild a bar is, its last three notes walk to where the next begins.
- **The shear on a guitar: no.** The rolling string of `docs/experiments/rolling-string`, tuned like a guitar and sent
  through the same kind of amplifier, four takes each. Picked, the spectrum moves by 1.3 dB against 0.5 dB
  between takes, and distortion does not enlarge it. Scraped or bowed the difference (4.8 to 6.6 dB) is hardly more
  than that between takes (4.6 to 5.2). The bow was not well led there: one slip a period in at most 1 of 12 notes, so
  for a bowed guitar this settles little.
- **Something nobody wrote.** `impromptu::sing(seed, mood)` gives a piece of eight bars as sound (24 kHz, one
  channel, i16) and the lips of the first singer, `[ms, jaw, pursed, wide]`. It is composed from its end: a
  cadence, and before it only chords from which the next can be reached. Glad and awake choose mode, pace,
  height and movement. 120 pieces: all come home, 110 and more have a melody of their own.

In WebAssembly, one thread: the swan with strings 4.3 times real time, six guitars with organ 19, the choir 14.

**What was said is sung.** `voice.rs`: a voice is taken apart 200 times a second into pitch, mouth (a smooth curve of
levels) and share of breath, and lies there as a page. One curve over the whole sentence then leads the folds, found
from where it lands, while the mouth is read on at about half the speed. It knows no syllables. A beam reads
the page in blocks of 5 ms and allocates nothing for it. The mouth is found as in CheapTrick and periods are put
together as in WORLD (both by Morise, written anew here); pitch and breath are found in simpler ways of our own.
On one spoken sentence, against WORLD with the same curve: pitch 7 cents apart in the middle, levels below 8 kHz within
2 dB, near 10 kHz 3 dB louder. Put together unchanged it is 5.2 dB from the original, WORLD 4.4. The share of breath
is bent to what WORLD finds, by hand. The curve runs from where the voice begins to where
it ends: at first it took in the silence around, and in seven sentences of Ada's blend the last tone was heard for 0.13 s
at most; now it is 0.6 to 1.2 s. Nine times as fast as it sounds (native). All of the speech has to be there first.

**An ear, and others who hum.** The first songs sounded like somebody in a bathroom, and measured so: in seven
sentences 22 of 52 tones began in the middle of a vowel. Now a tone begins where the mouth opens, near an even pulse
(0.5 to 1.1 s apart), or where the voice is weakest: 6 of 40. While it sings, an ear hears the last 40 ms of
what came out and mends it: tones that stand are 22 cents off in the middle instead of 38, with the vibrato in
both, which now comes late. Every second tone is in its chord; the others go one step into the next. Four
voices of the choir may hum the chords, tuned pure, moving with the voice; before home one of them holds a tone
over and lets it down. The pulse is that of somebody who sings alone and is followed, no metronome. At first the rules left
hardly a choice: of 200 numbers a question got 7 songs, one of them 134 times, and a single word always the same (the
Ada session noticed). Now it may begin away from home, come back by the fourth step, and likes another way each time: 74
songs for the question, about 30 for a word or a short sentence, the commonest 26 times at most.

**What is felt, as a progression, and back.** Until here a melody came from a number and a mood. `resonance.rs` has a word of 64
bits with the three sides of lance-graph's `ResonanceDto`, It, I and Thou, five axes each (those both spaces of qualia
share), -7 to 7 and a place for "not known". A song goes from what is there through who sings to who is sung to, and each
side chooses the chords of its part. Twenty chords are measured by what they are made of: how bright their tones lie on
the circle of fifths and whether the third is major, how many want to go home and how near they are to it, on which side of home
the root is, how plainly the chord says what it is. No chord was given a mood by hand, but the weights were. Glad and near gives
I IV, sad and near i iv, torn vii° iii.

The same table read backwards says what one would have to feel to make these chords. In songs with seven chords the word that was
put in is the nearest of eleven in 86 % (chance: 9), where the three sides feel different things; in a song of
three chords in 60 %. Rank correlation in songs as they are sung, from their tones alone: 0.6 to 0.8 for valence, tension, warmth
and clarity; arousal 0.15 to 0.85, as there is one pace for the whole song. That the table agrees with itself says nothing about
what listeners feel. Pieces it never saw: Beethoven's Fifth goes from valence -2 over 1 to 4, the Toccata in D minor -2, -1, 0, the second
Brandenburg 3, 2, 1, Tallis is the calmest. What is heard is called heard, and not felt.

Who is near and calm sings softly: more air, 5 dB an octave less above 600 Hz, slower, not so loud.

**Who longs to be home, comes there later.** `longing(felt, longs, ..)`, 0 to 1: from 0.3 on the chord before home is one that
pulls (V, its suspension or vii°), the two places before home last up to 45 % longer, the tone that is held over is let down
later than the voice moves on, unless the two would rub, and from 0.6 on, with at least five chords, the song comes to V, goes to vi or ♭VI
instead of home and has to set out again. It always arrives.

**Hearing music.** `hearing.rs` takes a recording. Strongest partials of a look of 0.34 s, ten times a second, on twelve tones, with the
tuning found from all of them; what twenty chords above twelve homes would sound like with their fifth and third overtones; the
likeliest path through both (Viterbi), where another home is dear, and not to end at home is dear. Beginnings of tones by what is louder
than 60 ms before in its twelve strongest places. Measured with `examples/ears.rs`: 28 songs with random feelings and known
chords, different ones from those the weights were found with, one player each, every 0.4 s, right if all three tones are:

| | dry | hall, 50 % |
|---|---|---|
| organ | 98 % | 96 % |
| choir | 97 % | 92 % |
| piano | 93 % | 93 % |
| harp | 83 % | 84 % |
| strings | 62 % | 50 % |
| guitars | 41 % | 48 % |
| flute | 26 % | 26 % |

Strings and guitars do not have all lines, and the flute has only the melody: nobody can know its chords. Home was right in 68 and 64 %
(chance: 8), less than the chords, as these songs wander far. Of her own voice with the others humming 91 and 93 % of the chords are heard
again; of her voice alone nothing of use. So one line alone is told from chords (right for 55 of 56 recordings), and then only its
home (right for half of the flute songs) and how awake it is are said, and the other axes stay "not known". A long hall makes fast music sound slower: at 3.7 tones
a second arousal is heard as 1.3 in the dry and as 0.1 in the hall, and should be 3. The first yardstick was wrong: `reason::think` guesses from a page, and
in Bach's prelude in C the ear was nearer to what the book says than the page reader.

**A human as a tube: tried, not in use.** 44 slices of an airway measured by MRI (Story 2008, one man, five vowels)
over two masses that air sets swinging (after Steinecke and Herzel 1995). For i, e and a the first resonance is
within 110 Hz of his own voice and the second within 230 Hz; "u" is far off. Tension alone gives 86 to 215 Hz. No consonants,
no nose. FMA names the parts of a body and has no sizes.

**Singing voice conversion** (so-vits-svc, RVC) turns one recorded singer into another. It needs somebody who sings
first, and here nobody does. What it has in common with this choir: a source with the exact pitch goes in
before the mouth. The code is AGPL, and none of it is here.

**FARGAN as the singer's voice: tried, not in use.** Codec2-mod-neural's FARGAN takes an all-pole mouth of order
ten, which is five resonances, and so is ours. Fed with held vowels made that way, "o" and "u" were at best 70 to
85 % periodic, "a" 60, "e" and "i" noise. It was not checked with real speech, so the fault may lie in how the
mouth was made. Whole periods at 16 kHz are up to 25 cents off near 440 Hz; playing back a little faster or
slower would mend that.

## Ending together with somebody who has no score

Not built yet, measured. 8,445 folk songs (Essen collection, by way of music21; the files are for
non-commercial use and not in this repository) have their phrases marked. At every note, knowing only
what came before, she says whether the next one ends a phrase, which it is and when. Trained on 2,500 songs, tried
on 700 others and on 700 from regions she never heard:

| | other songs | other regions | by luck |
|---|---|---|---|
| the very last note: end, tone and moment all right | 28 % | 27 % | 6 to 7 % |
| tone of an end she found | 75 % | 72 % | |
| moment of an end she found | 70 % | 79 % | |
| tone and moment where the melody has been heard before | 93, 97 % | 93, 96 % | |

One in three of the ends she calls is one. So she may lean towards an end, but must be able to go on when the
singer does. On the band's own eight pieces it could not be measured: eight endings are too few.

