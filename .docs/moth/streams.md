# Events and sockets

Two kinds of route hold their connection open past their answer: a
stream of server-sent events, `App::events`, and a WebSocket,
`App::socket`. The host carries the connection on once it has sent the
answer's head.

## Which hosts hold a connection

An application with such a route is an `App<C, Held>`. Only a host that
holds connections serves one, so it fails to build anywhere else:

| Host | Holds a connection |
|---|---|
| a native process | yes |
| Cloudflare Workers | yes, in the isolate and in a Durable Object |
| Spin, Fastly Compute, AWS Lambda | no |

A native process holds 256 at a time unless you
[set another number](hosts.md#its-bounds), and answers one more `503`.

On Lambda this does not compile, by design:

<!-- from: crates/lunarlight-moth-lambda/src/lib.rs -->

```rust
use lunarlight_moth::{App, EventStream, Events};
use lunarlight_moth_lambda::Lambda;

async fn feed(stream: EventStream) -> Events {
    stream.channel(4).1
}

let app = App::new(()).events("/feed", feed).unwrap();
let function = Lambda::new(app);
```

## Server-sent events

A handler of `App::events` takes an `EventStream`, with the
`Last-Event-ID` a reconnecting client names, and answers `Events`. A
publisher hands it `lunarlight-sse`'s frames:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
/// Three ticks, each an event whose id is its number, after the last
/// one a reconnecting client read.
async fn ticks(stream: EventStream) -> Events {
    let after = stream
        .last_event_id()
        .and_then(|id| id.parse::<u32>().ok())
        .unwrap_or(0);
    stream.produced(2, move |publisher| async move {
        for tick in after.saturating_add(1)..=after.saturating_add(3) {
            let event = Frame::message(&format!("tick {tick}")).id(&tick.to_string());
            let Ok(event) = event else {
                return;
            };
            if publisher.send(&event).await.is_err() {
                return;
            }
        }
    })
}
```

- `stream.produced(capacity, work)` runs your work beside the stream.
- `stream.channel(capacity)` hands back a `Publisher` to keep elsewhere,
  such as in a room that writes to every stream of it.
- A publisher waits while its client has `MOST_WAITING` (64) events
  unread, so a slow reader holds back its own stream and nothing else.
- The host writes a comment line each `HEARTBEAT` (15 s) it is quiet.

## WebSockets

A handler of `App::socket` takes an `Upgrade`, the handshake read as
RFC 6455 has a server read it, and answers `Upgraded`. `Upgrade::on`
names the work the host runs over the socket:

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
/// A socket that echoes each text it is sent, until it is closed.
async fn echo(upgrade: Upgrade) -> Upgraded {
    upgrade.on(|mut socket| async move {
        while let Ok(Heard::Text(text)) = socket.receive().await {
            if socket.send(SecretText::plain(text)).await.is_err() {
                return;
            }
        }
    })
}
```

<!-- from: crates/lunarlight-moth-workers/examples/moth_worker.rs -->

```rust
.events("/ticks", ticks)?
.events("/rooms/{room}/ticks", ticks)?
.events("/rooms/{room}/stream", listen)?
.socket("/echo", echo)?
```

The socket is `lunarlight-socket`'s `WebSocket` port:

- no message past `MOST_MESSAGE` (1 MiB) is read; a longer one closes
  the socket with `1009`;
- a client silent for `PING` (30 s) is pinged, where its host sends
  pings;
- a native process that stops closes each socket with `1001`.

## The guards hold them too

Every guard holds the request before its handler runs. A browser opens a
socket to any site a page asks it to, with that site's cookies, so
`App::listening` and its `Origin` check matter most here: a socket opened
from another site's page is refused before the handler runs.

An app that holds a stream or a socket and says no `listening` does not
start. Say `App::any_origin` where any page may open them. A stream or a
socket that reads a session needs `listening` all the same.

An application whose handler of any other route takes an `EventStream`
or an `Upgrade` does not start:
[routing](routing.md#what-a-handler-is-given) says how it is told.

The specification is [moth.md](../spec/moth.md#streams-and-connections).
