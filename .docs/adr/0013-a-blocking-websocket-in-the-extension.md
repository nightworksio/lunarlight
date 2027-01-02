# ADR-0013: The extension opens a blocking WebSocket through the egress policy

**Status:** Accepted
**Date:** 2026-12-18

## Context

A PHP script that speaks to a service over a WebSocket, a chat service's
gateway or a feed that pushes, has two poor choices without Lunarlight: a
library that frames by hand and dials wherever a URL says, or no WebSocket
at all. PHP has no client of its own. A URL a user or another service hands
over can point inside the network, as a request's can, and a client that
dials it unchecked is a way in.

Lunarlight has every part of a client already. `socket` holds a
WebSocket's values: its handshake, the URL read once as every adapter
reads it, the frames read and written as RFC 6455 has them, and the close
codes. `egress` judges where a connection may lead, and `egress-tokio`
opens a WebSocket held to that judgment, with `native`'s TLS and proxies.

[ADR-0007](0007-rust-only-components-and-twins.md) keeps a component in
Rust until an application in another language asks for it. A PHP script
that speaks to a chat service's gateway asks for these.

A PHP script runs one request at a time, top to bottom, and waits where it
calls. An extension that runs async Rust has to drive it to the end inside
the call.

## Decision

1. **`socket`'s values reach PHP and TypeScript.** The extension carries
   `socket` under `Lunarlight\Socket\`, and `@nightworksio/lunarlight-socket`
   is its twin in pure TypeScript. Both carry the values: `Dial`,
   `Handshake` and the `Place` its URL leads to, the frames read
   (`Frames`, by a client or by a server, each answering what `Arrived`)
   and written (`Frame::masked` and `Frame::unmasked` in PHP, `frame` and
   `unmasked` in TypeScript), the close codes (`Close::sendable` and
   `Close::payload`, `sendable` and `closing`), and the errors `DialError`,
   `PlaceError` and `FrameError`, each of a kind named as in Rust. The
   extension carries `Received`, what its socket answers, besides. What
   `egress` writes onto a dial or a handshake, the addresses it is held to,
   is not carried: no PHP or TypeScript code connects to them.
   `vectors/socket/` holds every language to the same frames, the same
   places and the same refusals. In TypeScript the twin is the values
   alone: a Worker's `WebSocket` is the host's, and a server that frames
   its own bytes takes the package.

2. **The extension carries `egress`'s policy, and `egress-tokio`'s
   WebSocket.** `egress` brings `Lunarlight\Egress\Policy`, written as the
   crate's is: where a connection may lead (`Outward`), the hosts it may
   lead to, this host's own addresses, special-use names, the time a
   connection may take to open and to go quiet, a proxy, the roots trusted
   beside the public ones, pins and the identity shown. `egress-tokio`
   brings `Lunarlight\Egress\WebSocket`, which opens through
   `lunarlight_egress_tokio::client(policy)`: the same adapter a Rust
   program takes, so a URL is judged, a name looked up once, a private
   address refused, a proxy reached and TLS checked as they are in Rust,
   by the same code. The extension's PHP runner answers `egress`'s
   `dial/`, `pins/`, `proxy/` and `ranges/` vectors, a dial being judged
   with the caller's lookup by `Policy::dialing()`; its `handshake/` asks
   for a resolver the policy calls, which the socket holds, and is passed
   over by name.

3. **A WebSocket owns a runtime of its own, driven only in its calls.**
   Each `WebSocket` builds a current-thread tokio runtime as it opens,
   with its I/O and its timers, and keeps it for as long as it lives:
   its connection is registered with that runtime's reactor and with no
   other. Every method runs one future to its end with `block_on` and
   returns. Between calls nothing runs, no thread is left behind, and a
   process holds as many runtimes as it holds sockets. A lookup of a name
   runs on the runtime's blocking pool, as tokio looks names up.

4. **Every wait has an end.** Opening, the lookup, the proxy, TLS and
   the handshake are within the policy's `connect`, as the adapter keeps
   it. A send, a ping and a close are within the policy's `idle`, and one
   that passes it fails as `timed_out`. A receive waits for as long as its
   caller says, or the policy's `idle` where it says nothing, and answers
   `null` where nothing arrived: a receive given up on loses nothing, as
   every receive of the port is cancel-safe, so the socket stays open. It
   waits in slices of 100 ms and looks between them whether PHP is asked
   to interrupt the script (`EG(vm_interrupt)`), as its time limit and a
   signal's handler ask it; where it is, the receive answers `null` at
   once, so neither waits for a socket that stays quiet.

5. **What the socket reads and sends is bounded.** A message is read up
   to the handshake's `most`, 16 MiB unless it says otherwise, and never
   past the policy's body ceiling; a longer one closes the socket with
   `1009` and is received as that close. A ping is answered within the
   receive that reads it, and received as `heard`. A close carries the
   caller's code where it is one a close may carry, and none otherwise.

6. **TLS trusts the public roots built in, and the policy's.** The roots
   are Mozilla's, bundled through `webpki-roots` as every native adapter
   has them, so a socket opens alike on every machine whatever its system
   trusts. A policy adds roots as PEM, or pins certificates in their
   place, and shows an identity where it is given one.

7. **The PHP API.** The API holds the policy and the socket apart:
   - `new Policy()` is the standard policy. Each setting answers a new
     policy: `outward(Outward)`, `only(list)`, `own(list)`,
     `specialUseLookedUp()`, `connect(ms)`, `idle(ms)`,
     `proxy(url)`, `proxyFromEnvironment()`,
     `proxyCredentialsInTheClear()`, `roots(origin, pem)`, `pins(list)`
     and `identity(chain, key)`. `proxyAt(url)` reads a proxy's URL as
     the policy would, a `ProxyAt`; a proxy set is judged so when a
     socket opens, after every setting is made.
   - `WebSocket::open(Handshake, ?Policy)` opens one, under the standard
     policy where none is given. It has `send(text)`, `sendBinary(bytes)`,
     `ping()`, `receive(?ms)` and `close(code = 1000)`.
   - A connection that fails, is refused by the policy or times out
     throws `Lunarlight\Http\HttpError`, of the kind the adapter gives it.
     A policy the adapter cannot be built from throws `BuildError`, with
     its kind. A URL no socket opens to is refused before anything is
     dialled, as `refused`.
   - A handshake's URL and its headers' values are `SecretText`, and a
     message received is behind `data()`: a dump of a `Handshake`, a
     `Policy`, a `WebSocket`, a `Received` or an `Arrived` shows no URL's
     secret, no header's value, no proxy's password, no identity's key and
     no message, and none of them can be serialised.

8. **The features are `socket`, `egress` and `egress-tokio`, all in the
   default** ([ADR-0011](0011-everything-by-default-a-variant-on-request.md)).
   `socket` is in `values`, `egress` in `edges`, and `egress-tokio` is an
   adapter's feature of its own, which turns on the other two and `http`.
   The extension names `lunarlight-socket`, `lunarlight-egress`,
   `lunarlight-egress-tokio` and tokio with its `rt` feature. A binding
   may name any component (SPEC 2.2), so the layering holds; tokio,
   rustls and aws-lc are in the main workspace's lockfile and its
   `deny.toml` already, and aws-lc is in the extension's for `crypto`.

## Not in scope

- **A server.** The extension accepts no connection. A server in PHP that
  frames its own bytes takes `Frames::fromClient` and `Frame::unmasked`.
- **Async PHP.** A socket's calls block the thread they run on, a fiber's
  included. An event loop that wants a socket among others takes a client
  of its own, and may frame with `Frames`.
- **A stream.** `Dial` is a value, and no PHP class connects one.
- **Extensions of the protocol.** No compression is offered, as no adapter
  offers one.
- **A socket kept across a fork.** A socket is used in the process that
  opened it: a child shares the connection and not the runtime.
- **Other bindings.** The C ABI, Python, Go and the wasm module carry no
  socket.

## Alternatives

**A runtime shared by the extension**, built once and kept for the process.
It lost on what it holds: a multi-thread runtime leaves threads running
beside PHP's, which a forking server does not expect, and a current-thread
runtime held by the process is driven only by whichever call runs, so it is
no cheaper than one per socket and is shared state between requests.

**PHP's own streams with frames from `Frames`.** PHP would dial, and Rust
would frame. It lost on the policy: PHP's streams look a name up again as
they connect, so a name could be judged at one address and dialled at
another, and its proxies and TLS are not the adapter's.

**A client of its own in the extension, over `std::net`.** It would need no
runtime. It lost because it would be a second WebSocket adapter beside
`egress-tokio`, with its own TLS, proxy and timeout code to keep in step,
where the decision above runs the one there is.

**The policy as JSON, as the C ABI writes it.** It lost because a roots
file, an identity's key and a proxy's password are secrets, which the
extension holds as `secret`'s values and no JSON carries.

## Consequences

**The extension sends something.** A build with `egress-tokio` makes
connections, where every other class of it is a value. A build without it
makes none.

**The extension is larger.** tokio's runtime and rustls are compiled in;
aws-lc is there already. An extension is installed once, and its size costs
no request.

**`socket` has vectors and twins to keep.** A change to its frames, its
places or its refusals changes `vectors/socket/`, the extension and the
package in one batch ([ADR-0003](0003-one-answer-in-three-languages.md)).

## Related

- [ADR-0003](0003-one-answer-in-three-languages.md): what a twin is held to
- [ADR-0007](0007-rust-only-components-and-twins.md): which components
  reach PHP and TypeScript
- [ADR-0011](0011-everything-by-default-a-variant-on-request.md): features
  and the default build
- SPEC 2.3, and the sections of `socket`, `egress` and `egress-tokio`
