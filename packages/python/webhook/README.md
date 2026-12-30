# lunarlight-webhook

Verifying a webhook's delivery and accepting it once, checking an OpenID
Connect ID token, and signing a delivery as its vendor would, in Python,
with the engine of the Rust crate `lunarlight-webhook`, reached through
`lunarlight-native`.

```python
from datetime import UTC, datetime
from lunarlight.secret import Secret
from lunarlight.webhook import Key, Refused, verify

try:
    verified = verify(
        vendor="stripe",
        headers=request.headers.items(),
        body=request.body,
        keys=[Key(Secret.named("STRIPE_WEBHOOK", "whsec_..."))],
    ).once(seen, until=datetime.now(UTC))
except Refused as refused:
    respond(400, refused.reason)
```

`verify` holds a delivery to its vendor's scheme, one of `VENDORS`, or a
`Scheme` of your own (`Scheme.body`, `Scheme.stamped`, `Scheme.token`),
with the `Key`s it may be signed with. It answers what is `Verified`: the
`scheme` it was checked under, what proved it, the delivery's `id`,
`until` when its signed time is accepted, the `key` that held, by its id,
and the `digest` of the body it was checked with. Hold what you read to
that digest, and to your own key.

Every check reads the time through its `clock`, a `Clock`: a function of
nothing that answers a `datetime` with its offset from UTC, or the RFC
3339 text of one. It is asked once, and it is the host's clock where none
is given, so a test or a queue judges a delivery at the time it chooses.

- `tolerance` narrows or widens how many seconds its signed time is
  accepted from what the clock tells, to at most `MOST_TOLERANCE` (1200).
- `most_signatures` refuses one that carries more signatures than it as
  `malformed`, to at most `MOST_SIGNATURES` (16); without it the first 16
  are tried and the rest passed over.
- `Verified.once(seen, until)` accepts it once, asking your store,
  anything with `insert(id, until) -> bool` that looks and remembers in
  one step, such as an insert a unique key refuses, and `release(id)`,
  which forgets one.
- `Verified.release(seen)` forgets a delivery whose handling failed, so
  its sender's retry is accepted.

A store that raises refuses the delivery as `unkept`, with what it raised
as the cause.

Beside `verify`:

- `verify_token` checks a token pushed to you, such as Google's, with the
  issuer's published keys.
- `check_id_token` checks an ID token against the `IdTokenRules` you
  state, issuers, audiences, nonce, hashes, algorithms and claims, with the
  access token and the code issued with it held as `Secret`s, and
  `screen_id_token` holds it to them with no key, for a caller that fetches
  the issuer's keys for each token. A rule is left out or has a value: a
  nonce that is `None` raises, and is never one that is not asked for.
- `check_bot_framework` checks the token Microsoft's Bot Framework sends
  with an activity to your bot, under the rules of its cloud, with the keys
  of the framework's set endorsed for the channel, such as `msteams`, and
  `bot_framework_endorsement` names those keys and the ones passed over, so
  `passes_over(key_id)` tells a token signed by a key published for another
  channel from one signed by a key not published at all.
- `sign` writes the headers that sign a delivery as its vendor would, with
  a `Key` or a `PrivateKey`.

A refusal raises `Refused`, by a `Reason` every language shares, with
`what` it is about and the `Timing` that is not accepted; a delivery that
is not signed raises `Unsigned`. Keys are held as `Secret`s, so nothing
prints them. Every answer is the engine's, the answer of the Rust crate,
the PHP extension and the TypeScript package to the cases of
`vectors/webhook/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
