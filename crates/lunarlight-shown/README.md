# lunarlight-shown

Layer 0, base: text from elsewhere, written so that a terminal or a log
shows what it is.

A tool prints names and output it did not write: a directory of a
repository it scanned, a branch, what a command answered. Printed as they
came, a line break in one starts a line that reads as the tool's own, an
escape sequence moves the cursor or clears the screen, and a
right-to-left override shows a name backwards, so that it reads as
another than it is.

Every tool that prints such text needs the same small rule, and each
that writes it for itself leaves out a different character. It is
written here once, where any layer can use it:

- `Shown`: one value, such as a name or a path, with every control
  character and every character that shows as nothing written as its
  escape, and a backslash as two, so that no text reads as an escape.
- `ShownLines`: text of several lines, such as the output of a
  command, that keeps its own line breaks and nothing else, each line
  written as `Shown` writes a value.
- `ShownBytes`: bytes that should be text and need not be, as a file's
  name is, each byte that is no text written as `\xff` is.
- `shown_within` and `wrapped`: a value cut to a number of columns
  with an ellipsis, and text of several lines wrapped to one, each in
  bytes and escaped as the others are. `Cut` cuts one in the middle,
  or with another mark, and `wrapped_whole` leaves a word wider than a
  line whole. `lunarlight-unicode`'s
  `columns` is how many a text takes, for
  a table lined up.
- `is_format` and `is_invisible`: the one list of the characters
  that show as nothing, the format characters of Unicode alone and with
  the two that end a line and the blanks that are no format characters,
  for a component that drops them or escapes them otherwise, as a CI's
  log drops them.
- `is_default_ignorable`: Unicode's own list of what a reader may pass
  over, every variation selector among them, for a caller that refuses
  such a character in a name. Nothing here escapes by it, as a selector
  is ordinary in an emoji.

Nothing here prints: each is a `Display` or a text, and the caller writes
it where it is read. Where a line ends is the rule of `lunarlight-lines`,
so every component counts the same lines.

The answers are in `vectors/shown/`, for every implementation that reads
them.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
