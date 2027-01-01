# Webhooks

An application tells other systems what happened in it: an order was
placed, an invoice was paid. Each of them gives you an address, and you
send each event there, signed. Other systems tell your application the
same way, and it checks that each delivery is theirs.

[`lunarlight-webhook-sender`](../../crates/lunarlight-webhook-sender/README.md)
sends them, and [`lunarlight-webhook`](../../crates/lunarlight-webhook/README.md)
verifies those that come in. Both work without Moth.
[`lunarlight-moth-webhook`](../../crates/lunarlight-moth-webhook/README.md)
joins both to an application.

## Webhooks that come in

`app.webhook` verifies a delivery by its vendor's scheme before its handler
runs. One that fails is refused as `unverified`, and its handler never sees
it. The handler takes what was proven as a `Delivery`:

<!-- from: crates/lunarlight-moth-webhook/src/inbound/tests.rs -->

```rust
fn github(clock: &StoppedClock) -> Webhook {
    let keys = Keys::from(Secret::new(SECRET));
    Webhook::new(
        vendors::GITHUB,
        keys,
        RustCrypto::verifying(),
        clock.clone(),
    )
}

/// What the handler of a delivery answers: what was proven, and the body
/// as it was received.
async fn delivered(Delivery(verified): Delivery, Text(text): Text) -> String {
    format!("{} {text}", verified.proof().name())
}
```

<!-- from: crates/lunarlight-moth-webhook/src/inbound/tests.rs -->

```rust
let app = App::new(())
    .webhook("/hooks/github", github(&clock()), delivered)
    .unwrap();
let signed = sent(&app, delivery("/hooks/github", Some(SIGNATURE), BODY));
assert_eq!(signed.status(), StatusCode::OK);
assert_eq!(signed.body(), format!("signed {BODY}").as_bytes());
```

`Webhook::once` refuses a replay, remembering what it verified in a store.
The answer to a refused delivery says that it was refused and never why. The
log says why. [Webhooks](../components/webhooks.md) says how each vendor is
checked.

## Who is sent them

You keep your subscribers in your own database, and answer the port
`Subscribers`:

| Method | What you answer |
|---|---|
| `find(id)` | the subscriber's address and key, or `None` where you have it no more |
| `told(notice)` | nothing: you are told that a delivery was given up on, or a subscriber switched off |

A `SubscriberId` is in lower-case letters, digits and hyphens, as a UUID is.
`signing_key` draws a key, `whsec_` and base64, which you show once and keep
sealed.

To replace a key, answer `Subscriber::new(address, new).retiring(old)` for a
while. Each delivery then carries both signatures, and your subscriber
changes over when it likes.

## Writing one

Your context holds the webhooks, as it holds every port, and a handler takes
them as `Sending`. It writes an event in the transaction that saves what it
tells of. `Shop` is what this application holds, its database and its
webhooks among it:

<!-- from: crates/lunarlight-moth-webhook/src/app/tests.rs -->

```rust
/// Places an order, and writes the webhook that tells of it.
async fn place(Sending(hooks): Sending<Hooks>, shop: Arc<Shop>) -> &'static str {
    let placed = Envelope::new("https://shop.example/orders", "example.shop.order.placed");
    let id = MessageId::new("order-7").unwrap();
    let event = placed.unwrap().outgoing(id, &Placed).unwrap();
    let statements = hooks.statements([&billing()], &event).unwrap();
    shop.sql.transaction(statements).await.unwrap();
    "placed"
}
```

The event's id is the `webhook-id` your subscribers know it by, the same on
every try. Name it after what happened, without a full stop.

## Sending them

`app.run_webhooks::<Hooks>(schedule)` makes the tables of the webhooks your
context holds as the application starts, and adds the job `webhooks`, which
sends what is due. An application with a handler that takes `Sending` and no
`run_webhooks` does not start.

`Webhooks::new` takes your host's client, held to an egress policy. One that
would let a request into your network, or follow a redirect, is refused.
Give it a total time of ten or fifteen seconds.

| What a subscriber does | What comes of it |
|---|---|
| answers `2xx` | the delivery is done |
| answers anything else | tried again after a growing wait, or the one `Retry-After` names where that is longer |
| is down, or answers `5xx`, `408` or `429` | the same, and it rests: its other deliveries wait and spend no try |
| answers `410 Gone` | switched off |
| keeps failing | switched off by the `Rule`: ten times in a row over three days |

A subscriber that is slow or down holds up no other. On Spin, which sends
one request at a time, it holds up the others for that one request, so give
the client a shorter total time there.

## What is left behind

`records(id, most)` lists what a subscriber was sent, the latest first: the
state, the tries, the last status, why it failed and how the answer began. It
shows no address, no key and no event.

`resend` sends one delivery again under its id, and `resend_all` every one
that was given up on or set aside. `switch_on` has a subscriber sent to
again. `forget` lets go of old records.

A delivery is sent at least once, so your subscribers do an event once by
its `webhook-id`. [The spec](../spec/l3-work.md) says the rest.
