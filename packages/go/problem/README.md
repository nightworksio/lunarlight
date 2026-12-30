# problem

A problem as its RFC 9457 document, with the code a registry declares for
it, problems said once with how often they came, and how often to try and
how long to wait in between, in Go, with the engine of the Rust crate
`lunarlight-problem`, embedded in the module
`github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/problem"

shipped := problem.Declared{
	Code: "ACME_E0001", Status: 409, Title: "The order has already shipped",
	Docs: "Return it instead.", Index: "https://acme.example/errors",
}
documented, err := problem.Document(ctx, problem.Problem{
	Declared: shipped, What: "Order 7 shipped.", Means: "It can no longer change.", Todo: "Return it.",
})
// documented.Document is the JSON to answer with, documented.Exit the exit code
wait, err := problem.Retry{Attempts: 3}.After(ctx, 1, nil) // wait.Millis is 200
```

`Document` writes a `Problem` as RFC 9457's document, with the members the
crate writes, and the exit code a process that ends on it exits with; its
`Detail` is for whoever runs the service and is no member of the document.
`Folded` says a list of problems once each, with how often each came.

A problem's `Members` are RFC 9457's extension members, each a name and
the text of one JSON value, written after the document's own in their
order. One the document does not take is an error of the kind that says
why: `name`, `reserved`, `repeated`, `too_many`, `too_long`, `too_deep` or
`json`.

`State`, `TodoAt`, `Remedies` and `Steps` say where a problem stands, where
what to do is done, what else there is to do, and what each step of the work
it ended came to. `MarkingDetail` has the document say that there is a
`Detail`. Each is in the document only where it says something.

A `Problem` prints as its code, whether it has a detail and the names of its
members: `Problem(ACME_E0001, detail, members=[trace_id])`. No text you put
in is shown by `fmt`, `slog` or `encoding/json`, as it may hold a credential.
A struct that keeps one in a field it does not export says itself how it
prints, since `fmt` calls no method there. A `Remedy` prints whether it has a
place, and a `Step` what it came to.

`Explained` answers whether a `Declared` code explains itself, as the
crate's `codes!` refuses to compile one that does not: a code is declared
once, for as long as the process runs, and a problem whose code does not
explain itself is an error of kind `request`.

`Retry.After` tells whether to try again after an attempt, and after how
long, spread by a draw where the backoff is jittered.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/problem/`, which `go test`
runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
