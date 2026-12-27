# LunarlightProblem

A problem as its RFC 9457 document, with the code a service declared for
it, and how long to wait before an attempt is made again.

```swift
import LunarlightProblem

let declared = DeclaredCode(
    "billing.card_declined", status: 402, title: "Card declined", docs: "https://docs.example/card")
var problem = Problem(
    declared, what: "The card was declined.", means: "Nothing was charged.", todo: "Use another card.")
problem.remedies = [.init("Ask the bank to lift its limit.")]
let document = try problem.document()
document.json       // the application/problem+json body

let retry = Retry(attempts: 3, backoff: .init(first: .seconds(1), longest: .seconds(30), isJittered: true))
try retry.after(1)  // .again(.milliseconds(…)), or .givenUp(…)
```

A problem may also say where it stands (`state`), where to do what there is
to do (`todoAt`), what else there is to do (`remedies`), and what each step
of the work it ended came to (`steps`). With `marksDetail` its document says
that it has a `detail`, and never what that is.

`Problem.folded` says a run of problems once each, with how often each
came.

Every answer is the engine's, the Rust crate `lunarlight-problem`, and `swift
test` holds the module to the vectors of `vectors/problem/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
