# http

Byte ranges in Go, a `Range` and a `Content-Range`, with the engine of the
Rust crate `lunarlight-http`, embedded in the module
`github.com/nightworksio/lunarlight-go`: the part of it the engine carries
in every language.

```go
import (
	lunarlight "github.com/nightworksio/lunarlight-go"
	"github.com/nightworksio/lunarlight-go/http"
)

field, err := http.WriteRange(ctx, []http.ByteRange{http.Span(0, 99), http.From(200)}) // "bytes=0-99, 200-"
read, err := http.ReadRange(ctx, "bytes=0-99")
answer, err := http.AnswerRange(ctx, "GET", []lunarlight.Header{{Name: "Range", Value: field}}, 1000)
part, err := http.ReceivedRange(ctx, &read.Ranges[0], 206, headers) // nil for the whole
```

`WriteRange` writes the value of a `Range` and `ReadRange` reads one,
`ReadContentRange` reads a `Content-Range`, `AnswerRange` says how a server
answers a request for a range of a whole of known length, and
`ReceivedRange` holds what came back to what was asked for: the part it
is, or `nil` for the whole.

Only the header the engine reads is handed to it: another may hold a
credential. Every position and length is a whole number of 64 bits, and
one `Range` holds at most `MostRanges`.

A field that cannot be read is a `*RangeError`, with the byte it stopped
at, and an answer that is not what was asked for a `*PartError`, whose
body is not to be used as the part. Each `Kind` is one every language
shares.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/http/range/`, which `go test`
runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
