# nightworksio/lunarlight-shown

Text from elsewhere, written so that a terminal or a log shows what it is.
It writes the same text the same way as the Rust crate `lunarlight-shown`,
and the shared vectors in `vectors/shown` hold both to that. PHP 8.4, and
no other package.

```php
use Lunarlight\Shown\Shown;

echo Shown::value("invoice\u{202e}fdp.exe\n"), "\n"; // invoice\u{202e}fdp.exe\n
echo Shown::lines("first\r\nsecond\u{200b}"), "\n";  // first, then second\u{200b}
```

A tool prints names and output it did not write: a directory of a
repository it scanned, a branch, what a command answered. Printed as they
came, a line break in one starts a line that reads as the tool's own, an
escape sequence moves the cursor or clears the screen, and a right-to-left
override shows a name backwards, so that it reads as another than it is.

- `Shown::value` writes one value, such as a name or a path, with every
  control character, line breaks included, and every character that shows
  as nothing (bidirectional controls, zero-width and tag characters, the
  line and paragraph separators) as its escape, as Rust's
  `char::escape_default` writes it.
- `Shown::lines` keeps the text's own line breaks, writing each as `\n`,
  and escapes everything else in each line as `Shown::value` does.
- `Shown::FORMAT` is the one list of the format characters of Unicode,
  as the body of a PCRE character class, and `Shown::LINE_SEPARATORS` the
  two that end a line without being a line feed. `Shown::isFormat` and
  `Shown::isInvisible` ask them of one character. A component that drops
  these characters rather than escaping them, as a CI's log does, reads
  the same list, so that what one shows as an escape no other lets through.

Nothing here prints: each returns the text, and the caller writes it where
it is read. A piece of the text that is not UTF-8 is written as U+FFFD. A
message that refuses something and quotes it, such as a name there is not,
quotes it with `Lunarlight\Bytes\Text::debugQuoted` instead: Rust's `{:?}`,
quoted, by other rules.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
