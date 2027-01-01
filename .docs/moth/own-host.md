# A host of your own

Six hosts are built: [tokio, Fetch for Workers, Deno, Node and Bun, Workers,
Spin, Fastly and Lambda](hosts.md). To serve an application on another
runtime, write the host yourself: a plain `wasi:http` server, or whatever
hands you a request.

`lunarlight_moth::handover` is what lies between the two. `Received` takes a
request as plain texts and bytes, and `Sent` gives an answer back as such. The
host is what reads the one out of your runtime and writes the other into it.

On a runtime of Fetch, [`lunarlight-moth-fetch-handler`](../../crates/lunarlight-moth-fetch-handler/README.md)
is that host but for its entry points: what reads a `Request`, writes a
`Response` and starts the application once.

The code below is the whole of it but for that. Copy it, and fill in `Asked`,
`Client` and a timer from your runtime.

## What the runtime gives

<!-- from: crates/lunarlight-moth/tests/own/mod.rs -->

```rust
use std::future::poll_fn;
use std::net::IpAddr;
use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_moth::handover::{HostBody, Received, Sent, Target, TrustedHeaders};
use lunarlight_moth::{App, BodySource, Pieces, Runs, Taken, Unread, Unserved};
use lunarlight_port::{Raced, first};
```

<!-- from: crates/lunarlight-moth/tests/own/mod.rs -->

```rust
/// A request, read out of the runtime.
pub(crate) struct Asked {
    pub(crate) method: String,
    pub(crate) url: String,
    pub(crate) headers: Vec<(String, String)>,
    /// The address that connected, where the runtime says one.
    pub(crate) address: Option<IpAddr>,
    /// The body, asked for a piece at a time.
    pub(crate) body: Box<dyn BodySource>,
}

/// The answer's way to the client.
pub(crate) trait Client {
    /// Writes `piece`, done once the client took it; false where it went.
    fn write(&mut self, piece: Vec<u8>) -> impl Future<Output = bool>;
}
```

| Part | Fetch: Deno, Node, Bun | `wasi:http` |
|---|---|---|
| `method` | `request.method` | `method`, by its name |
| `url` | `request.url` | `Target::Parts`: `scheme`, `authority`, `path-with-query` |
| `headers` | each of `request.headers`, with `text` | each of `headers.entries()`, with `field` |
| `address` | the server's own: `info.remoteAddr` in Deno | not told |
| `body` | the reader of `request.body` | the stream of `consume()` |
| a timer | `setTimeout` | `subscribe-duration`, or `PolledTimer` |

Fetch holds a header as a text of one character for each byte, and `text` reads
it so. `wasi:http` hands over bytes, and `field` keeps them.

## Start once

<!-- from: crates/lunarlight-moth/tests/own/mod.rs -->

```rust
/// The application, started: once, before the first request.
pub(crate) async fn started<C, E>(built: Result<App<C>, E>) -> Result<App<C>, Unserved>
where
    C: Send + Sync + 'static,
{
    let app = built.map_err(|_| Unserved::Unbuilt)?;
    // What this host does beside answering. A scheduled job needs `jobs()`,
    // and a trigger that fires it.
    let runs = Runs::nothing().afterwards().streams();
    app.start(runs).await.map_err(|_| Unserved::Unstarted)
}
```

Keep the application for every request, and answer `Unserved` where there is
none: `Sent::from` makes the `503` of it. An application that keeps a job or a
queue your host does not run does not start.

A runtime with no executor runs each future here with `lunarlight_moth::run`.

## Answer a request

<!-- from: crates/lunarlight-moth/tests/own/mod.rs -->

```rust
/// What `app` answers: the head, with the whole body or the pieces of one.
pub(crate) async fn answer<C, T>(app: &App<C>, asked: Asked, timer: T) -> (Sent, Option<Pieces>)
where
    C: Send + Sync + 'static,
    T: Timer + Clone + Send + 'static,
{
    let mut received = Received::of(asked.method, Target::Url(asked.url));
    for (name, value) in asked.headers {
        received = received.text(name, &value);
    }
    if let Some(address) = asked.address {
        received = received.client_at(address);
    }
    // No header is believed. Name one only where the runtime writes it over
    // whatever the client sent.
    let Ok(head) = received.head(&TrustedHeaders::none()) else {
        return (Sent::from(Unserved::Unread), None);
    };
    let method = head.method.clone();
    let body = Given {
        body: asked.body,
        timer: timer.clone(),
        within: app.most_read().within(),
    };
    let handed = app.answer_from(head, body, timer, None).await;
    // An `App<C>` answers with no socket and no stream of events.
    let pieces = Pieces::held_by(&handed.response);
    let sent = Sent::answering(&method, handed.response).fetchable();
    (sent, pieces)
}
```

Hand the application the head and the body as your runtime holds it. It asks
whether the route reads the body piece by piece, and reads it whole with
`whole` or hands `pieces` over, so a host decides neither.

<!-- from: crates/lunarlight-moth/tests/own/mod.rs -->

```rust
/// The body as the runtime holds it, read whole within `within` by `timer`.
struct Given<T> {
    body: Box<dyn BodySource>,
    timer: T,
    within: Duration,
}

impl<T: Timer + Send + 'static> HostBody for Given<T> {
    type Pieces = Box<dyn BodySource>;

    async fn whole(self, taken: Taken) -> Result<Vec<u8>, Unread> {
        let late = self.timer.sleep(self.within);
        match first(read(self.body, taken), late).await {
            Raced::One(body) => body,
            Raced::Other(()) => Err(Unread::Late),
        }
    }

    fn pieces(self) -> Box<dyn BodySource> {
        self.body
    }
}
```

<!-- from: crates/lunarlight-moth/tests/own/mod.rs -->

```rust
/// The body, read no further than the application reads one.
async fn read(mut body: Box<dyn BodySource>, mut taken: Taken) -> Result<Vec<u8>, Unread> {
    while taken.wanted().is_some() {
        match poll_fn(|context| body.poll_piece(context)).await {
            Some(piece) => taken.took(&piece?),
            None => break,
        }
    }
    Ok(taken.into_body())
}
```

Then write `sent.status`, each of `sent.texts()` or `sent.fields`, and the body.
`fetchable` is Fetch's own, whose `Response` throws at a status outside 200 to
599: leave it out elsewhere.

Give the application its [random bytes](../spec/moth-wiring.md) and its clock as
you build it, with `App::random` and `App::clock`.

## Write a body in pieces

<!-- from: crates/lunarlight-moth/tests/own/mod.rs -->

```rust
/// Writes `pieces` to the client, and answers whether it was sent them all.
/// Where it was not, break the connection off: an answer that is closed is
/// taken for a whole one.
pub(crate) async fn written<T>(pieces: Pieces, timer: T, client: &mut impl Client) -> bool
where
    T: Timer + Send + 'static,
{
    let mut writing = pieces.writing(timer);
    while let Some(piece) = writing.piece().await {
        let Ok(piece) = piece else { return false };
        let late = poll_fn(|context| writing.poll_late(context));
        if !matches!(
            first(client.write(piece.into_vec()), late).await,
            Raced::One(true)
        ) {
            return false;
        }
    }
    true
}
```

Where it answers `false`, abort the stream and do not close it. A client that is
sent a proper end takes a part for the whole.

## Do what is left

Once the answer is sent, await `app.afterwards(Then::Stops)`, where it answers
some work. Hand it to `waitUntil` where your runtime has one, or the mail and the
spans kept for then are lost.

The work a handler leaves through a `Leave` is among it, cut at its deadline by
the timer you handed the request over with. Where your host stops before that
work is done, call `app.undone()`: write each of its `names()` into your log, and
run its `telling()`, so that each piece gives back what it took.

Where your platform cuts a request's work as its client goes away, put a
`Lasting` beside each request before you hand it over. It is handed a future for
work that is to go on, such as a payment held to an `Idempotency-Key`: wait for
it, with `waitUntil` where your runtime has one.

A handler, a job and work left may each name a job to run later, a `Wake`. Take
one off an answer with `Wake::taken` before you send it, and fire its job with
`App::fire` at its instant. Hand `App::waking_left` what keeps one of left
work, once, as you start to serve.

Where your host waits for no instant, give each of an answer to `App::unwoken`,
which logs that it is not run; left work's are logged for you.

## Who the client is

A request does not say where it came from. Hand over the address the runtime
tells you beside the request with `client_at`: no client can write that.

Some runtimes say it in a header. Name that header only where the runtime writes
it over whatever the client sent:

<!-- from: crates/lunarlight-moth/src/handover.rs -->

```rust
// A runtime that writes this header over whatever the client sent.
let trusted = TrustedHeaders::none().client(HeaderName::from_static("x-runtime-client"));
```

| Named wrongly | A client can |
|---|---|
| `client` | be another in each request, so that no rate limit holds it |
| `client` | be a victim, who is refused in its place |
| `client` | read the answer kept under another's `Idempotency-Key` |
| `client` | be a proxy you trust, and be believed on the rest |
| `scheme` | say its connection is encrypted where it is not |

`TrustedHeaders::none()` believes no header, and is the default. With no address
either, a limit by the client holds nobody: limit by an account there.

Never name `X-Forwarded-For`. Each proxy adds to it, and its start is the
client's. Hand over the address that connected, and name your proxies with
[`App::trusting`](routing.md#guards).

## The answer to a `HEAD`

A `HEAD` is answered with the headers of its `GET` and no body. A runtime that
holds a body to its `Content-Length`, as Spin does, fails that answer. So
`Sent::answering` leaves the length out where no body is sent, of a `304` too.

Where your runtime sends such a length as it is, `Sent::keeping_length` keeps it.

## Hold it to the suite

A host of your own passes the suite every other host does. Serve the application
of `lunarlight_moth::conformance` with it, and ask it over HTTP, as
[Testing](testing.md#one-suite-for-every-host) says. The host on this page is
asked the same cases in the core's own tests.

WebSockets and streams of events are left out. An application that holds one is
an `App<C, Held>`, and its host carries on `Connection::Events` and
`Connection::Socket` too.
