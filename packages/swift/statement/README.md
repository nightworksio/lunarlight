# LunarlightStatement

A bank's export read into one model: MT940, CAMT.053, CODA, a PayPal or a
bank's CSV, and the rest.

```swift
import LunarlightStatement

let options = try StatementOptions(year: 2026)
let read = try Statements(file, options)
read.format         // mt940
read.statements     // each as JSON
read.checks         // .balanced, .unbalanced(…) or .unchecked(…)
```

The format is found from the file, or given. `StatementLimits` bounds what
is read; its empty form is the crate's defaults. A file that cannot be read
is a `StatementError`, by the kind every language shares, which quotes none
of it.

Every answer is the engine's, the Rust crate `lunarlight-statement`, and `swift
test` holds the module to the vectors of `vectors/statement/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
