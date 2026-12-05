# @nightworksio/lunarlight-webhook

Verifies that a webhook delivery is from the vendor it says it is from, with
WebCrypto alone: in Node, in a browser and in a Cloudflare Worker. It answers
as the Rust crate `lunarlight-webhook` does, and the shared vectors in
`vectors/webhook` hold both to that.

```ts
import { Refused, once, verify } from '@nightworksio/lunarlight-webhook';

const verified = await verify('stripe', {
    headers: request.headers,
    body: new Uint8Array(await request.arrayBuffer()),
    keys: [{ secret: env.STRIPE_SIGNING_SECRET }],
    now: new Date(),
});
await once(verified, store, new Date(Date.now() + 86_400_000));
```

A refusal is a `Refused`, whose `kind` is the same word in every language.
Answer each the same way, such as with a 401, and keep the kind for your log.

## Headers

`headers` is any list of `[name, value]` pairs, and a header that comes twice
is two pairs. A signature header that comes twice is refused as `repeated`,
because the two copies could each be judged by a different reader.

A WHATWG `Headers`, as `fetch` and Workers give it, has already joined the
copies of a header into one value with `, ` between them. Passed one, a
signature that came twice is refused as `malformed` or `wrong_signature`, and
not as `repeated`. Where the kind matters, pass the pairs as they arrived.

## JSON

A body or a token that is JSON is read as the Rust crate reads it. What it
refuses is refused here too, where `JSON.parse` would take it: lists and
objects more than 127 deep, half of a surrogate pair, and a number past the
largest there is.

## A known difference

An Ed25519 signature is checked by WebCrypto, which asks the equation of the
signature exactly. The Rust crate asks it up to a point of small order, as
the specification allows. The two answer differently only for a signature
whose `R`, or a key, has a part of small order added to it, which no honest
signer makes; the key is the vendor's, so only a vendor could. No vector holds
such a signature, since the two answers cannot be made the same.
