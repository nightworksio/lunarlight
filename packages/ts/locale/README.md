# @nightworksio/lunarlight-locale

Language tags, and the best match between the languages someone asked for and
the ones there are. It answers as the Rust crate `lunarlight-locale` does, and
the shared vectors in `vectors/locale` hold both to that. It runs in Node, in a
browser and in a Cloudflare Worker.

```ts
import { AcceptLanguage, Spelling, Tag } from '@nightworksio/lunarlight-locale';

const available = ['en', 'nl'].map((tag) => Tag.parse(tag));
AcceptLanguage.read(request.headers.get('accept-language') ?? '').lookup(available)?.text; // 'nl'

Tag.parse('ZH-hant-tw').text; // 'zh-Hant-TW'
Tag.parse('iw').canonical().text; // 'he'
Tag.parse('en-UK').validate(); // throws a TagError of kind 'unregistered'
Spelling.POSIX.read('pt_BR.UTF-8').text; // 'pt-BR'
Tag.parse('zh-TW').maximize().text; // 'zh-Hant-TW'
Tag.parse('zh-Hant').minimize().text; // 'zh-TW'
```

- `Tag` reads a tag as RFC 5646 (BCP 47) defines it, writes it in the case the
  RFC recommends, gives its canonical form and asks the IANA registry whether
  its subtags exist.
- `lookup` chooses one tag for a list of `Range`s and `filter` all that match
  (RFC 4647). `fallbacks` is where to look for a text that may not be
  translated, and `shortened` the texts a lookup tries for one range, as
  they are written.
- `AcceptLanguage` reads the header, which a stranger wrote: what cannot be
  read is passed over, and so is everything after its first 32 entries.
- `Spelling` reads a language as another system writes it and writes a tag
  back the same way: `Spelling.POSIX` (`sr_RS@latin`), `Spelling.ANDROID`
  (`pt-rBR`, `b+sr+Latn`), `Spelling.UNDERSCORED` (`zh_Hant_TW`) and
  `Spelling.BCP47` (`zh-Hant-TW`). A part that cannot be said on both sides
  is refused rather than left out. `Spelling.readAny` reads a name in
  whichever of them wrote it, and answers the tag and that system.
- `Tag.maximize` adds the script and region a tag leaves out, as CLDR finds
  them likely, and `Tag.minimize` takes away what it would add, keeping the
  region rather than the script where either would do (UTS #35, Likely
  Subtags). Both first make the tag canonical as CLDR's aliases say: `iw` is
  `he`, `sh` is `sr-Latn`.

- `Tag.addressing` is the words a language addresses its reader with,
  formally and informally, as German `Sie` and `du`: or `'one_way'`, as for
  English, or `'unknown'` where no list is held. Its `marks(text)` finds
  them in a text, each with whether it is ambiguous, its `start` and `end`
  in bytes of UTF-8 as every implementation counts them, and its `index`
  and `length` in the string.

Bytes, as a header, an environment variable or a file name hands them over,
are read by `Tag.fromBytes`, `Range.fromBytes`, `Spelling.readBytes`,
`Spelling.readAnyBytes` and `AcceptLanguage.readBytes`.

More than 128 bytes are refused before any of them is decoded, and bytes that
are not UTF-8 are a `not_utf8` refusal; a header passes over an entry that is
not UTF-8, and counts it towards the entries it reads.

A `TagError` has the `kind` it has in every language: `too_long` (over 128
bytes of UTF-8, as the Rust crate counts them), `not_utf8`, `malformed`,
`repeated`, `unregistered`, `unspellable` or `no_likely_subtags`, and the
`subtag` it is about.

For `unspellable` that is the part a spelling cannot say, which the Rust
crate calls `part`: `euro` of `de_DE@euro`. For `no_likely_subtags` it is the
language CLDR knows nothing of, which the Rust crate calls `language`.

The data is the six files of `crates/lunarlight-locale/data/`, built into
the package, and a test holds the copy to them: the IANA registry, which
IANA releases under CC0 1.0, CLDR's likely subtags, aliases and names,
which Unicode releases under the Unicode License v3, and the words of
address.

What a word is made of, and a capital's small letter, are two tables of
`crates/lunarlight-unicode/data/`, at its one version of Unicode. Its
generator writes the copy of them here, which a test holds to the files,
so a word is found alike in every runtime.

Where the Rust crate turns a `TagError` into a `Problem` behind its `problem`
feature, this package leaves that to the caller, so that it depends on no other
package.
