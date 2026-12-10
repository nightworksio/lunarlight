# nightworksio/lunarlight-bytes

The byte and text helpers the Lunarlight packages share. It is internal:
Composer installs it because another Lunarlight package requires it, and
nothing in it is an API to rely on. PHP 8.4, and no other package.

- `Utf8` says whether bytes are UTF-8, writes each piece that is not as
  U+FFFD, and reads the code point of a character.
- `Pcre` replaces and splits by a pattern, and throws `PcreFailed` where
  PCRE gives up: PHP answers `null` or `false` there, which reads as a text
  in which nothing was found.
- `Extension` says whether ext-lunarlight is loaded and built a component
  at the version of the packages, which is the one check by which a package
  hands its work to it.
- `Bounds` refuses a bound a reader's `Limits` is given that is negative,
  as Rust's `usize` holds none, with the one message every `Limits` gives.
- `Form` reads the fields of a form body in the order they were sent, with
  each name as often as it was sent.
- `Text` takes the white space of Unicode from around a text, splits a text
  into its words, cuts one in two at a separator, and quotes one as Rust's
  `{:?}` writes a string, which is how the engines quote a text in a message.
  A value written for a log or a terminal is `Lunarlight\Shown\Shown::value`,
  Rust's `escape_default`, unquoted and by other rules.

A package takes a helper from here when a second package needs the same one,
so that the two cannot come to answer differently.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
