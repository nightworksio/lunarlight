# @nightworksio/lunarlight-activitypub

Reads and checks ActivityPub's documents and deliveries as a stranger's, with
WebCrypto alone: in Node, in a browser and in a Cloudflare Worker. It answers
as the Rust crate `lunarlight-activitypub` does, and the shared vectors in
`vectors/activitypub` hold both to that.

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { Claimed, Inbox, answered, key, rules } from '@nightworksio/lunarlight-activitypub';

const read = rules();
const signed = await new Inbox('social.example').check(
    { method: 'POST', path: '/inbox', headers, body },
    systemClock,
);
const found = key(
    answered(await send(signed.fetch(read, 'social.example/1.0'))),
    signed.keyId(),
    read,
);
const owned =
    found instanceof Claimed
        ? found.confirm(answered(await send(found.fetch(read, 'social.example/1.0'))), read)
        : found;
const { actor, activity } = await signed.verify(owned, read);
```

Nothing here sends a request: `send` is yours, and should reach only public
addresses, since every URL it is handed was named by a stranger. A refusal is
an `ActivityPubError`, whose `kind` is the same word in every language.

An activity is delivered with `outbox.delivery` and `outbox.sign`, signed by a
private key read with `signing` (PEM) or `signingJwk`, both of which take a
`Secret`; `outbox.outcome` says what the inbox's answer means. A key is read
by `@nightworksio/lunarlight-crypto`, and an Ed25519 key signs and checks
through `@nightworksio/lunarlight-crypto-rustcrypto`, as the Rust crate does
through its crypto ports. `webfinger` and
`nodeinfo` ask about an account and a server, and read and write the answers.

An id, a WebFinger URL and the URL a request is signed for are read by the
platform's WHATWG URL parser, as the Rust crate reads them by the `url` crate,
and a host name and a `(request-target)` by `@nightworksio/lunarlight-http`.
