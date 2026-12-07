# @nightworksio/lunarlight-shown

Text from elsewhere, written so that a terminal or a log shows what it is. It
writes the same text the same way as the Rust crate `lunarlight-shown`, and
the shared vectors in `vectors/shown` hold both to that. It runs in Node, in a
browser and in a Cloudflare Worker.

```ts
import { shown, shownLines } from '@nightworksio/lunarlight-shown';

shown('invoice‮fdp.exe\n'); // 'invoice\\u{202e}fdp.exe\\n'
shownLines('first\r\nsecond​'); // 'first\nsecond\\u{200b}'
```

A tool prints names and output it did not write: a directory of a repository
it scanned, a branch, what a command answered. Printed as they came, a line
break in one starts a line that reads as the tool's own, an escape sequence
moves the cursor or clears the screen, and a right-to-left override shows a
name backwards, so that it reads as another than it is.

- `shown` writes one value, such as a name or a path, with every control
  character, line breaks included, and every character that shows as nothing
  (bidirectional controls, zero-width and tag characters, the line and
  paragraph separators) as its escape, as Rust's `char::escape_default`
  writes it.
- `shownLines` keeps the text's own line breaks, writing each as `\n`, and
  escapes everything else in each line as `shown` does.
- `isFormat` says whether a character is one of the format characters of
  Unicode, and `isInvisible` whether it is one of them or one of the two
  separators that end a line without being a line feed. A component that
  drops these characters rather than escaping them, as a CI's log does, asks
  the same list, so that what one shows as an escape no other lets through.

Nothing here prints: each returns the text, and the caller writes it where it
is read. A message that refuses something and quotes it, such as a name there
is not, quotes it with `debugQuoted` of `@nightworksio/lunarlight-bytes`
instead: Rust's `{:?}`, quoted, by other rules. It depends on no other package.
