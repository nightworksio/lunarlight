# lunarlight-activitypub

Layer 2, engines: `ActivityPub` without a runtime. The documents a server
is found and known by, read within bounds; what an inbox checks of a
delivery before anything reads it; and a delivery, a fetch and a
discovery as requests, each sent by whatever client the caller holds.

Nothing here sends a request or reads a clock it is not handed. A
request is a `Request` to send through any
`Http`, and its answer is handed back to be
read. A request reaches a host a stranger named, so send it through a
client that reaches only public addresses, such as `lunarlight-egress`'s.

A document is read as plain JSON, by the names Activity Streams gives
its members, once it names the Activity Streams context: no JSON-LD
processor runs, and no context is fetched. It is read whole within
`Limits` before any of it is used, and one in which an object has a
key twice is refused, as two readers could each keep a different one.

What is here:

- `Ids`: what an id may be, and the origin it is on. An id is taken
  only as the URL parser writes it, so ids are compared as they are
  written; `Rules` hold the ids, the `Limits` and the `Context` a
  document is read with, and whether the media type it is answered as
  is read strictly or leniently.
- `Actor`, an actor's document, with its inbox and shared inbox held
  to its own origin; `key`, what the document a signature's key id
  names says of that key, `Found` as `Owned` by an actor, or as
  `Claimed` by one whose own document must list it, and
  `Owned::kept`, a key the caller keeps from an earlier delivery and
  vouches for; and `Activity`, who sends an activity and what it is
  about.
- `fetch`, the request for a document, and `answered`, its answer
  read as one.
- `Inbox`: what an inbox checks of a `Delivery`. The signature
  covers the request's target, its host, the time it was made and its
  `Digest` or `Content-Digest`; it was made within the window of the
  clock; the `Host` is the inbox's own; every digest it carries is the
  body's; the key is held by the actor whose document lists it; the
  signature is the key's; and the activity names that actor as its own.
  The signature is read and checked by `lunarlight-signature`, through
  `lunarlight-crypto`'s `Verifier`: by
  RFC 9421, with its `message`, where the delivery carries a
  `Signature-Input`, and by the draft RFC 9421 came of, with its
  `cavage`, where it does not. A delivery it verified has a
  `name`, by which one seen before is known.
- `outbox`: a delivery as a request, signed through a
  `Signer` by RFC 9421
  (`sign_message`) or by the draft
  (`sign`), and the inbox's answer read as an
  `Outcome`.
- `webfinger` (RFC 7033): an account asked about, and the answer read
  and written.
- `nodeinfo`: what software a server runs, found and read, and
  written, with metadata of the server's own.
- `media`: the media types documents are served as.

Of RFC 9421's signatures, an inbox checks the first a delivery's
`Signature-Input` names, which names its key in `keyid` and says when it was
made in `created`.

What an inbox demands is named as the draft names it, and each name stands
for what RFC 9421 calls it: `(request-target)` for `@method` and
`@target-uri`, or `@path` and, where the target has a query, `@query`;
`host` for `@target-uri` or `@authority`; `date` and `(created)` for
`created`; `(expires)` for `expires`; and any other name for the field it
names.

A body is covered by `Content-Digest`, or by a `Digest` the signature covers
in its place.

An inbox checks a delivery in two steps, so that a delivery that fails
what can be seen of it costs no fetch:

```rust
use jiff::Timestamp;
use lunarlight_activitypub::{Delivery, Inbox};
use lunarlight_http::Headers;
use lunarlight_testkit::StoppedClock;

let headers = Headers::received([("Host", "social.example")]);
let delivery = Delivery { method: "POST", path: "/inbox", headers: &headers, body: b"{}" };
let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
let refused = Inbox::new("social.example").check(delivery, &clock).unwrap_err();
assert_eq!(refused.kind(), "unsigned");
// A delivery that is signed as the inbox demands names its key: send
// `signed.fetch(&rules, agent)`, read the answer with `answered` and
// `key`, and `signed.verify(&verifier, &owned, &rules).await`.
```

A key, a signature and a header are never shown by an error: an error
says what went wrong by its `Kind`, with a server's status where that
is the reason. With the `problem` feature, which is off by default, an
`Error` explains itself as a `lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
