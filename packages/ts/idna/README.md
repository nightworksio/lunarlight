# @nightworksio/lunarlight-idna

A domain name in any script as IDNA reads it, as the Rust crate
`lunarlight-idna` reads it, over the tables it reads, at Unicode 17.0.0.

```ts
import { STRICT, aLabel, keptAsAscii, toAscii, uLabel } from '@nightworksio/lunarlight-idna';

toAscii('Bücher.example'); // 'xn--bcher-kva.example'
toAscii('ＥＸＡＭＰＬＥ。com'); // 'example.com'
toAscii('a_b', STRICT); // throws an IdnaError whose kind is 'std3'
keptAsAscii('xn--a.example'); // false: it writes a character no name holds
uLabel(Array.from('bücher', (each) => Number(each.codePointAt(0)))); // true
aLabel('xn--abc-'); // undefined: it writes ASCII alone
```

- `toAscii(name, options)` and `toUnicode(name, options)` read a name a
  person typed as UTS #46 does: mapped, in Normalization Form C, each label
  checked, and written in ASCII or in Unicode. `OPTIONS` are those a
  browser reads a URL's host with, and `STRICT` adds the rules of hyphens,
  of STD3's characters and of DNS's lengths.
- An `IdnaError` names the first rule a label breaks by its `kind`, as the
  crate's `Error` does.
- `uLabel(label)` is whether code points are a U-label as RFC 5891 takes
  one: PVALID or taken by its rule, in Normalization Form C, no mark first
  and no hyphen at an edge or in the third and fourth places.
- `aLabel(label)` is the U-label an `xn--` label writes, where it writes
  one and is written back the same.
- `bidiDomain(labels)` is whether a name meets RFC 5893: where a label is
  written right to left, each label meets the Bidi rule.
- `keptAsAscii(name)` is whether UTS #46 gives a host name of ASCII back as
  it is written. `secret` reads a host on a list by it.
- `UNICODE` is the version every table is read at.

The tables are the files of the Rust crate `lunarlight-unicode`,
`data/idna.txt` and `data/uts46.txt`, whole, which this package reads from
`@nightworksio/lunarlight-unicode`, each set by its `Runs`.

Punycode and the grammar of a host's name in ASCII are `shared`'. This
package answers every vector of `vectors/idna/`, those of the grammar and of
Punycode through it, and `url` answers the hosts of `vectors/url/wpt/host/`
through `toAscii`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
