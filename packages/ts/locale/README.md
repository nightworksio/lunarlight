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
```

- `Tag` reads a tag as RFC 5646 (BCP 47) defines it, writes it in the case the
  RFC recommends, gives its canonical form and asks the IANA registry whether
  its subtags exist.
- `lookup` chooses one tag for a list of `Range`s and `filter` all that match
  (RFC 4647). `fallbacks` is where to look for a text that may not be
  translated.
- `AcceptLanguage` reads the header, which a stranger wrote: what cannot be
  read is passed over, and so is everything after its first 32 entries.
- `Spelling` reads a language as another system writes it and writes a tag
  back the same way: `Spelling.POSIX` (`sr_RS@latin`), `Spelling.ANDROID`
  (`pt-rBR`, `b+sr+Latn`) and `Spelling.UNDERSCORED` (`zh_Hant_TW`). A part
  that cannot be said on both sides is refused rather than left out.

A `TagError` has the `kind` it has in every language: `too_long` (over 128
bytes of UTF-8, as the Rust crate counts them), `malformed`, `repeated`,
`unregistered` or `unspellable`, and the `subtag` it is about. For
`unspellable` that is the part a spelling cannot say, which the Rust crate
calls `part`: `euro` of `de_DE@euro`.

The registry is the two files of `crates/lunarlight-locale/data/`, built into
the package, and a test holds the copy to them. IANA releases the registry
under CC0 1.0.

Where the Rust crate turns a `TagError` into a `Problem` behind its `problem`
feature, this package leaves that to the caller, so that it depends on no other
package.
