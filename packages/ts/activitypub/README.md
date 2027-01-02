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
    answered(await send(signed.fetch(read, 'social.example/1.0')), read),
    signed.keyId(),
    read,
);
const owned =
    found instanceof Claimed
        ? found.confirm(answered(await send(found.fetch(read, 'social.example/1.0')), read), read)
        : found;
const { actor, activity, name } = await signed.verify(owned, read);
```

An inbox reads a delivery's RFC 9421 signature where it carries a
`Signature-Input`, and the draft's `Signature` header where it does not.

Act on each `name` once, and keep it for ten minutes: within the inbox's window
a delivery overheard holds a second time. The name is made of what was signed.
The bytes of a signature are no name, as whoever sees one by ECDSA writes a
second that holds as well.

A key kept from an earlier delivery is checked with no fetch:
`Owned.kept(keyId, actor, PublicKey.fromPem(pem), read)`, where you vouch that
the three are of one `Owned` a document confirmed. It is held to the actor's
origin alone, and says so by `isKept`: where a delivery does not hold under it,
fetch the key again before you refuse the delivery.

Nothing here sends a request: `send` is yours, and should reach only public
addresses, since every URL it is handed was named by a stranger. A refusal is
an `ActivityPubError`, whose `kind` is the same word in every language.

The `rules` a document is read by say how much is read, whether plain HTTP and
ports are taken, whether a document must name its context, and whether the
media type it is answered as is read strictly, as by default, or leniently
(`rules({ media: 'lenient' })`), taking what some servers write that RFC 9110
does not.

An activity is delivered with `outbox.delivery`, and signed by RFC 9421 with
`outbox.signMessage` or by the draft with `outbox.sign`. Where an inbox refuses
one, sign it anew with the other. Either takes a private key read with
`signing` (PEM) or `signingJwk`, from a `Secret`; `outbox.outcome` says what
the inbox's answer means. `message` reads and writes RFC 9421's fields.

A key is read by `@nightworksio/lunarlight-crypto`, and every key signs and
checks through `@nightworksio/lunarlight-crypto-rustcrypto`, as the Rust crate
does through its crypto ports. `webfinger` and `nodeinfo` ask about an account
and a server, and read and write the answers.

An id, a WebFinger URL and the URL a request is signed for are read by the
platform's WHATWG URL parser, as the Rust crate reads them by the `url` crate,
and a host name and a `(request-target)` by `@nightworksio/lunarlight-http`.
