# A string that rolls under the hair

`ndarray.patch` applies to ndarray `b4e98a9` and gives the bowed string a second, rolling wave.
With a speed of zero the output is the old one to the bit. It also adds a pickup at the bridge.
`fractal.rs`, `swell.rs`, `learn.rs` (ten minutes), `electric.rs` and `guitar.rs` are examples for `crates/strada`; they need the patched ndarray:

```toml
[patch."https://github.com/AdaWorldAPI/ndarray"]
ndarray = { path = "../ndarray" }
```

The wave runs 5.2 times as fast as the sideways one (J. O. Smith, CCRMA) and has a quality of
17, measured on a bass string by Bavu, Smith and Wolfe (arXiv physics/0505059). Its
resistance, 2.6 times the sideways one, follows for a string of one even material; that is a
calculation, not a measurement, and a wound string will differ.
