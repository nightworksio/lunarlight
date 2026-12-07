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
`Secret`; `outbox.outcome` says what the inbox's answer means. `webfinger` and
`nodeinfo` ask about an account and a server, and read and write the answers.

Where it differs from the Rust crate:

- A host in an id whose labels are Punycode is read as Punycode, and its
  Unicode is not held to the tables of UTS 46.
- A WebFinger resource that is a URL is taken only where its host is ASCII.
- `outbox.sign` signs a request only where its URL is one an id may be, with
  plain HTTP and a port taken; the Rust crate signs one to any host, and
  writes its URL as the parser writes it back first.
