# cassette

Cassettes of HTTP exchanges in Go: read, scrubbed, played back to a test,
and recorded through your own client with every credential scrubbed before
it is handed over, with the engine of the Rust crate `lunarlight-cassette`,
embedded in the module `github.com/nightworksio/lunarlight-go`.

```go
import (
	"github.com/nightworksio/lunarlight-go/cassette"
	"github.com/nightworksio/lunarlight-go/secret"
)

held, err := cassette.Read(ctx, file)
replay, err := cassette.NewReplay(ctx, held, cassette.Rules{
	Matching: cassette.Matching{Paths: []string{"/notes/{id}"}},
})
response, err := replay.Send(ctx, cassette.Request{
	Method: "GET",
	URL:    secret.TextOf(secret.Plain("https://api.example/notes/7")),
})
err = replay.Finish(ctx) // a *cassette.StrayedError where the test strayed
```

A `Request` writes its URL and its headers as `secret.Text`s, so a
credential crosses to the engine as a secret and never as text.

- A `Replay` answers each request with what was recorded for the request
  it matches, and `Finish` says which requests it held no answer to and
  which exchanges were not asked for.
- A `Recorder` sends each request through your `Client`, in the context
  of its `Send`, and records it with its answer; `Cassette` hands over
  what it recorded, scrubbed, and
  refuses it with a `*LeakError`, whose `Places` say where, while a secret
  it sent or was told of is still in it, escaped or in any of redact's spellings.
- `Scrubbed` scrubs a cassette recorded elsewhere by the same rules, which
  are redact's `Keys` and `Shape`s.

A request that goes unanswered is an `*UnansweredError` of the way it
went: `unsendable`, `refused`, `unconnected`, `broken` or `timed_out`. A
cassette that cannot be read is a `*ReadError` of the reader's kind, with
the name it most likely meant where one is misspelt.

A cassette, a replay and a recorder are freed when they are no longer
reached, or at once by `Close`. Every answer is the engine's, the answer
of the Rust crate and every other language's package to the cases of
`vectors/cassette/`, which `go test` runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
