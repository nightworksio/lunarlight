# lunarlight-cloudevents

An event as CloudEvents 1.0 writes one, read and written as JSON, as a batch
in JSON and over HTTP, with the engine of the Rust crate
`lunarlight-cloudevents`, reached through `lunarlight-native`.

```python
from lunarlight.cloudevents import Event, Json, Message, received

event = Event(
    "7f3a",
    "/orders",
    "com.example.order.placed",
    time="2026-12-26T09:30:00Z",
    extensions={"tenant": "acme"},
    data=Json('{"total":1250}'),
)
message = Message.binary(event)
# Send message.headers and message.body with the client you have.

mode, events = received(request.headers.items(), request.body)
events[0].data  # Json(14 characters)
```

Each attribute is held to the specification's rule for it as the event is
made, so an event there is can be written. What is not to its rule raises
`CloudEventError`, whose `kind` every language shares, and which names the
`attribute` and the place of the `event` in a batch, never a value.

Data is a `Json`, a `str` or `bytes`. A `Json` holds the text that writes the
value, which is passed on byte for byte: a number past what a float holds
comes through a hop unchanged. `json.loads(data.text)` reads it.

`Event.from_json` and `to_json` read and write one event in JSON, and
`batch_from_json` and `batch_to_json` a batch, and `each_of_batch` answers
for each event of one by itself. `Message.binary`,
`structured` and `batched` write one over HTTP, and `received` reads a
request or a response in whichever mode it came. It hands the engine the
headers of the event alone, since any other may hold a credential.

An extension is a `bool`, an `int` of 32 bits or a `str`, and one nobody
knows is kept. The trace an event is a part of is in its extensions
`traceparent` and `tracestate`, as the headers of those names carry it.

`Limits` bounds what somebody else sent: 1 MiB, 128 levels, 64 extensions
and 1000 events of a batch. An event, its data and a message show names and
lengths where they are printed.

Every answer is the engine's, the answer of the Rust crate, the PHP
extension and the TypeScript package to the cases of `vectors/cloudevents/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
