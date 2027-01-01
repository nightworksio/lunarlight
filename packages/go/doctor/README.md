# doctor

A doctor's report, from what its checks found, rendered seven ways in Go:
as text, as JSON, as GitHub Actions annotations, as a step's summary in
Markdown, as SARIF, as GitLab's Code Quality and as the annotations of a
check run, with the engine of the Rust crate `lunarlight-doctor`,
embedded in the module `github.com/nightworksio/lunarlight-go`.

```go
import (
	"github.com/nightworksio/lunarlight-go/doctor"
	"github.com/nightworksio/lunarlight-go/secret"
)

url := secret.TextOf(secret.Plain("redis://cache:")).
	AndSecret(secret.NewNamed("CACHE_PASSWORD", password)).
	And("@cache.example:6379")
report, err := doctor.NewReport(ctx, "acme doctor", []doctor.Check{{
	ID: "cache.url", Title: "The cache's address", Status: doctor.Warn,
	What: "The cache is reached without TLS.", Means: "Its password crosses the network in the clear.",
	Todo:     "Use rediss:// in cache.url.",
	Evidence: []doctor.Evidence{{Name: "cache.url", Value: &url}},
}}, `{"zone":"eu-west"}`)
text, err := report.Text(ctx) // the password is written as [REDACTED:CACHE_PASSWORD]
code, err := report.ExitCode(ctx, 1, 2)
```

A `Check` says how it came out, `OK`, `Warn`, `Fail` or `Skip`, what it
found, and for a warning or a failure what it means and what to do, or
all three in the one sentence of `What` from a check written as
sentences, with the `Location` it points at and the `Evidence` it saw,
each value a `secret.Text`.

Its `Said` is the JSON text of the messages its sentences are said by, each
an `id` and its `arguments` under `title`, `what`, `means` or `todo`, which
the JSON of the report writes for a reader that has their catalog.

No rendering shows a secret's value: it is written as its redaction, and
a value that is a credential and nothing else is `null` in the JSON. The
report's `Status` is the worst of its checks', and `ExitCode` the code a
process exits with for it.

`Annotations` is JSON for a program to send to a forge: `placed`, each
check that did not simply hold as its `path`, `line`, `column`, `level`,
`title` and `message`, on line 1 of its file where its finding names no
line, and `unplaced`, the id of each that points at no file, unless the
file `Annotations` is given names where to put it.

The last argument of `NewReport` is the JSON text of the application's
own object, a section of its own beside the checks, none where it is
empty: the JSON writes it as `extension` and the SARIF as its run's
`properties.extension`, as the application wrote it with the space
between its tokens taken out.

A report is freed when it is no longer reached, or at once by `Close`.
Every rendering is the engine's, the answer of the Rust crate and every
other language's package to the cases of `vectors/doctor/`, which `go test`
runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
