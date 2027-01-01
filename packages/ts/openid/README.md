# @nightworksio/lunarlight-openid

Checks an OpenID Connect ID token, from a CI run, a sign-in or a service,
against the rules you state, with WebCrypto alone: in Node, in a browser and
in a Cloudflare Worker.

An issuer's keys and the token are read by `@nightworksio/lunarlight-crypto`,
as a JWK set that passes over a key it cannot read and as a JWS, and every
signature is checked by `@nightworksio/lunarlight-crypto-rustcrypto`. It
answers as the Rust crate `lunarlight-openid` does, and the shared vectors in
`vectors/openid` hold both to that.

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { checkIdToken } from '@nightworksio/lunarlight-openid';
import { Secret } from '@nightworksio/lunarlight-secret';

const token = await checkIdToken({
    token: Secret.of(bearer),
    jwks: await keysOf(issuer), // yours to fetch and keep
    clock: systemClock,
    issuers: ['https://token.actions.githubusercontent.com'],
    audiences: ['https://hooks.example.com'],
    claims: { repository: 'my-org/*', ref: 'refs/heads/main' },
});
```

## The checks

It is checked in this order:

1. its signature, with `algorithms` of `ALGORITHMS` (RS256, RS384, RS512,
   PS256, PS384, PS512, ES256, ES384 and Ed25519, as the crypto package names
   them: `'RsaPkcs1Sha256'` and so on) and a key of the type its algorithm
   names, one the token names that the set passed over being `unusable_key`;
2. its issuer;
3. its audiences: each one has to be accepted, and a token for several names
   its party, `azp`;
4. its times give or take `leeway` (`LEEWAY`, 60 seconds, unless given), and
   `maxAge` against `auth_time`;
5. the `nonce`;
6. the `accessToken` and the `code` issued with it, where it names them by
   `at_hash` and `c_hash` (the left half of their hash by its algorithm's,
   SHA-512 for Ed25519), or lacks the hash of either where `requireHashes` is
   `true`;
7. last, each claim's pattern, cut at each `/`, where `*` stands for any run
   of characters and `?` for any one.

`profile: 'jwt'` holds a bearer token of RFC 7519 instead, which need name
neither `sub` nor `iat`; `iat` is still asked for once a `lifetime` is given.
`fewestRsaBits` raises the fewest bits an RSA key is taken with, from
`FEWEST_RSA_BITS`.

The issuer's keys are yours to fetch and keep. They change every few weeks,
so `unknown_key` is the sign to fetch them again, and not more than once in a
while: anyone can name a key that does not exist.

## Screening

`screenIdToken` holds a token to its form, its algorithm, its issuer, its
audience and its times with no key, and answers its issuer and the `keyId`
its header names. A caller that fetches keys for each token refuses a token
that cannot pass before it fetches any.

Nothing it answers is proven, and it tells whoever presents a forged token
which of those rules it passes. It never asks the nonce, how long ago the
user signed in, or the claims' patterns.

## What a token shows

A refusal is a `Refused`, whose `kind` is the same word in every language,
with `timing` for a time that is not accepted and `what` for the token's form
or the claim that is wrong. Answer each the same way, such as with a 401, and
keep the kind for your log. `wrong_claim` names the claim, never its value.

The `IdToken` it answers shows its issuer, its `id` and its `until`, and
nothing it says of whom: ask `subject()` and `claim(name)`. The token, the
nonce, the access token and the code are each a `Secret` of
`@nightworksio/lunarlight-secret`, so a check that is logged shows
`[REDACTED]` where they are.

## Taking a token once

A token is presented again and again until it expires. Its `id` is
`openid:` and the SHA-256 of what it signs, in hex, and its `until` the last
instant it is accepted: a caller that takes a token once keeps the id until
then, and refuses it a second time.

The webhook package does that as it takes a delivery once:
`verifiedToken(token)` of `@nightworksio/lunarlight-webhook` is the delivery
`once` takes.

## The wasm module

The Rust crate, built as `@nightworksio/lunarlight-wasm` with `openid`, is
the engine wherever it can be loaded. Hand it over once, started:

```ts
import { requireWasm, useWasm } from '@nightworksio/lunarlight-openid';

await useWasm(import('@nightworksio/lunarlight-wasm')); // true where it is used

// Or, where the package's own code must never answer in its place:
await requireWasm(import('@nightworksio/lunarlight-wasm'));
```

From then on `checkIdToken` and `screenIdToken` hand their work to the
module, with the same arguments, answers and refusals. `screenIdToken` stays
synchronous: it reads no key, and is answered before one is fetched.

A module that is missing, not started, built without openid, or of another
version than this package (as its `versions()` says) is refused, and the
package's own code answers: `whyNot()` says which of those it was.

A module that breaks off where it panicked is asked nothing more: that call and
every later one throws an error of the kind `fault`, until a module started
anew is handed over, and `whyNot()` says so.

With `requireWasm(module)`, or `useWasm(module, { required: true })`, the
package's own code never answers in the module's place, for as long as the
package is loaded: a call that finds no module in use throws a
`ModuleRequired`, whose `kind` is `module_required`.

## Times

A time is one the Rust crate's clock names, from the year -9999 to the year
9999: a time a clock tells outside them, or one that is no time, is read as
the earliest of them. A token that expires past them is accepted until the
last of them.

A token's times are whole seconds, and the time a clock tells is read as the
whole second it is in, rounded down, before 1970 too.

## JSON

A token's claims are read as the Rust crate reads them. A token one of whose
objects names a key twice is `malformed`: of two members with one key, some
readers keep the first and others the last.
