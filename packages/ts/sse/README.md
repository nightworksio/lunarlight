# @nightworksio/lunarlight-sse

Server-Sent Events as the HTML standard defines them, read, written and
resumed as the Rust crate `lunarlight-sse` does: a bounded parser fed in any
chunks, a writer that cannot be made to inject a field, and the state a
reconnection needs. It needs `@nightworksio/lunarlight-shared` and
`@nightworksio/lunarlight-said` alone, and nothing of Node's: it runs in a
Worker as it does in Node.

```ts
import { type Event, Frame, Limits, Parser, SseError } from '@nightworksio/lunarlight-sse';

new Response(Frame.message('first line\nsecond').id('7').name('note').write());
// id: 7
// event: note
// data: first line
// data: second

const parser = new Parser(new Limits().line(65_536).event(1_048_576).held(2_097_152));
const events: Event[] = [];
try {
    for await (const chunk of body) {
        parser.feed(chunk, events);
    }
} catch (error) {
    if (error instanceof SseError) {
        error.kind; // line_too_long
    }
}
const next = new Parser(new Limits(), parser.finish());
```

- `Parser` reads the bytes of one connection, fed in chunks however the
  transport cut them, and pushes each `Event` as a blank line completes it.
  Any split of the same bytes gives the same events, the same `Reconnect`
  and the same refusal. A carriage return alone ends a line, and one at the
  end of a chunk may be half of `\r\n`; a byte order mark opens the stream
  and nothing else; the last event id outlives the event that set it, and
  an id holding NUL is ignored; `retry` is digits or nothing; a blank line
  with no data dispatches nothing.
- `Limits` bound the bytes of one line, of one event's data, and of what is
  held at once: 16, 16 and 32 MiB unless `line()`, `event()` or `held()`
  sets another. Past one the parser
  throws an `SseError` and reads nothing more. A server asked to go on after
  the last event read may send the one that was too long again, and every
  connection then ends at it: where others decide how long an event is, set
  the limits to what the server lets one be.
- `Frame` writes an event. Data with line breaks in it is written as several
  `data` lines, which a reader joins again, and an id or a name that would
  end its line is refused: nothing a caller hands it can start a field of
  its own.
- `Reconnect` is what outlives a connection: the last event id, sent back as
  `Last-Event-ID` where the rule `http` holds a header to takes it, and the
  wait the server asked for with `retry`, in milliseconds, at most
  `MOST_RETRY`, 2^53 − 1. An event keeps the id its stream set, and the reconnection the
  last before it a header can carry. A parser made with it carries both
  into the next connection.
- An `SseError` names its reason, `kind`, by the word every language uses:
  `line_too_long`, `event_too_large` or `held_too_much` for a stream, with
  the limit it passed, `id_breaks_line`, `id_holds_null` or `id_unsendable`
  for an id to resume from, and `id_breaks_line`, `id_holds_null`,
  `name_breaks_line` or `retry_too_long` for a frame. It holds nothing of
  the stream.

An event carries whatever the server put in it, a token included: its data,
and what a frame or a parser holds, are private fields, which neither an
inspector nor `JSON.stringify` shows. The answers are those of
`vectors/sse/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
