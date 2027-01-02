# @nightworksio/lunarlight-lines

Where a byte offset is in a text, as a line and a column, and back; text
read from bytes, with the bytes each part came from; and how long a text
is, as a limit counts it.

Every reader that says where a text is wrong, an editor's protocol and a
store's field limit count these, and each counts them a little
differently. This package answers as the Rust crate `lunarlight-lines`
does, and the shared vectors in `vectors/lines` hold both to that. Nothing
of Node's, and of the other packages only `shared`: it runs in a Worker as it
does in Node.

```ts
import { Lines, Position } from '@nightworksio/lunarlight-lines';

const lines = new Lines(source);
const { line, column } = lines.position(offset, 'utf16');
const back = lines.offset(new Position(line, column), 'utf16');
```

- `Lines` indexes a text once. `position` turns a byte offset of its
  UTF-8 into a line and a column, `offset` turns them back, `line(n)`
  is a line's bytes with and without its line end, and `lineOf` is the
  line an offset is on. `split` and `lineOf` answer without an index, for
  a text asked about once, and `linesIn` walks the lines of bytes a
  reader holds already, without encoding its text again.
- Lines and columns count from 1. A column counts `byte`s, `char`s (code
  points) or `utf16` code units, as the caller asks: the Language Server
  Protocol and JavaScript count the last.
- `\n` and `\r\n` end a line. A lone `\r` ends one too where the line
  ends are `all`, as editors count, and is part of its line where they
  are `newline`, as compilers and git count.
- `firstEnd` is the line end a text's first line ends in, `lf`, `crlf` or
  `cr`, or nothing for a text of one line: the one a line added to the
  text is written with, whatever its later lines end in. `LINE_ENDS` is
  each line end itself.
- `without` is a text with ranges of its bytes taken out, as an editor
  takes lines out of a file: where what is taken reaches the end of a text
  whose last line has no line end, the line end before it goes too.
- An offset past the end, one inside a character for a column in
  characters or UTF-16, and a line or a column the text does not have are
  each a `LinesError` of its kind.

```ts
import { Decoding } from '@nightworksio/lunarlight-lines';

const decoded = new Decoding(1 << 20).startingWith('<').windows1252().decode(bytes);
const sent = decoded.sourceLength(start, end);
```

- `Decoding` reads bytes as UTF-8 without its byte order mark; as UTF-16
  in the byte order its mark says, where `utf16()` asks, or without a mark
  where the format starts with the one ASCII character `startingWith`
  names; and, where `windows1252()` asks, bytes that are not UTF-8 as
  Windows-1252, as WHATWG reads it. Its bound counts the bytes before
  they are decoded.
- Nothing is replaced: a byte that is not UTF-8, a lone surrogate and half
  a code unit are each a `DecodeError` that names the byte and its `Place`.
- `windows1252(byte)` is the character one byte is in Windows-1252. A
  number that is no whole number from 0 to 255 is a `DecodeError` of the
  kind `not_a_byte`.
- `Decoded` says the bytes each part of the text was read from, and its
  `toString()` names the encoding and the length, never the text.

```ts
import { fits, measured } from '@nightworksio/lunarlight-lines';

measured('é', 'graphemes'); // 1
fits(name, 'utf16', 255);
```

- A length is counted in `bytes` of UTF-8, `utf16` code units, `chars`
  (code points) or `graphemes`, Unicode's extended grapheme clusters,
  which `@nightworksio/lunarlight-unicode` finds by the tables of the
  Rust crate `lunarlight-unicode`, never by the runtime's
  `Intl.Segmenter`. `fits` stops counting once a text is past
  the limit. A half of a character, which a string may hold and UTF-8
  cannot, counts as the U+FFFD that UTF-8 holds in its place.
- `shortened` holds a text to a limit, cut between graphemes with the
  ellipsis it is given counted in the limit, or `undefined` where not one
  grapheme fits beside the ellipsis.
- `Limits` and `Refusal`, the bounds a reader works within and the error
  it refuses with at a place, are the shared package's, re-exported.

This package is TypeScript alone: a text is indexed or measured once for
each field, which a call into the wasm module would cost more than.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
