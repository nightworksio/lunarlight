---
goal: Speak HTTP
---

# HTTP, URLs and addresses

The values the web is made of, read and written one way, with every
place a credential hides held as a secret.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`http`](#http) | a request and a response as values, the `Http` port, and the fields between | yes | yes | yes |
| [`url`](#url) | a URL read as the WHATWG URL Standard reads one | yes | | yes |
| [`ip`](#ip) | IP addresses and ranges, read and written one way | yes | yes | yes |
| [`idna`](#idna) | a domain name in any script, as IDNA reads it | yes | | yes |
| [`places`](#places) | the places each client of a process may hold at a time | yes | | |
| [`sse`](#sse) | server-sent events, written and read in any chunks | yes | yes | yes |
| [`socket`](#socket) | the ports a connection and a WebSocket are made through, and a WebSocket's values | yes | yes | yes |

## `http`

The shape a request has before any client sees it, so the egress policy,
a recorder and a fake can stand between a component and the network. A
URL and a header value are `SecretText`, so printing a request prints no
token, and a status is an answer, never an error.

<!-- from: crates/lunarlight-http/src/authorization.rs -->

```rust
use lunarlight_http::Authorization;
use lunarlight_secret::Secret;

let value = Authorization::basic_header("Aladdin", &Secret::new("open sesame".to_owned()));
let value = value.expect("a user without a colon");
assert_eq!(value.expose().as_str(), "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==");
assert_eq!(value.redacted(), "Basic [REDACTED]");
assert!(Authorization::basic_header("a:b", &Secret::new("c".to_owned())).is_none());
```

Who sent a request, behind proxies you trust, and its hop-by-hop fields
dropped:

<!-- from: crates/lunarlight-http/src/proxy.rs -->

```rust
use lunarlight_http::Headers;
use lunarlight_http::proxy::{self, Forwarding};
use lunarlight_ip::Range;

let trusted = [Range::read("10.0.0.0/8").unwrap()];
let headers = Headers::received([("X-Forwarded-For", "6.6.6.6, 192.0.2.7, 10.0.0.2")]);
let peer = "10.0.0.1".parse().unwrap();
let client = proxy::client(peer, &headers, Forwarding::XForwardedFor, &trusted);
assert_eq!(client.address().to_string(), "192.0.2.7");
```

<!-- from: bindings/php/tests/HttpClassesTest.php -->

```php
$headers = new Http\Headers([['Accept', 'application/json']])
    ->with('Authorization', new Secret('token', 'API_TOKEN'))
    ->with('accept', SecretText::of('text/plain'));

self::assertCount(3, $headers);
self::assertSame('application/json', $headers->get('ACCEPT')?->expose());
```

<!-- from: packages/ts/http/test/authorization.test.ts -->

```ts
const written = (user: string, password: string): string | undefined =>
    Authorization.basicHeader(user, Secret.of(password))?.expose();
expect(written('Aladdin', 'open sesame')).toBe('Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==');
```

What is here:

- `Request`, `Response`, `Headers` and the `Http` port every client
  adapter is; `HttpError`, which means nothing answered, with an
  `UnansweredKind`, and an `UnconnectedKind` where no connection was made.
- `Flow` and `Session`: a conversation of several requests, such as a
  listing read page by page, written as values and run over any `Http`.
- Fields: `Authorization` and `Credential`, cookies and a `Jar`, `Link`,
  ranges, media types, structured fields, dates, `Idempotency-Key`.
- What a server writes beside a body: `SecurityHeaders` with a `Csp` of
  typed parts, the opener and resource policies, `Permissions-Policy` and
  `Reporting-Endpoints`, `quota`, the `RateLimit` fields, and
  `Retirement`, `Deprecation` and `Sunset`.
- How long an answer is kept, a `CacheControl` of `CacheDirective`s, and
  the version it is, a `Revision` by its `EntityTag`, which a request's
  `Conditions` are weighed against.
- `Base`, `HostName` and `PathTemplate`; `form`, and `multipart`, a
  form posted in parts with its files; `proxy`, the client
  behind trusted proxies; `local::Listening`, the guard against DNS
  rebinding.

A response's body is read up to `Request::at_most`. Where it is longer,
the response has no body, and `Response::too_long` says how much was
read. See the [crate README](../../crates/lunarlight-http/README.md),
[the spec](../spec/l1-http.md) and [`vectors/http`](../../vectors/http).

## `url`

A URL read as browsers read one. Its `Display` withholds the login and
the query, and `expose_href` hands the whole:

<!-- from: crates/lunarlight-url/src/url.rs -->

```rust
use lunarlight_url::Url;

let url = Url::parse("HTTPS://user:pa55@EXAMPLE.com:443/a/../b?q#f").unwrap();
assert_eq!(url.expose_href(), "https://user:pa55@example.com/b?q#f");
assert_eq!(url.to_string(), "https://[REDACTED]@example.com/b?[REDACTED]");
assert_eq!(url.scheme(), "https");
assert_eq!(url.host_str(), Some("example.com"));
assert_eq!(url.port(), None);
assert_eq!(url.path(), "/b");
assert_eq!(url.query(), Some("q"));
```

<!-- from: crates/lunarlight-url/src/url.rs -->

```rust
let base = Url::parse("https://example.com/a/b?c").unwrap();
assert_eq!(base.join("d").unwrap().expose_href(), "https://example.com/a/d");
assert_eq!(base.join("//other/x").unwrap().expose_href(), "https://other/x");
```

A host is a domain, an IPv4 or IPv6 address, opaque, or empty, and
`0x7f.1` is `127.0.0.1`, as a browser reads it. See the
[crate README](../../crates/lunarlight-url/README.md),
[the spec](../spec/l1-names.md), the
[TypeScript package](../../packages/ts/url/README.md) and
[`vectors/url`](../../vectors/url).

## `ip`

An address as RFC 4291 writes IPv6 and four decimal numbers write IPv4,
and nothing else: no zone, no octal, no shorthand. A range written with
bits past its prefix is refused, so two spellings never make two bans.

<!-- from: crates/lunarlight-ip/src/lib.rs -->

```rust
use lunarlight_ip::{Range, key, public, read};

// The offices an admin page is open to, as its configuration lists them.
let offices = ["192.0.2.0/24", "2001:db8:a::/48"]
    .into_iter()
    .map(Range::read)
    .collect::<Result<Vec<_>, _>>()?;

// The address a request came from, as the proxy in front of it wrote it.
let client = read("2001:DB8:A::17")?;
assert!(offices.iter().any(|office| office.contains(client)));

// A rate limit counts the client by its `/64`, as a household has one.
assert_eq!(key(client).to_string(), "2001:db8:a::/64");

// A webhook a customer points at an address inside the network is not sent.
assert!(!public(read("10.0.0.7")?));
```

<!-- from: bindings/php/tests/IpClassesTest.php -->

```php
$six = Address::read('2001:DB8:0:0:0:0:0:1');
$mapped = Address::read('::FFFF:c000:0201');

self::assertSame('2001:db8::1', (string) $six);
self::assertSame(6, $six->version());
self::assertSame('::ffff:192.0.2.1', (string) $mapped);
self::assertSame(6, $mapped->version());
self::assertSame('192.0.2.1', (string) $mapped->unmapped());
```

<!-- from: packages/ts/ip/test/ip.test.ts -->

```ts
const range = Range.around(Address.read('2001:db8:1:2:3:4:5:6'), 64);
expect([range.first().toString(), range.last().toString(), range.prefix()]).toEqual([
    '2001:db8:1:2::',
    '2001:db8:1:2:ffff:ffff:ffff:ffff',
    64,
]);
```

In Rust, `read` and `Range::read` answer `core::net`'s types, and an
address says which special-use registry block holds it. A client is
counted by its `/64`, as one household has a whole one. See the
[crate README](../../crates/lunarlight-ip/README.md),
[the spec](../spec/l0.md) and
[`vectors/ip`](../../vectors/ip).

## `idna`

A domain name in any script, as UTS #46 and IDNA 2008 read it: Punycode,
NFC, the bidi rule, and the checks of a label, with tables generated
from Unicode's data.

<!-- from: crates/lunarlight-idna/src/label.rs -->

```rust
use lunarlight_idna::a_label;

assert_eq!(a_label("XN--BCHER-KVA"), Some("b\u{fc}cher".chars().collect()));
assert_eq!(a_label("xn--abc-"), None);
```

`http`'s `HostName` and `url` read names through it. The TypeScript
package holds the checks of a label and UTS #46's mapping, which `url`
reads a host past ASCII by. See the
[crate README](../../crates/lunarlight-idna/README.md) and
[the spec](../spec/l0-text.md).

## `places`

One client that keeps connecting can take every connection a process
holds, so a server that clients reach with nothing in front of it bounds
what each may hold. An IPv6 client is counted by its network, the clients
remembered are bounded, and a refusal is due a line in the log once a
minute.

<!-- from: crates/lunarlight-places/src/lib.rs -->

```rust
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_places::{Clients, PerClient};

let clients = Arc::new(Clients::new(PerClient::new(NonZeroU32::MIN)));
let now = Duration::ZERO;
let seat = clients.seat("2001:db8::1".parse()?, now);
assert!(seat.is_ok());

// Another address of the same network is the same client.
let crowded = clients.seat("2001:db8::2".parse()?, now).unwrap_err();
assert_eq!(crowded.client.to_string(), "2001:db8::/64");
```

See the [crate README](../../crates/lunarlight-places/README.md) and
[the spec](../spec/l0.md).

## `sse`

Server-sent events as the HTML standard defines them: a `Frame` written,
and a `Parser` fed any chunks, which keeps the last event id for a
reconnection.

<!-- from: crates/lunarlight-sse/src/lib.rs -->

```rust
use lunarlight_sse::{Frame, Limits, Parser};

let frame = Frame::message("first line\nsecond").id("7")?.name("note")?;
let written = frame.write();
assert_eq!(written, "id: 7\nevent: note\ndata: first line\ndata: second\n\n");

let mut parser = Parser::new(Limits::default());
let mut events = Vec::new();
for chunk in written.as_bytes().chunks(5) {
    parser.feed(chunk, &mut events)?;
}
assert_eq!(events.len(), 1);
assert_eq!(events[0].name(), "note");
assert_eq!(events[0].data(), "first line\nsecond");
assert_eq!(parser.reconnect().last_event_id(), Some("7"));
```

<!-- from: bindings/php/tests/SseAnswersTest.php -->

```php
$parser = new Parser();

self::assertSame([], $parser->feed("event: first-of-two\ndata: one"));
self::assertSame(
    [['first-of-two', 'one'], ['message', 'two']],
    array_map(
        static fn(Event $event): array => [$event->name, $event->data()],
        $parser->feed("\n\ndata: two\n\ndata: three"),
    ),
);
```

<!-- from: packages/ts/sse/test/sse.test.ts -->

```ts
const frame = Frame.message('first line\nsecond').id('7').name('note');
const written = frame.write();
expect(written).toBe('id: 7\nevent: note\ndata: first line\ndata: second\n\n');
```

A line or an event past its `Limits` is refused as an `SseError`, and the
events completed before it are kept. Moth serves streams of them:
[events and sockets](../moth/streams.md). See the
[crate README](../../crates/lunarlight-sse/README.md),
[the spec](../spec/l1-formats.md) and
[`vectors/sse`](../../vectors/sse).

## `socket`

The ports a connection is made through, beside the one a request is sent
through, for a protocol that is no request and answer: SMTP over one
connection, a chat gateway's WebSocket kept open for days.

- `Dialer` makes a `Stream`, TLS from the first byte or turned on with
  `Stream::start_tls`.
- `WebSockets` opens a `WebSocket` as a `Handshake` says: text, binary,
  pings and a close with a code.
- `Guarded` writes no secret before the stream is secured.
- `frame` reads and writes RFC 6455's frames, for an adapter that speaks
  WebSocket over bytes of its own.

A protocol is written against the ports, so it runs over any adapter.
Here a mailer turns its connection to TLS:

<!-- from: crates/lunarlight-socket/src/lib.rs -->

```rust
use std::error::Error;

use lunarlight_socket::{Dial, Dialer, DynStream, Stream as _};
use lunarlight_testkit::{ScriptedDialer, ScriptedStream};

/// A connection to `host`'s submission port, secured by `STARTTLS`.
async fn secured(dialer: &impl Dialer, host: &str) -> Result<Box<dyn DynStream>, Box<dyn Error>> {
    let mut stream = dialer.dial(Dial::plain(host, 587)?).await?;
    replied(&mut stream, "220").await?;
    stream.write("EHLO app.example\r\n".into()).await?;
    replied(&mut stream, "250").await?;
    stream.write("STARTTLS\r\n".into()).await?;
    replied(&mut stream, "220").await?;
    stream.start_tls().await?;
    Ok(stream)
}

/// Whether the server's next reply has `code`.
async fn replied(stream: &mut Box<dyn DynStream>, code: &str) -> Result<(), Box<dyn Error>> {
    let mut reply = [0; 512];
    let read = stream.read(&mut reply).await?;
    if !reply[..read].starts_with(code.as_bytes()) {
        return Err(format!("the server did not reply {code}").into());
    }
    Ok(())
}

// An application hands in the dialer of `lunarlight-egress-tokio`. This
// hands in a server scripted as a test scripts one, so nothing is opened.
let server = ScriptedStream::default()
    .answers("220 mail.example ESMTP\r\n")
    .expects("EHLO app.example\r\n")
    .answers("250-mail.example\r\n250 STARTTLS\r\n")
    .expects("STARTTLS\r\n")
    .answers("220 Ready to start TLS\r\n")
    .upgrades();
let dialer = ScriptedDialer::default().opening(&Dial::plain("mail.example", 587)?, server);
let stream = secured(&dialer, "mail.example").await?;
```

`lunarlight-egress-tokio` and `-workers` are its adapters, held to the
egress policy.

PHP and TypeScript carry its values: a `Handshake`, a `Dial`, a `Place`
and the frames. A handshake's URL and headers are secrets, and a dump
shows neither:

<!-- from: bindings/php/tests/SocketClassesTest.php -->

```php
$handshake = new Handshake(new Secret('wss://example.com/live?ticket=t'))
    ->header('X-Client', 'a')
    ->header('Authorization', new Secret('Bearer t'))
    ->protocol('v1')
    ->protocol('v2')
    ->atMost(1_024)
    ->cleartextAllowed();
```

In TypeScript a server that frames its own bytes, or a test, reads
frames fed in any pieces:

<!-- from: packages/ts/socket/test/socket.test.ts -->

```ts
const frames = Frames.fromClient();
const arrived: Arrived[] = [];
const written =
    frame('binary', new Uint8Array(70_000), Uint8Array.of(9, 8, 7, 6)) ?? new Uint8Array(0);
frames.feed(written.subarray(0, 100), arrived);
frames.feed(written.subarray(100), arrived);
expect(arrived).toEqual([{ kind: 'binary', bytes: new Uint8Array(70_000) }]);
```

The TypeScript package opens no connection: a Worker's `WebSocket` is the
host's. PHP opens one with `Lunarlight\Egress\WebSocket`, through the
egress policy: [the egress page](egress.md#in-php) and
[WebSockets in PHP](../guides/websockets-in-php.md).

See the [crate README](../../crates/lunarlight-socket/README.md),
[the spec](../spec/l1-http.md) and [`vectors/socket`](../../vectors/socket).
