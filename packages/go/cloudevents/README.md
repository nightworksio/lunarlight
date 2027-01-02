# cloudevents

An event as CloudEvents 1.0 writes one, read and written in Go as JSON, as a
batch in JSON and over HTTP, with the engine of the Rust crate
`lunarlight-cloudevents`, embedded in the module
`github.com/nightworksio/lunarlight-go`.

```go
import "github.com/nightworksio/lunarlight-go/cloudevents"

event, err := cloudevents.New(ctx, "7f3a", "/orders", "com.example.order.placed",
	cloudevents.WithTime("2026-12-26T09:30:00Z"),
	cloudevents.WithExtension("tenant", "acme"),
	cloudevents.WithJSON([]byte(`{"total":1250}`)))
message, err := cloudevents.Binary(ctx, event) // message.Header, message.Body

received, err := cloudevents.Read(ctx, request.Header, body, cloudevents.DefaultLimits())
received.Events[0].Data().Bytes() // {"total":1250}
```

Each attribute is held to the specification's rule for it as the event is
made, so an event there is can be written. What is not to its rule is
refused with an `*Error`, whose `Kind` every language shares, and which names
the `Attribute` and the place of the `Event` in a batch, never a value.

Data is a value of JSON, a text or bytes. A value of JSON is the text that
writes it, which is passed on byte for byte: a number past what a float
holds comes through a hop unchanged.

`ReadJSON` and `WriteJSON` read and write one event in JSON, and `ReadBatch`
and `WriteBatch` a batch. `ReadEachOfBatch` answers for each event of a batch
by itself. `Binary`, `Structured` and `Batched` write one over HTTP, and `Read` reads a request or a response in whichever mode it came. It
hands the engine the headers of the event alone, since any other may hold a
credential.

An extension is a `bool`, an integer of 32 bits or a `string`, and one nobody
knows is kept. The trace an event is a part of is in its extensions
`traceparent` and `tracestate`, as the headers of those names carry it.

`DefaultLimits` bounds what somebody else sent: 1 MiB, 128 levels, 64
extensions and 1000 events of a batch. A field of `Limits` left zero is its
default, and one below zero takes none. An event, its data and a message
write names and lengths, whatever prints them.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/cloudevents/`, which `go test`
runs.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
