# @nightworksio/lunarlight-cloudevents

An event as CloudEvents 1.0 writes one, read and written as JSON, as a batch in
JSON, and over HTTP.

An event one system tells another needs an envelope both know: what happened,
where, when, and an id to tell it from the next. This is the standard one, its
format and its HTTP binding, and no transport.

It answers as the Rust crate `lunarlight-cloudevents` does, and the shared
vectors in `vectors/cloudevents` hold both to that, in Node and inside workerd.

```ts
import { CloudEvent, Data, Message, received } from '@nightworksio/lunarlight-cloudevents';

const event = new CloudEvent({
    id: '7f3a',
    source: '/orders',
    type: 'com.example.order.placed',
    time: '2026-12-26T09:30:00Z',
    extensions: { tenant: 'acme' },
    data: Data.json('{"total":1250}'),
});

const message = Message.binary(event);
await fetch(url, { method: 'POST', headers: message.headers(), body: message.body() });

const { events } = received([...request.headers], new Uint8Array(await request.arrayBuffer()));
events[0]?.data()?.text(); // '{"total":1250}'
```

- `readEvent` and `writeEvent` are the JSON event format, `readBatch` and
  `writeBatch` its batch. `readEachOfBatch` answers for each event of a batch
  by itself, the event or a `CloudEventError`.
- `Message.binary`, `structured` and `batched` write an event over HTTP, and
  `received` reads one in whichever mode it came.
- An extension is a boolean, a whole number of 32 bits or a text, and is kept
  whether anybody knows it or not. In the binary mode each is a text.
- A value of JSON is kept as the text that writes it: a number past what a
  double holds comes through a hop unchanged. `JSON.parse` it when you need it.
- `withTrace` and `trace` carry the `SpanContext` of
  `@nightworksio/lunarlight-http` an event was made in.
- `Limits` bound the bytes, the depth, the extensions of an event and the events
  of a batch. A `CloudEventError` has a `kind`, the `attribute` it is about and
  the place of its `event` in a batch, and never a value.
- An event, its data and a message show names and lengths when they are
  inspected or written as JSON. `writeEvent` is what writes an event.
