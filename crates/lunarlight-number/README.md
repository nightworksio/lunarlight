# lunarlight-number

Layer 0, base: a double cut to a whole number, and a whole number's
nearest double, each exactly and without a cast.

A cast with `as` between a double and an `i64` saturates, rounds or
wraps and does not say which, and the pedantic lints the workspace holds
every crate to refuse one. What a crate wants instead is one of two
answers, and both are worked out here from the bits of a double, so each
is the same on every target:

- `whole`: a double without what follows its point, and none where it
  is no number or is past what an `i64` holds.
- `double`: the double nearest a whole number, which is the number
  itself up to two to the fifty-third.

```rust
use lunarlight_number::{double, whole};

assert_eq!(whole(-2.75), Some(-2));
assert_eq!(whole(1e19), None);
assert_eq!(whole(f64::NAN), None);
assert_eq!(double(-4_294_967_297), -4_294_967_297.0);
assert_eq!(double(9_007_199_254_740_993), 9_007_199_254_740_992.0);
```

`promql` counts lengths of time, moments, `topk`'s number and the bits
of its operators with them, and `exposition` writes a whole sample as a
double. A crate that only wants a double cut to an `i64` takes this one
and nothing of a format.

No dependencies, and no vectors: every other language has numbers of
its own, and no twin carries these.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
