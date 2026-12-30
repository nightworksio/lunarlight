# @nightworksio/lunarlight-webpush

A Web Push message as the whole request a push service takes, and the
push service's answer read, as the Rust crate `lunarlight-webpush` writes
and reads them: the same requests, the same answers and the same
refusals by the same names. It signs and seals through the
crypto-rustcrypto package, which asks WebCrypto, and needs nothing of
Node's: it runs in a Worker as it does in Node.

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { Subject, VapidKey } from '@nightworksio/lunarlight-crypto';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { Answer, Message, Sender, Subscription } from '@nightworksio/lunarlight-webpush';

const key = VapidKey.fromBase64url(publicKey, Secret.named('VAPID_PRIVATE_KEY', privateKey));
const sender = new Sender(systemClock, key, Subject.of('mailto:push@example.com'));

const to = Subscription.fromJson(stored); // what the browser's PushSubscription.toJSON() wrote
const push = await sender.request(to, Message.of(payload, 3600).withUrgency('high'));
const response = await fetch(push.url.expose(), {
    method: push.method,
    headers: push.headers.map(([name, value]): [string, string] => [name, value.expose()]),
    body: exposedBody(push) ?? null,
});
const answer = Answer.read({
    status: response.status,
    headers: [...response.headers],
    body: null,
});
if (answer.isGone()) {
    // drop the subscription: the push service will never take another push for it
}
```

- `Sender.request` writes one `POST` to the subscription's endpoint: the
  payload sealed for the browser in RFC 8291's `aes128gcm` coding with its
  `Content-Encoding`, `TTL` in whole seconds, `Urgency` and, where one is
  asked, `Topic` (RFC 8030), and `Authorization: vapid t=…, k=…` (RFC
  8292), whose token names the endpoint's origin, is counted from the
  clock and lasts 12 hours unless `lasting` says otherwise, up to 24. A
  message without a payload wakes the service worker and carries no body.
  Nothing is sent: the caller's own client sends the `HttpRequest`, its
  body as bytes, and reads at most 16 KiB of the answer.
- The token is signed with `sign` and the payload sealed with `sealPush`
  of `@nightworksio/lunarlight-crypto-rustcrypto`, under a message key
  drawn for each push, unless the caller hands in its own.
- An endpoint is a URL from a stranger that the application posts to, so
  it is read within 2048 bytes of UTF-8, over `https` only, with a host
  and no login or fragment; a subscription's JSON within 4096 bytes and
  127 arrays and objects open at once, as Rust reads it, the last of a
  member written twice read. `Endpoint.service()` says which of
  `PUSH_SERVICES`, the push services browsers subscribe through, it is
  at, and `Subscription.known()` refuses one at none of them.
- `Answer.read` names the answer `created` (any `2xx`), `gone` (`404`,
  `410`), `too_large` (`413`), `rate_limited` (`429`), `unauthorized`
  (`401`, `403`) or `other`, with the `Retry-After` of a rate limit or
  another status, in nanoseconds, as http reads it.
- Each refusal is a `WebPushError` whose `kind` is the same in every
  language: `endpoint`, `subscription`, `keys`, `topic`, `ttl`,
  `too_long`, `lifetime`, `sealing` or `signing`, and it explains itself
  as a `Problem`. The JSON of an endpoint, a message or a sender shows no
  endpoint's path, `auth` secret, payload or private key.

Its runner answers every case of `vectors/webpush/`, here and inside
workerd; an ECDSA signature is random, so a token's is checked by the key
and not compared. Its budget is 3,500 bytes.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is open source under the
[MIT licence](../../../LICENSE-MIT) or the [Apache License 2.0](../../../LICENSE-APACHE),
as you choose.
