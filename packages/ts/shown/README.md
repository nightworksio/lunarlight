# @nightworksio/lunarlight-shown

Text from elsewhere, written so that a terminal or a log shows what it is. It
writes the same text the same way as the Rust crate `lunarlight-shown`, and
the shared vectors in `vectors/shown` hold both to that. It runs in Node, in a
browser and in a Cloudflare Worker.

```ts
import {
    shown,
    shownBytes,
    shownLines,
    shownWithin,
    wrapped,
} from '@nightworksio/lunarlight-shown';

shown('invoice‮fdp.exe\n'); // 'invoice\\u{202e}fdp.exe\\n'
shownLines('first\r\nsecond​'); // 'first\nsecond\\u{200b}'
shownBytes(Uint8Array.of(0x61, 0xff)); // 'a\\xff'
shownWithin('feature/login', 9); // 'feature/…'
wrapped('one two three', 8); // ['one two', 'three']
```

A tool prints names and output it did not write: a directory of a repository
it scanned, a branch, what a command answered. Printed as they came, a line
break in one starts a line that reads as the tool's own, an escape sequence
moves the cursor or clears the screen, and a right-to-left override shows a
name backwards, so that it reads as another than it is.

- `shown` writes one value, such as a name or a path, with every control
  character, line breaks included, and every character that shows as nothing
  (bidirectional controls, zero-width and tag characters, the line and
  paragraph separators, variation selectors but `U+FE0F` and fillers) as its
  escape, as Rust's `char::escape_default` writes it, and a backslash as two,
  so that no text reads as an escape.
- `shownLines` keeps the text's own line breaks, writing each as `\n`, and
  escapes everything else in each line as `shown` does.
- `shownBytes` writes bytes that should be text and need not be, as a file's
  name is, with each byte that is no text as `\xff` is.
- `shownWithin` cuts a value, text or bytes, to a number of columns with `…`,
  and `wrapped` breaks text of several lines into lines of a width, at a space
  where it can. Both escape first and count what the terminal is sent, and
  break no grapheme cluster or escape but one wider than a line. `columns` is
  how many columns a text takes, for a table lined up. With `{ middle: true }`
  `shownWithin` keeps the start and the end, with `{ mark: '...' }` it marks the
  cut so, and with `{ whole: true }` `wrapped` leaves a word wider than a line
  whole. The columns and the
  clusters are `@nightworksio/lunarlight-unicode`'s, by the Rust crate's
  tables, never the runtime's `Intl.Segmenter`.
- `isFormat` says whether a character is one of the format characters of
  Unicode, and `isInvisible` whether it is one of them, one of the two
  separators that end a line without being a line feed, or a blank that is
  no format character, such as a variation selector or a Hangul filler. A component that
  drops these characters rather than escaping them, as a CI's log does, asks
  the same list, so that what one shows as an escape no other lets through.
- `isDefaultIgnorable` says whether Unicode lets a reader pass over a
  character (`Default_Ignorable_Code_Point`), for a caller that refuses one
  in a name. Nothing here escapes by it: a variation selector is among them,
  and is ordinary in an emoji.

Nothing here prints: each returns the text, and the caller writes it where it
is read. A message that refuses something and quotes it, such as a name there
is not, quotes it with `debugQuoted` of `@nightworksio/lunarlight-shared`
instead: Rust's `{:?}`, quoted, by other rules. It depends on no other package.
