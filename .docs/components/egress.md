---
goal: Call other servers
---

# Outbound requests

Where a request may go, and how fast, how many and how often. Both
stand in front of any `Http`, so a component written against the port
gets them without knowing which client sends.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`egress`](#egress) | the policy every outbound request and connection must pass | yes | yes | |
| [`egress-*` adapters](#the-adapters) | the policy carried out by a real client | yes | `egress-tokio`'s WebSocket | |
| [`pace`](#pace) | rate, budget, retries and a breaker | yes | | yes |
| [`native`](#native) | what the native adapters share: TLS roots, name lookup, what each client of a server holds | yes | | |

## `egress`

A URL a user or a remote service supplied can point inside the network:
a metadata endpoint, a loopback admin port, a private address spelled as
a decimal number. The policy resolves a name once, refuses the request
if any address is internal, and writes the addresses it checked onto the
request, so the client connects to those and nothing else.

<!-- from: crates/lunarlight-egress/src/lib.rs -->

```rust
use std::net::IpAddr;

use lunarlight_egress::{Egress, Policy};
use lunarlight_http::{Http, Method, Request, UnansweredKind};
use lunarlight_testkit::{FakeResolver, ScriptedHttp, answered};

// The client the policy wraps, and a resolver that answers as DNS would.
let client = ScriptedHttp::default();
let inside: IpAddr = "10.0.0.5".parse()?;
let resolver = FakeResolver::default().with("hooks.example", [inside]);
let egress = Egress::new(&client, resolver, Policy::STANDARD);

let request = Request::new(Method::Get, "https://hooks.example/ping".into());
let refused = answered(egress.send(request))?.unwrap_err();
assert_eq!(refused.unanswered(), UnansweredKind::Refused);
assert!(client.sent().is_empty(), "nothing reached the client");
```

A policy is a value. A long poll keeps its idle timeout and drops the
total:

<!-- from: crates/lunarlight-egress/src/policy.rs -->

```rust
use lunarlight_egress::{Policy, Timeout};

let waiting = Policy::STANDARD
    .idle(Timeout::seconds::<90>())
    .without_total();
assert_eq!(waiting.total, None);
assert_eq!(waiting.connect, Policy::STANDARD.connect);
```

Certificate pins, so the one in use and the next both pass while it is
rotated:

<!-- from: crates/lunarlight-egress/src/pins.rs -->

```rust
use lunarlight_egress::{Pin, Policy};

let listed = concat!(
    "# the certificate in use\n",
    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n",
    "# the next one\n",
    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\n",
);
let policy = Policy { pins: Some(Pin::list(listed)?), ..Policy::STANDARD };
assert_eq!(policy.pins.map(|pins| pins.len()), Some(2));
```

What a `Policy` holds:

- timeouts: connect, idle and total, each a `Timeout`, and a deadline over
  a request with every redirect it follows;
- the body ceiling, the redirect rule and `Origins` a redirect may lead
  to;
- `Hosts`, the only hosts a request may lead to, and the host's own
  addresses, which nothing may lead back to;
- `OneLabel`, the hosts of one label, such as `db`, a request may lead to
  though they are on your own network: every other one is refused;
- `Roots`, `Pin`s and the client's `Identity`;
- a `Proxy`, which is told who asks only where you allow it.

`Egress::keeping` makes a client that keeps cookies in `http`'s `Jar`, and
sends each request, and each redirect it follows, the cookies of its own
host alone.

`Egress` is a `Dialer` and a `WebSockets` as well, so a connection passes
the same checks as a request.

`egress-tokio`'s `TunnelProxy` keeps the same policy for others: a proxy
that opens the tunnels they ask for with `CONNECT`. Its `Tunnels` say whom
it `Admits`: anyone, for a proxy only its clients reach, or whoever sends
one of its logins. `TunnelBounds::per_client` bounds what one of them holds
at a time.

A client refused is told why, and nothing of its request is
repeated; `TunnelProxy::answering` writes the answer yourself. A client that
sends no `Host` is refused, unless you take it with `Tunnels::without_host`.

Where the client you wrap is a `StreamedHttp`, as `ReqwestHttp` is, so is
`Egress`: `stream` answers once the head is there, and `Streamed::piece`
hands the body over as it arrives. The policy holds to the end of the body,
its deadline, idle and total among it, and `Policy::streaming` says how many
bytes may come.

<!-- from: crates/lunarlight-egress/src/login.rs -->

```rust
use lunarlight_egress::{Admits, Login, TunnelError, Tunnels};
use lunarlight_secret::Secret;

let user = Secret::new("Aladdin".to_owned());
let password = Secret::named("PROXY_PASSWORD", "open sesame");
let admits = Admits::Logins(vec![Login::new(user, password)?]);
let tunnels = Tunnels::https(admits);

let asked = "CONNECT api.example:443 HTTP/1.1\r\nHost: api.example\r\n";
let unknown = tunnels.read(format!("{asked}\r\n").as_bytes());
assert_eq!(unknown, Err(TunnelError::Login));

let login = "Proxy-Authorization: Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==\r\n";
let known = tunnels.read(format!("{asked}{login}\r\n").as_bytes());
assert!(known?.is_some());
```

A login reaches the proxy in the clear, so ask for one on a network whose
readers may know it, or in a tunnel of your own. See the
[crate README](../../crates/lunarlight-egress/README.md),
[the spec](../spec/l3.md) and [`vectors/egress`](../../vectors/egress).

## The adapters

| Adapter | Host | Carries |
|---|---|---|
| [`egress-reqwest`](../../crates/lunarlight-egress-reqwest/README.md) | native | requests, over reqwest and rustls |
| [`egress-tokio`](../../crates/lunarlight-egress-tokio/README.md) | native | streams and WebSockets, over tokio and rustls |
| [`egress-fetch`](../../crates/lunarlight-egress-fetch/README.md) | Cloudflare Workers, and a page in a browser | requests, over `fetch` |
| [`egress-workers`](../../crates/lunarlight-egress-workers/README.md) | Cloudflare Workers | streams and WebSockets, over the Worker's sockets |
| [`egress-wasi`](../../crates/lunarlight-egress-wasi/README.md) | any host of `wasi:http` components, Spin among them | requests, over `wasi:http` |

A function that calls another service takes the port, and the application
hands it the client of its host. Natively, over reqwest:

<!-- from: crates/lunarlight-egress-reqwest/src/lib.rs -->

```rust
use lunarlight_egress::Policy;
use lunarlight_http::{Http, HttpError, Method, Request, UnansweredKind};
use lunarlight_secret::SecretText;

/// The status a service's health page answers with.
async fn health(http: &impl Http, url: &str) -> Result<u16, HttpError> {
    let asked = Request::new(Method::Get, SecretText::plain(url));
    Ok(http.send(asked).await?.status)
}

let client = lunarlight_egress_reqwest::client(Policy::STANDARD)?;
// An address inside the network, such as a cloud's metadata service, is
// refused before anything is sent, so this asks no network.
let inward = health(&client, "http://169.254.169.254/latest/meta-data/").await;
assert_eq!(inward.map_err(|refused| refused.unanswered()), Err(UnansweredKind::Refused));
```

On Cloudflare Workers, over `fetch`, which looks names up by itself:

<!-- from: crates/lunarlight-egress-fetch/examples/fetch_health.rs -->

```rust
use lunarlight_egress::{Outward, Policy};
use lunarlight_http::{Http as _, Method, Request};
use lunarlight_secret::SecretText;
use wasm_bindgen::prelude::*;

/// The status the health page at `url` answers with.
#[wasm_bindgen]
pub async fn health(url: String) -> Result<u16, JsError> {
    // `fetch` looks a name up by itself, so only an address the URL
    // spells is judged, and the policy says that this is enough.
    let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
    let client = lunarlight_egress_fetch::client(policy)
        .map_err(|unkept| JsError::new(&unkept.to_string()))?;
    let asked = Request::new(Method::Get, SecretText::plain(url));
    match client.send(asked).await {
        Ok(answer) => Ok(answer.status),
        Err(refused) => Err(JsError::new(refused.reason())),
    }
}
```

Every adapter runs the same conformance suite from `lunarlight-testkit`,
so a refusal is the same on every host.

## In PHP

The extension carries the policy as `Lunarlight\Egress\Policy`, and a
WebSocket opened through it and `egress-tokio`, which blocks as PHP
waits. The standard policy is the internet alone, directly:

<!-- from: bindings/php/tests/EgressClassesTest.php -->

```php
$policy = new Policy();

self::assertSame([Outward::Only, 10_000, 30_000, null], [
    $policy->outward,
    $policy->connect,
    $policy->idle,
    $policy->pins,
]);
```

A socket opens to a `Handshake` under a policy, here one that lets a test
reach its own server on loopback:

<!-- from: bindings/php/tests/EgressWebSocketTest.php -->

```php
$handshake = new Handshake($server->url('/live'));
$policy = new Policy()->outward(Outward::InternalAllowed)->idle(30_000);
$socket = WebSocket::open($handshake, $policy);
```

An application's own client is held to the policy by `dialing()`: the name
is looked up once, and the client connects to the addresses that were
judged, here as cURL's `CURLOPT_RESOLVE` takes them:

<!-- from: bindings/php/tests/EgressDialingTest.php -->

```php
$dial = Dial::tls('hooks.out-there', 443);
$judged = new Policy()->dialing($dial, $lookup);
$addresses = implode(',', $judged->addresses ?? []);
$pinned = "{$judged->host}:{$judged->port}:{$addresses}";
```

Where no lookup is given, PHP's `gethostbynamel()` is asked. A dial that may
not be made is an `InwardError`. The client follows no redirect of its own, as
each leads to a host that is to be judged too.

An internal address is refused before a WebSocket is dialled, as an
`HttpError` whose `unanswered` is `TunnelError`.
[WebSockets in PHP](../guides/websockets-in-php.md) shows sending,
receiving, timeouts and what is refused, and
[ADR-0013](../adr/0013-a-blocking-websocket-in-the-extension.md) says
why the extension blocks.

## `pace`

`Pace` holds a run's requests to a `Rate` and refuses them once its
`Budget` is spent. `AtOnce` limits how many are under way, `Retrying`
sends one again where it may pass, and `Breaking` stops asking a service
that keeps failing. Each wraps any `Http` and is one itself.

<!-- from: crates/lunarlight-pace/src/lib.rs -->

```rust
let notes = "https://api.example/notes";
let answer = || Response::new(200, Headers::new(), "[]");
let http = ScriptedHttp::default()
    .answering(Method::Get, notes, answer())
    .answering(Method::Get, notes, answer());
let clock = StoppedClock::default();
let timer = StoppedTimer::new(&clock);
// One request a second, and two in all.
let rate = Rate::every(Duration::from_secs(1));
let pace = Pace::new(&http, &clock, &timer, rate, Budget::UNLIMITED.requests(2));

let get = || Request::new(Method::Get, notes.into());
timer.run(async {
    assert!(pace.send(get()).await.is_ok());
    assert!(pace.send(get()).await.is_ok());
    let refused = pace.send(get()).await.unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
})
.await;
// The second waited its turn; the third was never sent.
assert_eq!(timer.waits(), [Duration::from_secs(1)]);
assert_eq!(pace.spent(), Some(BudgetError::Requests(2)));
```

An `Allowance` is a budget in a unit you name, such as a model's tokens,
reserved at an estimate and settled at what was spent:

<!-- from: packages/ts/pace/test/allowance.test.ts -->

```ts
const allowance = new Allowance(Currency.TOKENS, 1000);
const reserved = allowance.reserve(600);
expect(reserved.held).toBe(600);
expect(tally(allowance)).toEqual([0, 600, 400]);
reserved.settle(450);
expect(tally(allowance)).toEqual([450, 0, 550]);
```

See the [crate README](../../crates/lunarlight-pace/README.md),
[the spec](../spec/l3.md) and the
[TypeScript package](../../packages/ts/pace/README.md).

## `native`

What the native adapters share, written once: which certificates a TLS
client accepts and shows, built from a policy's `Roots`, `Pin`s and
`Identity`, and names looked up as this machine does.

`native::clients` bounds what each client of a native server may hold:
one client that keeps connecting can take every connection a process
holds. An IPv6 client is counted by its network, the clients remembered
are bounded, and a refusal is due a line in the log once a minute. It
needs no TLS, so a server behind a proxy takes `native` without its
default features.

<!-- from: crates/lunarlight-native/src/clients.rs -->

```rust
use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_native::clients::{Clients, PerClient};

let clients = Arc::new(Clients::new(PerClient::new(NonZeroU32::MIN)));
let now = Duration::ZERO;
let seat = clients.seat("2001:db8::1".parse()?, now);
assert!(seat.is_ok());

// Another address of the same network is the same client.
let crowded = clients.seat("2001:db8::2".parse()?, now).unwrap_err();
assert_eq!(crowded.client.to_string(), "2001:db8::/64");
```

See the [crate README](../../crates/lunarlight-native/README.md) and
[the spec](../spec/l3.md).
