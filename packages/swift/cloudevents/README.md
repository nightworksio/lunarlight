# LunarlightCloudEvents

An event as CloudEvents 1.0 writes one: in JSON, as a batch, and as an HTTP
message, read within limits.

```swift
import LunarlightCloudEvents

let event = try Event(
    EventAttributes(id: "1", source: "/orders", type: "com.example.order.paid"),
    .json(#"{"order":7}"#))
let message = try EventMessage(event)            // headers and a body to send
let read = try EventMessage(headers: headers, body: body).events()
```

`Event.batch(json:)` reads a batch whole or not at all, and
`Event.each(ofBatch:)` answers for each event of one by itself.

`EventLimits` bounds what is read; its empty form is the crate's defaults. A
refusal is an `EventError`, which names the attribute and the event it is
about. An event is shown by its attributes, and never by its data.

Every answer is the engine's, the Rust crate `lunarlight-cloudevents`, and `swift
test` holds the module to the vectors of `vectors/cloudevents/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
