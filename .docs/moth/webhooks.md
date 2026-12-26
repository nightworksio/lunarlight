# Webhooks that go out

An application tells other systems what happened in it: an order was
placed, an invoice was paid. Each of them gives you an address, and you
send each event there, signed.

[`lunarlight-webhook-sender`](../../crates/lunarlight-webhook-sender/README.md)
sends them, and works without Moth.
[`lunarlight-moth-webhook`](../../crates/lunarlight-moth-webhook/README.md)
joins it to an application. A webhook that comes in is `app.webhook`, on the
[routing page](routing.md).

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

A handler takes the webhooks as `Sending`, and writes an event in the
transaction that saves what it tells of. `Shop` is what this application holds,
its database among it:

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

`app.run_webhooks(webhooks, schedule)` makes the tables as the application
starts and adds the job `webhooks`, which sends what is due. An application
with a handler that takes `Sending` and no `run_webhooks` does not start.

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
