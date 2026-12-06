# @nightworksio/lunarlight-statement

Reads a bank's export, camt.052, camt.053 and camt.054, MT940, CODA, and the
CSV exports of PayPal, ASN, ING, N26 and Revolut, and checks each statement:
whether its opening balance and its entries give its closing balance. It
answers as the Rust crate `lunarlight-statement` does, and the shared vectors
in `vectors/statement` hold both to that.

The reader is the Rust crate's, built as `@nightworksio/lunarlight-wasm`, and
this package has no reader of its own: hand it the module, started, before
anything is read.

```ts
import { detect, read, useWasm } from '@nightworksio/lunarlight-statement';

await useWasm(import('@nightworksio/lunarlight-wasm')); // true where it is used

const bytes = new Uint8Array(await file.arrayBuffer());
detect(bytes); // 'mt940', or null
const { format, statements, checks } = read(bytes, { year: 2026 });
```

A module that is missing, not started, built without the reader, or of
another version than this package (as its `versions()` says) is refused, and
`detect` and `read` throw until one that matches is given. `whyNot()` says
which of those it was, in words for a log, and the call made last decides,
whichever settles first.

`year` is the year the file is read in, which settles a two-digit year: the
reader reads no clock. `format` may be left out, and the file is then read as
the format it is detected to be. `ceilings` lowers or raises what a file may
hold, of `bytes`, `line`, `lines`, `field`, `entries` and `depth`.

A file that cannot be read is a `StatementError`, whose `kind` is the same
word in every language and whose message names a line or a limit and never
what the file holds. A statement that does not add up is read all the same:
its check is `{ unbalanced: { difference } }`.
