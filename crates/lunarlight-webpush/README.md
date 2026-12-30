# lunarlight-webpush

Layer 2, engines: a Web Push message as the whole request a push service
takes, and the push service's answer read.

A browser that subscribes to pushes hands its application three things:
the push service's URL for the subscription, its `endpoint`, and two
keys, `p256dh` and `auth`.

A push is one `POST` to that URL, and every part of it has to be right
for the push service to take it and the browser to read it:

- the body sealed for the browser's keys in the `aes128gcm` coding of
  RFC 8291;
- the `Content-Encoding` that says so;
- a `TTL` (RFC 8030 has a push service refuse a request without one);
- the `Urgency` and `Topic` the push service reads;
- and the VAPID `Authorization` of RFC 8292 that names the application
  server.

A caller that builds half of it learns which half is missing from a
refusal, or from a push that never arrives, so the request is built here
whole, and no I/O is done: the caller sends it through whatever client
it has.

What is here:

- `Endpoint`, a subscription's URL as the browser handed it out. It is
  a URL from a stranger that the application posts to on its own, so it
  is read within `MOST_ENDPOINT_BYTES` and taken only over `https`,
  with a host and no login or fragment; its `Debug` shows its origin and
  not the rest, which is a capability to push to one person's browser.
  `Endpoint::service` says which `PushService` it is at, of
  `PUSH_SERVICES`, the services browsers subscribe through, and
  `Subscription::known` refuses one at none of them.
- `Subscription`, the endpoint and the keys, read from the three
  values or from the JSON a browser's `PushSubscription.toJSON()`
  writes, within `MOST_SUBSCRIPTION_BYTES`.
- `Message`, what is pushed: a payload, or none to wake the service
  worker alone, with how long the push service keeps it (`MOST_TTL` at
  most), its `Urgency`, the `Topic` that replaces a message waiting
  under the same one, and padding that hides its length.
- `Sender`, the application server's VAPID key and contact with the
  ports that sign, seal and tell the time, which writes the request for
  a message to a subscription.
- `Answer`, the push service's answer read: taken, gone (the
  subscription is to be dropped), too large, rate limited with the wait
  it asks for, refused for its VAPID authorization, or another status.
- `Error`, why a request was not written, by its `Kind`.

With the `problem` feature, which is off by default, an `Error`
explains itself as a `lunarlight_problem::Problem`.

The VAPID token is ECDSA's, and the body is sealed under a key pair made
for each message, so no two requests are the same,

and every one is made through the ports the caller hands in:
`lunarlight-crypto`'s `Signer` and
`PushSealer`, and `lunarlight-clock`'s
`Clock`, which the token's expiry is counted
from.

## A push, and what came of it

```rust
use std::time::Duration;

use lunarlight_clock::SystemClock;
use lunarlight_crypto::vapid::{Subject, VapidKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;
use lunarlight_webpush::{Answer, Message, Sender, Subscription, Topic};

// The application server's key and contact, from its configuration.
let private = Secret::named("VAPID_PRIVATE_KEY", PRIVATE.to_owned());
let key = VapidKey::from_base64url(PUBLIC, &private)?;
let subject = Subject::new("mailto:push@example.com")?;
// RustCrypto signs and seals. An application hands it `SystemRandom`, and
// this a fake, as only the application turns that source on.
let signer = RustCrypto::new(FakeRandom::seeded(1));
let sealer = RustCrypto::new(FakeRandom::seeded(2));
let sender = Sender::new(signer, sealer, SystemClock, key, subject);

// What the browser's `PushSubscription.toJSON()` wrote, kept with its user.
let subscription = Subscription::from_json(SUBSCRIBED.as_bytes())?;
let message = Message::new(b"Your order has shipped", Duration::from_hours(12))
    .with_topic(Topic::new("order-7")?);
let request = sender.request(&subscription, &message).await?;
assert_eq!(request.url.expose().as_str(), subscription.endpoint().expose());

// The application's own client sends it. A push service answers 410 for a
// subscription the browser dropped, so the application drops it too.
let response = Response::new(410, Headers::new(), Vec::new());
assert!(Answer::read(&response).is_gone());
```

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
