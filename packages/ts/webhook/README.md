# @nightworksio/lunarlight-webhook

Verifies that a webhook delivery is from the vendor it says it is from, with
WebCrypto alone: in Node, in a browser and in a Cloudflare Worker.

An issuer's keys and a signed token are read by
`@nightworksio/lunarlight-crypto`, as a JWK set that passes over a key it
cannot read and as a JWS, and every signature is made and checked by
`@nightworksio/lunarlight-crypto-rustcrypto`, Ed25519 as strictly as the Rust
crate. It answers as the Rust crate `lunarlight-webhook` does, and the shared
vectors in `vectors/webhook` hold both to that.

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { Refused, once, verify } from '@nightworksio/lunarlight-webhook';

const verified = await verify('stripe', {
    headers: request.headers,
    body: new Uint8Array(await request.arrayBuffer()),
    keys: [{ secret: Secret.named('STRIPE_SIGNING_SECRET', env.STRIPE_SIGNING_SECRET) }],
    clock: systemClock,
});
await once(verified, store, new Date(Date.now() + 86_400_000));
```

The time is read through the `Clock` of `@nightworksio/lunarlight-clock` you
hand over, once a signature holds and only where the vendor signs a time: a
delivery a queue gets to later is judged by a clock stopped at when it was
received, a `StoppedClock`.

A delivery is held to its vendor's tolerance of a signed time, five minutes
for most. `tolerance` sets your own, in seconds, from none to `MOST_TOLERANCE`
(twenty minutes): one past it is the most, and a scheme that signs no time is
the same with any.

The first `MOST_SIGNATURES` (16) signatures a delivery carries are tried and
the rest passed over, as a receiver that does not know how many its senders
send is asked to; `mostSignatures` refuses one that carries more than you
allow as `malformed`, before any is read.

`once` remembers a delivery before you handle it, so its sender's next attempt
is a replay. Where handling fails before anything it did was kept, `release`
forgets it, through the store's `release(id)`, and the next attempt is
accepted:

```ts
import { release } from '@nightworksio/lunarlight-webhook';

try {
    await handle(verified);
} catch (error) {
    await release(verified, store);
    throw error;
}
```

A refusal is a `Refused`, whose `kind` is the same word in every language.
Answer each the same way, such as with a 401, and keep the kind for your log.

A key is a `Secret` of `@nightworksio/lunarlight-secret`, so a delivery that
is logged, thrown inside an error or written as JSON shows `[REDACTED]` where
its keys are. What is no `Secret`, a plain string included, is no key, and the
delivery is refused as `unusable_key`.

## Signing

`sign` is the sending side: the headers that sign a delivery as the vendor of
its scheme would, which `verify` accepts with the same key at the same time.
A tool that sends webhooks of its own signs them with a general scheme, such
as `{ kind: 'stamped', header }` or `standard_webhooks`; a test signs one as a
vendor would.

```ts
import { Secret } from '@nightworksio/lunarlight-secret';
import { sign } from '@nightworksio/lunarlight-webhook';

const headers = await sign(
    { kind: 'stamped', header: 'x-acme-signature' },
    { secret: Secret.named('ACME_SIGNING_SECRET', env.ACME_SIGNING_SECRET) },
    { body, at: new Date() },
);
```

A scheme that signs an id, such as Standard Webhooks, is given it as `id`,
and one that signs the address as `sent`.

A scheme that signs with Ed25519 takes a `PrivateKey`, made of the PEM of its
PKCS#8 as a `Secret` and the `id` its signature covers where it covers one,
and read when it is made: one that cannot be read is refused there with a
`KeyError` of `@nightworksio/lunarlight-crypto`. A refusal to sign is an
`Unsigned`, whose `kind` is the same word in every language, and which names
no key.

## ID tokens

`checkIdToken` checks an OpenID Connect ID token, from a CI run, a sign-in or
a service, against the rules you state, with the issuer's keys you fetched:

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { checkIdToken, once } from '@nightworksio/lunarlight-webhook';

const token = await checkIdToken({
    token: Secret.of(bearer),
    jwks: await keysOf(issuer), // yours to fetch and keep
    clock: systemClock,
    issuers: ['https://token.actions.githubusercontent.com'],
    audiences: ['https://hooks.example.com'],
    claims: { repository: 'my-org/*', ref: 'refs/heads/main' },
});
await once(token.verified, store, new Date(Date.now() + 3_600_000));
```

It is checked in this order:

1. its signature, with `algorithms` of `TOKEN_ALGORITHMS` (RS256, RS384,
   RS512, PS256, PS384, PS512, ES256, ES384 and Ed25519, as the crypto package
   names them: `'RsaPkcs1Sha256'` and so on) and a key of the type its
   algorithm names, one the token names that the set passed over being
   `unusable_key`;
2. its issuer;
3. its audiences: each one has to be accepted, and a token for several names
   its party, `azp`;
4. its times give or take `leeway` (60 seconds unless given), and `maxAge`
   against `auth_time`;
5. the `nonce`;
6. the `accessToken` and the `code` issued with it, where it names them by
   `at_hash` and `c_hash` (the left half of their hash by its algorithm's,
   SHA-512 for Ed25519), or lacks the hash of either where `requireHashes` is
   `true`;
7. last, each claim's pattern, cut at each `/`, where `*` stands for any run
   of characters and `?` for any one.

The refusals `wrong_nonce`, `stale_sign_in` and `wrong_claim` are its own;
`wrong_claim` names the claim, never its value. The `IdToken` it answers shows
its issuer, and nothing it says of whom: ask `subject()` and `claim(name)`.

## The Bot Framework

`verifyBotFramework` checks the token Microsoft's Bot Framework sends with an
activity a channel, such as Teams, posts to a bot, under the framework's rules:

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import {
    BOT_FRAMEWORK_CLOUDS,
    SERVICE_URL,
    verifyBotFramework,
} from '@nightworksio/lunarlight-webhook';

const token = await verifyBotFramework({
    headers: request.headers,
    clock: systemClock,
    jwks: await keysOf(BOT_FRAMEWORK_CLOUDS.public.metadata), // yours to fetch and keep
    channel: 'msteams',
    appId: 'b07f0000-1111-2222-3333-444455556666',
});
const service = token.claim(SERVICE_URL); // the activity's own `serviceUrl` has to be this
```

The token is the bearer token of the delivery's one `Authorization`, checked
with the keys of the set whose `endorsements` name the channel alone, so a key
that signs for another channel vouches for nothing posted here
(`unknown_key`).

It is held as a bearer token the cloud's issuer issued for the bot (`cloud`
is `public` unless it is `us_government`), signed with RS256 alone, its times
give or take five minutes. Its `serviceurl` claim, `SERVICE_URL`, is written
in lower case, as the Bot Connector writes it.

`botFrameworkEndorsement(jwks, channel)` names the keys of the set endorsed for
the channel and the ids of those it publishes for other channels alone. A
token refused as `unknown_key` whose `keyId`, as `screenIdToken` reads it, is
one of those (`passesOver(keyId)`) is signed with a key the framework does
not let the channel use, and fetching the set again changes nothing; any other
may be signed with a key it has yet to publish.

The Bot Connector sends one token with every activity while it lasts, about an
hour, so the token's id is no delivery's: `once` would refuse every activity
after the first. Tell a replay by the activity's own `id`.

## The wasm module

The Rust crate, built as `@nightworksio/lunarlight-wasm`, is the engine
wherever it can be loaded. Hand it over once, started:

```ts
import { requireWasm, useWasm } from '@nightworksio/lunarlight-webhook';

await useWasm(import('@nightworksio/lunarlight-wasm')); // true where it is used

// Or, where the package's own code must never answer in its place:
await requireWasm(import('@nightworksio/lunarlight-wasm'));
```

From then on `verify`, `verifyToken`, `checkIdToken`, `screenIdToken`,
`verifyBotFramework`, `botFrameworkEndorsement`, `once`, `release` and `sign`
hand their work to the module, with the same arguments, answers and refusals,
and they stay `async`: the module answers at once, and the package's own code
waits on WebCrypto.

A module that is missing, not started, built without the verifier, or of
another version than this package (as its `versions()` says) is refused, and
the package's own code answers: `whyNot()` says which of those it was, in
words for a log, so a version that slipped is seen. The call made last
decides, whichever settles first.

Checking an ID token and signing are parts of the module a build may leave out:
a Worker that verifies vendors' deliveries builds it with `webhook` and without
`webhook-id-token` and `webhook-sign`, and carries no rules of an ID token and
no signer.

With such a module `verify` and the rest use it, and `checkIdToken`,
`screenIdToken`, `verifyBotFramework`, `botFrameworkEndorsement` and `sign`
answer with the package's own code, to the same tokens and headers;
`whyNotCheckingIdTokens()` and `whyNotSigning()` say why. `screenIdToken` stays
synchronous either way: it reads no key, and is answered before one is fetched.

`once` and `release` hand the module the delivery it verified. A `Verified` that
the module did not make, such as one written out by hand or a token the
package's own code checked, is accepted by the package's own code, which answers
the same. An `until` that is no time is refused, as a `TypeError`, with or
without the module.

`requireWasm(module)`, or `useWasm(module, { required: true })`, requires the
module from then on, for as long as the package is loaded, so the package's
own code never answers in its place. It rejects with a `ModuleRequired` where
the verifier is refused, and every later call that finds no verifier in use
throws one.

Checking an ID token and signing are required too; where the module leaves
one out it is not refused for that, and the calls of that part throw a
`ModuleRequired` instead of answering with the package's own code. Its `kind`
is `module_required`, and its message says why no module is in use.

A time is one the Rust crate's clock names, from the year -9999 to the year
9999, with or without the module: a time a clock tells outside them, or one
that is no time, is read as the earliest of them, which is outside every
tolerance, and an `until` outside them as the nearest. A token that expires
past them is accepted until the last of them.

A token's times are whole seconds, and the time a clock tells is read as the
whole second it is in, rounded down, before 1970 too. The module is handed
the time with the request, so with it the clock is read once, as the request
is made.

## Headers

`headers` is any list of `[name, value]` pairs, and a header that comes twice
is two pairs. A signature header that comes twice is refused as `repeated`,
because the two copies could each be judged by a different reader.

A WHATWG `Headers`, as `fetch` and Workers give it, has already joined the
copies of a header into one value with a comma and a space between them.
Passed one, a signature that came twice is refused as `malformed` or
`wrong_signature`, and not as `repeated`. Where the kind matters, pass the
pairs as they arrived.

## JSON

A body or a token that is JSON is read as the Rust crate reads it. What it
refuses is refused here too, where `JSON.parse` would take it: lists and
objects more than 127 deep, half of a surrogate pair, and a number past the
largest there is.

## Ed25519

An Ed25519 signature is checked by `ed25519Verifies` of
`@nightworksio/lunarlight-crypto-rustcrypto`, as strictly as the Rust crate
checks it: a key or a signature's `R` of small order, or one written with a
coordinate that is not reduced, is refused before the runtime's WebCrypto is
asked the equation.

The Rust crate asks the equation without the cofactor, and RFC 8032 lets a
verifier ask it with the cofactor or without. A runtime that asked it with
would answer differently only for a signature whose `R`, or a key, has a
part of small order added to it, which no honest signer makes; the key is
the vendor's, so only a vendor could. No vector holds such a signature.
