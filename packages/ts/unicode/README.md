# @nightworksio/lunarlight-unicode

What Unicode says of a character, at Unicode 17.0.0, from the tables of
the Rust crate `lunarlight-unicode`, whose twin it is.

```ts
import {
    clusters,
    columns,
    isAlphabetic,
    isMark,
    smallLetter,
} from '@nightworksio/lunarlight-unicode';

isAlphabetic(0xe9) && !isAlphabetic(0x301); // true
isMark(0x301); // true
[...clusters('e\u0301🇳🇱')]; // ['e\u0301', '🇳🇱']
columns('e\u0301名'); // 3
smallLetter(0xc9); // 0xe9
```

An engine's own `\p{…}`, `Intl.Segmenter` and `toLowerCase` answer by the
Unicode its runtime was built with. Another runtime, and the crate, can
answer otherwise. A package whose answer has to be the crate's asks these.

- `isAlphabetic`, `isLowercase`, `isNumeric`, `isAlphanumeric`: the
  classes a word is read by, each asked of a code point.
- `isMark`: whether a character is a combining mark.
- `isWordCharacter` and `smallLetter`: what a word is made of, where a
  text is looked through for whole words, and a capital's small letter.
- `ends`, `clusters`, `count` and `endOf`: where each extended grapheme
  cluster of a text ends, as UAX #29 says, in UTF-16 code units.
- `columns`: how many columns of a terminal a text takes.
- `Runs` and `Kinds`: a table's sets read as the crate reads them, which
  `idna` reads its own tables with, and `after`, the one search of runs
  in order that finds the one holding a code point.
- `UNICODE`: the version every table is read at.

Each table is an export of its own (`ALPHABETIC`, `GRAPHEMES`, `IDNA`,
`UTS46` and the others), so a bundle carries those its readers ask alone.
They are the files of `crates/lunarlight-unicode/data`, whose
`regenerate.py` writes the copies, and a test holds each to its file.
`grapheme-break-test.txt`, every test Unicode publishes of the cluster
rules, is run as a test here too.

It answers the vectors of `vectors/unicode/`: the ends of the clusters,
in bytes of UTF-8, and the columns of a text.

The packages that read through it are `codegen`, `idna`, `lines`,
`locale`, `messageformat`, `prose`, `secret` and `shown`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
