# @nightworksio/lunarlight-idna

What a label of a domain name may hold, as the Rust crate `lunarlight-idna`
reads it, over the tables it reads, at Unicode 17.0.0.

```ts
import { aLabel, bidiDomain, keptAsAscii, uLabel } from '@nightworksio/lunarlight-idna';

keptAsAscii('xn--bcher-kva.example'); // true
keptAsAscii('xn--a.example'); // false: it writes a character no name holds
uLabel(Array.from('bücher', (each) => Number(each.codePointAt(0)))); // true
aLabel('xn--abc-'); // undefined: it writes ASCII alone
```

- `uLabel(label)` is whether code points are a U-label as RFC 5891 takes
  one: PVALID or taken by its rule, in Normalization Form C, no mark first
  and no hyphen at an edge or in the third and fourth places.
- `aLabel(label)` is the U-label an `xn--` label writes, where it writes
  one and is written back the same.
- `bidiDomain(labels)` is whether a name meets RFC 5893: where a label is
  written right to left, each label meets the Bidi rule.
- `keptAsAscii(name)` is whether UTS #46 gives a host name of ASCII back as
  it is written, as the crate's `to_ascii` reads one by `Options::new()`:
  each `xn--` label writes a label UTS #46 takes, and the name meets the
  Bidi rule. `secret` reads a host on a list by it.
- `UNICODE` is the version every table is read at.

It holds the checks and no mapping. A name a person typed, with capitals,
wide forms or a character UTS #46 writes as another, is not read here: the
mapping's table is some 33 kB more, gzipped, which no caller needs yet.

The tables are the files of the Rust crate `lunarlight-unicode`,
`data/idna.txt` whole and every line of `data/uts46.txt` but `mapped`. Its
`regenerate.py` writes the copies, and a test holds them to the files.
Punycode and the grammar of a host's name in ASCII are `bytes`', and this
package answers the grammar's vectors in `vectors/idna/host/` through it.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
