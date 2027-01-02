# OpenID vectors

What `input` and `expect` hold for `lunarlight-openid`. The format around
them is in [`vectors/README.md`](../README.md).

## Seams

A secret scanner reads a token here as a real one, so a string may have a
seam in it, `<>`, where the scanner would otherwise match. **A runner
removes every `<>` from every string of `input` and of `expect` before it
uses them.**

The tokens are signed with RSA, ECDSA (P-256 and P-384) and Ed25519 keys
made for these vectors alone, which are test keys with no other use. Only
their public halves are here, as each vector's `jwks`. The Ed25519 key
`ed-two` signed its tokens through OpenSSL, and its private half was not
kept. A token `signed-by-nobody` is another vector's with its signature
written over.

Every token whose key is named `rfc7515` is signed with the RSA key of
RFC 7515, appendix A.2, and those whose key is named `rfc7515-ec` with the
P-256 key of its appendix A.3. That RFC publishes both private halves, so a
test may sign another with them.

A token under `HS256` is one a forger could make, with what the key set
publishes as its secret: the public key it names, or a shared key. The
access token and the code whose hashes a token of the `rfc7515` keys
carries are those of OpenID Connect Core 1.0, appendix A, which prints both
hashes for RS256.

A token's claims are read as one JSON document none of whose objects names
a key twice: of two members with one key, some readers keep the first and
others the last, so such a token is `malformed`.

A `jwks` is read as `crypto` reads a JWK set: one that is not an object with
a list of `keys` is refused as `unusable_key`, and a member it cannot read is
passed over, as RFC 7517 allows, so the other keys are still found. A token
that names a member that was passed over is refused as `unusable_key`, and
one that names no key takes the only key that was read.

## The input

Every case is under `check/`: a token, the rules it is held to, and when it
is checked.

| Key | What it holds |
|-----|---------------|
| `now` | When the token is checked. |
| `token` | The token, as it was presented. |
| `jwks` | The issuer's key set, as it publishes it. |
| `issuers`, `audiences` | Lists of one or more: the issuers that may have issued it, and the audiences it may be for. |
| `profile` | `id_token`, where it is left out, or `jwt`, a bearer token of RFC 7519 that need not carry `sub` or `iat`, though `iat` is asked for once `lifetime` is given. |
| `party` | The authorized party, `azp`, the token has to name. |
| `nonce` | The nonce the token has to carry. |
| `access_token`, `code` | Those issued with the token, which its `at_hash` and `c_hash` name where it carries them: the left half of their hash by the hash of the token's algorithm, SHA-512 for EdDSA, in base64url without padding. A token that names another, or carries one that is no text, is `wrong_claim`; one that carries none, or carries one where neither is given, is not held to it. |
| `require_hashes` | Where it is `true`, a token that carries no `at_hash` where `access_token` is given, or no `c_hash` where `code` is, is `wrong_claim` as well; it is `false` where it is left out. |
| `algorithms` | Each by its JWS name: `RS256`, `RS384`, `RS512`, `PS256`, `PS384`, `PS512`, `ES256`, `ES384` or `EdDSA`. |
| `leeway`, `max_age`, `lifetime` | Whole seconds, the leeway 60 where it is left out. |
| `fewest_rsa_bits` | The fewest bits an RSA key is taken with, which only rises: below 2041 it leaves 2041, and a key above 2041 and below it is `unfit_key`. It is a whole number to 2^53 - 1, and one of 2^32 or more is past every key there is. |
| `claims` | An object of a pattern by the claim's name; a pattern of more than 4096 bytes of UTF-8, glob's `MOST_BYTES`, matches no claim. |
| `screen` | Where it is `true`, the token is first held with no key to its form, its algorithm, its issuer, its audience and its times, and refused there where it would be, and then checked whole; a token the check accepts, the screen passes. |

Every key but `now`, `token`, `jwks`, `issuers` and `audiences` may be left
out.

## The answer

`{ "ok": { "id" } }`, where `id` is `openid:` and the SHA-256 of the token's
first two parts and the dot between them, as they were presented, in
lower-case hex.

A refusal is `{ "error": kind }`, and one for its times
`{ "error": "outside_tolerance", "timing": name }`, with the kinds and the
timings of `crates/lunarlight-openid/tables.json`.
