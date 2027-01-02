# A choir from a table of mouths

`crates/strada/src/mouths.rs` says for nine voices and eleven sounds how loud a partial is at each
frequency, and what the lips do. `sing.py` makes a choir of twelve from that alone, to show that it is
enough. It composes eight bars from a seed: three voices hold the chords, the first is free over them.

- A singer is a sum of partials, so each is on its pitch at any height. The middle of the held notes
  of the first voice is within 7 cents of the score in two pieces, vibrato averaged.
- Going from one sound to the next takes 22 ms, for the sound and for the lips with the same shares.
- A consonant begins 90 ms before the beat, so the vowel is on it.
- The lips of the first voice on a face made of photographs: how dark the mouth is in the picture
  goes with the jaw of the track at r = 0.90 and 0.91 in two pieces, about 60 ms ahead of the sound.

Artistic choices, not measured: 5 dB an octave above 500 Hz, the hump at 2900 Hz, vibrato, the room, and the
lips of the sung e and i, which are less wide than in speech because that showed clenched teeth.

The voices are Kokoro 82M (hexgrad, Apache-2.0): af_heart, af_bella, af_sarah, af_kore, am_puck,
am_fenrir, am_michael, am_onyx, bm_george. Nothing of the model is here, only levels measured on it.
