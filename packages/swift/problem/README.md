# LunarlightProblem

A problem as its RFC 9457 document, with the code a service declared for
it, and how long to wait before an attempt is made again.

```swift
import LunarlightProblem

let declared = DeclaredCode(
    "billing.card_declined", status: 402, title: "Card declined", docs: "https://docs.example/card")
let problem = Problem(
    declared, what: "The card was declined.", means: "Nothing was charged.", todo: "Use another card.")
let document = try problem.document()
document.json       // the application/problem+json body

let retry = Retry(attempts: 3, backoff: .init(first: .seconds(1), longest: .seconds(30), isJittered: true))
try retry.after(1)  // .again(.milliseconds(…)), or .givenUp(…)
```

`Problem.folded` says a run of problems once each, with how often each
came.

Every answer is the engine's, the Rust crate `lunarlight-problem`, and `swift
test` holds the module to the vectors of `vectors/problem/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
