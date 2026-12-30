# Webhook vectors

What `input` and `expect` hold for `lunarlight-webhook`. The format around
them is in [`vectors/README.md`](../README.md).

## Seams

A secret scanner reads a key or a token here as a real one, so a string may
have a seam in it, `<>`, where the scanner would otherwise match. **A runner
removes every `<>` from every string of `input` and of `expect` before it uses
them.**

Every key is either invented or printed in a vendor's public documentation,
and [`.docs/webhook-vendors.md`](../../.docs/webhook-vendors.md) says which.
Check a new one with `gitleaks dir vectors/webhook`.

The tokens of the `openid` and `id_token` vectors are signed with RSA, ECDSA
(P-256 and P-384) and Ed25519 keys made for these vectors alone, which are
test keys with no other use. Only their public halves are here, as each
vector's `jwks`. The Ed25519 key `ed-two` signed its tokens through OpenSSL,
and its private half was not kept. A token `signed-by-nobody` is another
vector's with its signature written over.

The tokens of the `bot_framework` vectors, and every token whose key is
named `rfc7515`, are signed with the RSA key of RFC 7515, appendix A.2, and
those whose key is named `rfc7515-ec` with the P-256 key of its appendix A.3.
That RFC publishes both private halves, so a test may sign another with them.

A token under `HS256` is one a forger could make, with what the key set
publishes as its secret: the public key it names, or a shared key. The access
token and the code whose hashes a token of the `rfc7515` keys carries are
those of OpenID Connect Core 1.0, appendix A, which prints both hashes for
RS256.

A token's claims, a key set and a body a field is carried in are each
read as one JSON document none of whose objects names a key twice: of two
members with one key, some readers keep the first and others the last, so
such a token or body is `malformed`, and such a key set `unusable_key`.

A `jwks` is read as `crypto` reads a JWK set: one that is not an object with
a list of `keys` is refused as `unusable_key`, and a member it cannot read is
passed over, as RFC 7517 allows, so the other keys are still found. A token
that names a member that was passed over is refused as `unusable_key`, and
one that names no key takes the only key that was read.

## The input

| Key | What it holds |
|-----|---------------|
| `vendor` | The vendor's name in the catalogue. |
| `scheme` | In place of `vendor`, a scheme the caller describes: `{ "kind": "body", "header", "prefix", "hash", "encoding" }`, `{ "kind": "stamped", "header", "label" }` or `{ "kind": "token", "header" }`. A stamped scheme's `label` names its signatures, and is `v1` where it is left out. |
| `headers` | A list of `[name, value]`, because a header may come twice. |
| `body`, or `body_base64` | The body, as text or as bytes. |
| `keys` | A list of `{ "secret", "id" }`. `id` may be left out. |
| `now` | When the delivery was received. |
| `method`, `url` | How it was sent, for a vendor that signs that. |
| `tolerance` | Where it is present, how far, in whole seconds, the scheme's signed time is accepted from `now` in place of its own tolerance: a number, taken whole with its fraction dropped, none below 0, and 1200, twenty minutes, past it, however far. A scheme that signs no time is the same with any. |
| `most_signatures` | Where it is present, the most signatures the delivery may carry: one that carries more of those the scheme reads, those of another version passed over, is `malformed`, before any is read. It is a number, taken whole with its fraction dropped, as 1 below 1, and as 16 past 16, however far. Where it is left out, the first 16 are tried and the rest passed over. |
| `seen` | Where it is present, the delivery is also asked to be new, of a store that has seen these ids. |
| `openid` | In place of `vendor` and `keys`, `{ "jwks", "audience", "email" }`: the delivery carries Google's signed token. |
| `bot_framework` | In place of `vendor` and `keys`, `{ "cloud", "app_id", "channel", "jwks" }`: the delivery carries, in its one `Authorization`, the token Microsoft's Bot Framework sends with an activity a channel posts to the bot `app_id`. `cloud` is `public`, where it is left out, whose issuer is `https://api.botframework.com`, or `us_government`, whose issuer is `https://api.botframework.us`. `jwks` is the framework's key set as it publishes it, and the token is checked with those of its keys whose `endorsements` list names `channel`, compared as it is written: a token that names a key endorsed for other channels alone, or for none, is `unknown_key`. It is held as a bearer token of RFC 7519 the cloud's issuer issued for `app_id`, that need carry neither `sub` nor `iat`, signed with `RS256` alone, its times held give or take 300 seconds. The Bot Connector sends one token with every activity while it lasts, about an hour, so its id is no delivery's, and no such vector asks it to be new: a replay is told by the activity's own `id`. |
| `endorsement` | In place of everything else, `{ "jwks", "channel" }`: the Bot Framework's key set as it publishes it, sorted by whether each key is endorsed for `channel`, as `bot_framework` sorts it. |
| `sign` | In place of everything else, a delivery to sign: `{ "vendor" or "scheme", "key", "body" or "body_base64", "at", "id", "method", "url" }`, with `vendor`, `scheme`, the body, `method` and `url` as above. `key` is a shared key, `{ "secret", "id" }`, its `id` left out where it has none, `at` is when it is signed, and `id` is the delivery's own; `id`, `method` and `url` may be left out. |
| `id_token` | In place of everything but `now` and `seen`, an ID token and the rules it is held to: `{ "token", "jwks", "issuers", "audiences", "profile", "party", "nonce", "access_token", "code", "require_hashes", "algorithms", "leeway", "max_age", "lifetime", "fewest_rsa_bits", "claims", "screen" }`. `issuers` and `audiences` are lists of one or more; the rest may be left out. `profile` is `id_token`, where it is left out, or `jwt`, a bearer token of RFC 7519 that need not carry `sub` or `iat`, though `iat` is asked for once `lifetime` is given. `leeway`, `max_age` and `lifetime` are whole seconds, the leeway 60 where it is left out. `fewest_rsa_bits` is the fewest bits an RSA key is taken with, which only rises: below 2041 it leaves 2041, and a key above 2041 and below it is `unfit_key`. It is a whole number to 2^53 - 1, and one of 2^32 or more is past every key there is. `algorithms` names each by its JWS name: `RS256`, `RS384`, `RS512`, `PS256`, `PS384`, `PS512`, `ES256`, `ES384` or `EdDSA`. `access_token` and `code` are those issued with the token, which its `at_hash` and `c_hash` name where it carries them: the left half of their hash by the hash of the token's algorithm, SHA-512 for EdDSA, in base64url without padding. A token that names another, or carries one that is no text, is `wrong_claim`; one that carries none, or carries one where neither is given, is not held to it. Where `require_hashes` is `true`, a token that carries no `at_hash` where `access_token` is given, or no `c_hash` where `code` is, is `wrong_claim` as well; it is `false` where it is left out. `claims` is an object of a pattern by the claim's name; a pattern of more than 4096 bytes of UTF-8, glob's `MOST_BYTES`, matches no claim. Where `screen` is `true`, the token is first held with no key to its form, its algorithm, its issuer, its audience and its times, and refused there where it would be, and then checked whole; a token the check accepts, the screen passes. |

## The answer

`{ "ok": { "proof", "id", "key", "digest" } }`. `proof` is `signed` where the
vendor signed the body, and `presented` where a credential came with it and
nothing signs it. `id` is `<scheme>:<id>`, with the id the vendor signed or
else the SHA-256 of everything it signed, in hex. It is `null` where nothing
was signed. An ID token's, and a Bot Framework token's, is `openid:` and the
SHA-256 of its first two parts and the dot between them, as they were
presented.

`key` is the `id` of the key that held, `null` where it has none. `digest` is
the SHA-256 of the body, in lower-case hex, signed or not, so that a reader
holds what it reads to what was checked. A token, of `openid`, `bot_framework`
or `id_token`, covers no body and is checked with a key set, so both are
`null`.

An `endorsement` vector's answer is
`{ "ok": { "endorsed", "passed_over" } }`, or `unusable_key` where
`bot_framework` would refuse the set. `endorsed` is the `kid` of each key
endorsed for the channel that was read, in the order the set lists them,
`null` for one that names none; a key that cannot be read is passed over.

`passed_over` is the `kid` of each key that is not endorsed for the channel,
a text, each once in the order the set lists them, and none that a key
endorsed for it names too: a token that names one is refused as one that
names no key the set publishes is, and the caller tells the two apart by it.

A `sign` vector's answer is `{ "ok": [[name, value], ...] }`, the headers
that sign the delivery in the order they are written, or the kind of the
refusal to sign. Every header written, the id, the key's id and a described
scheme's header, prefix and label included, is held to `http`'s rule of a
header: a value with a line break or another control character but a tab, or
a space or a tab at either end, or a name that is no token, is `unwritable`.

An id that is empty or holds a full stop is `no_id` first.

An error's kind is the name of the refusal in `snake_case`.

An `outside_tolerance` names the time it is about as `timing`, beside its
kind: `expired` and `issued_ahead` for a time a scheme signs that is past or
ahead of the tolerance.

For a token they are, in the order they are asked: `no_expiry`, `no_issue`
or `not_whole` for a time it lacks or does not write as a whole number of
seconds from 1970 to 2^53 - 1 (read by its value, so `1.0` is a time and
`-1` is not), then `expired`, `not_yet` for an `nbf` ahead, `issued_ahead`,
`backward` for an expiry before the issue, and `too_long` for a lifetime
longer than `lifetime`.

A token signed with an algorithm that is not accepted is `algorithm`, one
whose header marks a member `crit` is `critical`, and one whose key is not
for its algorithm, or is shorter than `fewest_rsa_bits`, is `unfit_key`.
