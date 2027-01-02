---
goal: Trust a message
---

# Webhooks and signed messages

Proof that a delivery came from who it says, and the bytes a signature
that travels with a message is made over.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`webhook`](#webhook) | verifying a vendor's delivery, and signing one as a vendor would | yes | yes | yes |
| [`openid`](#openid) | an OpenID Connect ID token held to the rules you state | yes | yes | yes |
| [`cloudevents`](#cloudevents) | an event as CloudEvents 1.0 writes one, in JSON and over HTTP | yes | yes | yes |
| [`signature`](#signature) | HTTP message signatures, digests and Data Integrity proofs | yes | | |

## `webhook`

A vendor is a row in a catalogue, and one verifier reads the row: a
comparison in constant time, a signed time held to a tolerance, and a
replay refused where you remember what you verified. A refusal says why,
never which byte was wrong.

<!-- from: crates/lunarlight-webhook/src/lib.rs -->

```rust
use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::Headers;
use lunarlight_secret::Secret;
use lunarlight_testkit::vectors::hex;
use lunarlight_testkit::{StoppedClock, answered};
use lunarlight_webhook::{Key, Keys, ProofKind, VerifyError, vendors, verify};
use sha2::Sha256;

const SIGNING: &str = "an invented signing secret";

// What the vendor sent: a body, and a signature over its time and the body.
let body = br#"{"type":"invoice.paid"}"#;
let mac = <Hmac<Sha256> as KeyInit>::new_from_slice(SIGNING.as_bytes())?;
let signature = mac.chain_update(b"1800000000.").chain_update(body).finalize();
let signed = format!("t=1800000000,v1={}", hex(&signature.into_bytes()));
let headers = Headers::received([("Stripe-Signature", signed)]);

// The keys that are active now, the host's verifier, and its clock.
let keys: Keys = [Key::new(Secret::new(SIGNING))].into_iter().collect();
let verifier = RustCrypto::verifying();
let clock = StoppedClock::at(Timestamp::from_second(1_800_000_060)?);

let verified = answered(verify(&verifier, &vendors::STRIPE, &headers, body, &keys, &clock))??;
assert_eq!(verified.scheme(), "stripe");
assert_eq!(verified.proof(), ProofKind::Signed);

let other = answered(verify(&verifier, &vendors::STRIPE, &headers, b"{}", &keys, &clock))?;
assert_eq!(other.unwrap_err(), VerifyError::WrongSignature);
```

In PHP a `Verifier` takes a vendor and its key, and `verify` takes the
headers and the body:

<!-- from: bindings/php/tests/WebhookSeenTest.php -->

```php
return (new Verifier(Vendor::Shopify, 'key'))->verify(
    [
        'X-Shopify-Hmac-Sha256' => base64_encode(hash_hmac('sha256', 'body', 'key', true)),
        'X-Shopify-Webhook-Id' => 'b54557e4',
    ],
    'body',
);
```

A scheme of your own, signed and verified with the same key:

<!-- from: bindings/php/tests/WebhookClassesTest.php -->

```php
$scheme = Scheme::body('X-Sig', 'sha1=', Hash::Sha1, Encoding::Base64);
$at = new DateTimeImmutable(self::AT);
$headers = new Signer($scheme, 'key')->sign('a', $at);
self::assertSame(['X-Sig' => 'sha1=' . base64_encode(hash_hmac('sha1', 'a', 'key', true))], $headers);
$verified = new Verifier($scheme, 'key')->verify($headers, 'a', null, new Stopped($at));
self::assertSame(Proof::Signed, $verified->proof);
```

`nightworksio/lunarlight` carries `VerifyWebhook`, a PSR-15 middleware
that lets a verified delivery through and answers every other request
with the same empty `401`. It is made with `Replays::refused($seen)`, which
refuses a delivery the second time, or with `Replays::accepted()`, and a body
past 1 MiB, or the most you give, is answered `413`.

In TypeScript `verify` takes a scheme and a delivery, and runs on
WebCrypto or on the WebAssembly module:

<!-- from: packages/ts/webhook/test/verify.test.ts -->

```ts
const headers = new Headers({ 'x-sig': await signature(body) });
expect(await verify(github, await delivery({ headers }))).toEqual({
    scheme: 'X-Sig',
    proof: 'signed',
    id: expect.stringMatching(/^X-Sig:[0-9a-f]{64}$/) as string,
    until: null,
    key: null,
    // The SHA-256 of the body.
    digest: '037c9214eef74cc3887f3a4f085b4e17d76280dafd273b0ee160c09c4ba1cfd4',
});
```

What is here:

- `verify` and `verify_sent`, the latter for vendors that sign the
  address as well; the rows of `vendors`, and `Scheme` for a vendor
  that has none.
- `Verified`, what was proven: `ProofKind::Signed`, or `Presented`
  where the vendor only sends a token both sides know.
- `Seen`, the port `Verified::once` refuses a replay through, and
  `Verified::release` for a delivery whose handling failed.
- `openid`, for vendors that send a signed token; with the `id-token`
  feature, the Bot Framework's, held to [`openid`](#openid)'s rules, and
  `Verified::from` an ID token, so `once` takes each once.
- With the `sign` feature, `sign`: a delivery signed as its vendor signs
  one.

Limits and errors: `Scheme::tolerance` narrows the signed time's window
within `MOST_TOLERANCE` (1200 s), and `Scheme::most_signatures` the
signatures read within `MOST_SIGNATURES` (16). Each `VerifyError` is a kind:
`missing`, `malformed`, `wrong_signature`, `outside_tolerance`,
`replayed` and the rest.

See the [crate README](../../crates/lunarlight-webhook/README.md),
[how each vendor proves a delivery](../webhook-vendors.md),
[the spec](../spec/l2.md) and [`vectors/webhook`](../../vectors/webhook).

A Moth application verifies a delivery before its handler with
`app.webhook` of `lunarlight-moth-webhook`: [webhooks](../moth/webhooks.md#webhooks-that-come-in).

## `openid`

An ID token is believed only once its signature holds under a key of
the issuer's, and then its claims in the order OpenID Connect sets: the
issuer, the audience, the times, the nonce and the hashes of what came
with it. A refusal names a claim, never quotes one.

<!-- from: crates/lunarlight-openid/src/lib.rs -->

```rust
use lunarlight_openid::Rules;
use lunarlight_secret::Secret;

let rules = Rules::new("https://accounts.example", "my-client")
    .nonce(Secret::new("n-0S6_WzA2Mj".to_owned()))
    .claim("hd", "example.org");
```

What is here:

- `Rules`, checked by `Rules::check` against the issuer's keys, which
  you fetch and keep; `Rules::screen` holds a token to what it can
  without a key, before you fetch one.
- `IdToken`, what was proven: its issuer, subject and claims, its `id`,
  and `until`, when it stops being accepted.
- `Rules::jwt` for a bearer token of RFC 7519 held the same way.

Limits and errors: a token within `MOST_TOKEN_BYTES` (16 KiB), its RSA
key at least `FEWEST_RSA_BITS` (2041) bits, its times within `LEEWAY`
(60 s) unless you state another. Each `VerifyError` is a kind:
`malformed`, `wrong_signature`, `outside_tolerance`, `unknown_key`,
`wrong_nonce` and the rest.

See the [crate README](../../crates/lunarlight-openid/README.md),
[the spec](../spec/l2.md) and [`vectors/openid`](../../vectors/openid).

## `cloudevents`

An event in the envelope brokers, clouds and frameworks read already:
what happened, where, when, and an id to tell it from the next. It is the
format and the HTTP binding of CloudEvents 1.0, and sends nothing.

<!-- from: crates/lunarlight-cloudevents/src/lib.rs -->

```rust
use lunarlight_cloudevents::{Data, Event, Limits, Message, Mode, Received};

let limits = Limits::new();
let event = Event::new("7f3a", "/orders", "com.example.order.placed")?
    .with_time("2026-12-26T09:30:00Z")?
    .with_extension("tenant", "acme")?
    .with_json(None, r#"{"total":1250}"#, &limits)?;

// Over HTTP, its attributes in headers and its data the body.
let message = Message::binary(&event)?;
assert_eq!(message.body, br#"{"total":1250}"#);

let received = Received::read(&message.headers, &message.body, &limits)?;
assert_eq!(received.mode, Mode::Binary);
```

<!-- from: bindings/php/tests/CloudEventsClassesTest.php -->

```php
$event = new Event('7f3a', '/orders', 'com.example.order.placed')
    ->withTime('2026-12-26T09:30:00Z')
    ->withExtension('tenant', 'acme')
    ->withJson('{"total":1250}');
$message = Message::binary($event);
$received = Received::read($message->headers(), $message->body());
self::assertSame(Mode::Binary, $received->mode);
self::assertSame('{"total":1250}', $received->events()[0]->data()?->text());
```

<!-- from: packages/ts/cloudevents/test/message.test.ts -->

```ts
const event = new CloudEvent({
    id: '7f3a',
    source: '/orders',
    type: 'com.example.order.placed',
    time: '2026-12-26T09:30:00Z',
    extensions: { tenant: 'acme' },
    data: Data.json('{"total":1250}'),
});
const message = Message.binary(event);
const { mode, events } = received(message.headers(), message.body());
expect(mode).toBe('binary');
```

What is here:

- `Event`, each attribute held to its rule as it is given, with
  `from_json` and `to_json`, and a batch of them, whole or event by event.
- `Message` and `Received`: an event over HTTP, in the binary, the
  structured and the batched mode.
- `with_trace` and `trace`: the W3C Trace Context of the span an event was
  made in.

An extension nobody here knows is kept, and a value of JSON is passed on
byte for byte. `Limits` bounds a stranger's event at 1 MiB, 128 levels, 64
extensions and 1 000 events of a batch. An `Error` is a `Kind`, and names
the attribute and never its value.

See the [crate README](../../crates/lunarlight-cloudevents/README.md),
[the spec](../spec/l1.md) and
[`vectors/cloudevents`](../../vectors/cloudevents).

## `signature`

The bytes a signature is made over, built alike on both sides, and the
fields a signature travels in. It holds no key: you sign and check the
bytes through `lunarlight-crypto`'s ports.

- `message`: HTTP message signatures (RFC 9421), the signature base,
  `Signature-Input` and `Signature`, and what a receiver demands.
- `cavage`: the draft HTTP signatures many servers still send.
- `digest`: `Content-Digest` and `Repr-Digest` (RFC 9530).
- `proof`: Data Integrity proofs by `eddsa-jcs-2022`.
- `multibase`: base58btc and Multikeys.

A field a signature covers is the field's values joined, as RFC 9421
reads them:

<!-- from: crates/lunarlight-signature/src/message/component.rs -->

```rust
use lunarlight_http::Headers;
use lunarlight_signature::message::combined;

let headers = Headers::received([("Cache-Control", "max-age=60"), ("cache-control", " no-store ")]);
let value = combined(&headers, "cache-control").expect("it was sent");
assert_eq!(value.expose().as_str(), "max-age=60, no-store");
assert!(combined(&headers, "etag").is_none());
```

`activitypub` checks an inbox's deliveries through it:
[the web page](web.md#activitypub). See the
[crate README](../../crates/lunarlight-signature/README.md),
[the spec](../spec/l2.md) and
[`vectors/signature`](../../vectors/signature).
