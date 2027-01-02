# @nightworksio/lunarlight-statement

Reads a bank's export, camt.052, camt.053 and camt.054, MT940, CODA, and the
CSV exports of PayPal, ASN, ING, N26 and Revolut, and checks each statement:
whether its opening balance and its entries give its closing balance. It
answers as the Rust crate `lunarlight-statement` does, and the shared vectors
in `vectors/statement` hold both to that.

This package reads every format itself, in TypeScript, and runs in a Worker
as it does in Node. The Rust crate's reader, built as
`@nightworksio/lunarlight-wasm`, answers the same and sooner: hand it the
module, started, and the module reads instead.

```ts
import { detect, read, useWasm } from '@nightworksio/lunarlight-statement';

await useWasm(import('@nightworksio/lunarlight-wasm')); // optional: true where it is used

const bytes = new Uint8Array(await file.arrayBuffer());
detect(bytes); // 'mt940', or null
const { format, statements, checks } = read(bytes, { year: 2026 });
```

A module that is missing, not started, built without the reader, or of
another version than this package (as its `versions()` says) is refused, and
the package's own reader reads until one that matches is given. `whyNot()` says
which of those it was, in words for a log, and the call made last decides,
whichever settles first.

A module that breaks off where it panicked is asked nothing more: that call and
every later one throws an error of the kind `fault`, until a module started
anew is handed over, and `whyNot()` says so.

`requireWasm(module)`, or `useWasm(module, { required: true })`, requires the
module from then on, for as long as the package is loaded, so its own reader
never reads in the module's place: a module that is refused rejects with a
`ModuleRequired`, whose `kind` is `module_required`, and `detect` and `read`
throw one where they find no module in use.

`year` is the year the file is read in, which settles a two-digit year: the
reader reads no clock. `format` may be left out or `null`, and the file is
then read as the format it is detected to be. `limits` lowers or raises what a
file may hold, of `bytes`, `line`, `lines`, `field`, `entries` and `depth`.

These are a `TypeError`, in the words of every language:

- a `year` that is not a whole number from -32768 to 32767:
  `the year is outside what a reader reads`;
- a limit that is not a whole number of zero or more below 2^63:
  `a limit is a whole number of zero or more`;
- a limit or a `format` there is not: `there is no limit "<name>"` or
  `there is no format "<name>"`, the name quoted as Rust's `{:?}` writes a
  string.

The year is looked at first, then each limit, its value before its name, and
the format last.

A file that cannot be read is a `StatementError`, whose `kind` is the same
word in every language and whose message names a line or a limit and never
what the file holds. A statement that does not add up is read all the same:
its check is `{ unbalanced: { difference } }`.

## The runtime's Unicode

The words of a header and of an amount's indicator are made small by the
runtime's own `toLowerCase`, by the Unicode the engine was built with,
where the Rust crate maps case by its toolchain's. Case mapping is left
to the runtime, which a table of its own would make large.

A runtime whose Unicode is older than the unicode crate's, 17.0.0, can
answer otherwise of a character a later version added.
`tools/runtime.test.ts` fails on such a runtime.
