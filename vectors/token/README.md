# token

Short signed tokens for a purpose, with an expiry: minted, read back
against a ring of keys, spent once, and kept as the SHA-256 of
themselves; one-time codes, kept as a keyed hash; and TOTP (RFC 6238)
codes, as an authenticator app shows them. An implementation
in any language that writes and reads the form below, and answers every
case here, makes and opens the same tokens and codes as the crate.

Every token, hash, code and kept code a case expects was worked out by
Python's `hmac` and `hashlib`, and every Ed25519 signature by OpenSSL, so no case expects what
an implementation under test made itself. The Ed25519 key is RFC 8037's
appendix A.1; the P-256 key a case refuses is RFC 7515's appendix A.3. No
key here is a credential.

## The form of a token

A token is a JWT (RFC 7519) in the compact form of a JWS (RFC 7515,
section 7.1), held to RFC 8725: the header, the claims and the signature,
each in base64url, joined by `.`. A header and claims are written as JSON
with no space, their members in this order, and each text escaped as
ECMAScript's `JSON.stringify` escapes it:

```text
{"alg":"HS256","typ":"invite+jwt","kid":"2026-12"}
{"iss":…,"sub":…,"aud":…,"exp":1800086400,"iat":1800000000,"jti":"AAECAwQFBgcICQoLDA0ODw"}
```

| Member | What it is |
|--------|------------|
| `alg` | The key's: `HS256` for an HMAC key, `EdDSA` for an Ed25519 key. `Ed25519` is read as `EdDSA` is. |
| `typ` | The purpose and `+jwt`. A purpose is 1 to 64 of `A`–`Z`, `a`–`z`, `0`–`9`, `-` and `_`, and no type of a standard, below. |
| `kid` | The id of the key it is signed under, written as a purpose is. |
| `iss`, `sub`, `aud` | The issuer, the subject and the audience, each written only where the case names it: 1 to 128 bytes of UTF-8. |
| `exp`, `iat` | When it expires and when it was issued, in whole seconds since 1970-01-01T00:00:00Z, from 0 to 99 999 999 999. It expires after it is issued, and at most 34 560 000 seconds (400 days) after. |
| `jti` | 16 random bytes in base64url: 22 characters. |

The signature is the HMAC-SHA-256 (32 bytes) or the Ed25519 signature (64
bytes) of the token up to, and not including, its last `.`.

Before `+jwt`, each of these names the type a standard gives a JWT of its
own, as IANA registers them among the media types, and none of them is a
purpose, in either case of ASCII:

- `at`, `client-authentication`, `dpop`, `eat`;
- `entity-statement`, `explicit-registration-response`, `jwk-set`, `kb`;
- `logout`, `oauth-authz-req`, `provided-claims`, `resolve-response`;
- `secevent`, `statuslist`, `token-introspection`, `trust-mark`;
- `trust-mark-delegation`, `trust-mark-status-response`, `vc`, `vp`.

Base64url is RFC 4648's alphabet of section 5, without padding, and a part
is taken only as it is written: a character outside the alphabet, an `=`,
a length no bytes have and a bit set past the last byte are each
`malformed`.

So a token has one text and one hash. Its header and its claims are signed
as they are written, and no second signature holds for them: one of
Ed25519 whose second half is not below the group's order holds for nothing
(RFC 8032, section 5.1.7).

## What is read of a token

A reader takes the members in any order and passes over one it does not
know, in the header and in the claims. A header, or claims, in which an
object names a member twice, however deep, is `malformed`, since one reader
keeps the first of the two and another the last.

A claim that is there holds what it is, or the token is `malformed`,
`null` among the rest:

- `exp`, `iat` and `jti` are there;
- a time is a number that is whole by its value, so that `1.8e9` is one,
  within the bounds above, and so is `nbf`, where it is there;
- `iss`, `sub` and `jti` are each a text of 1 to 128 bytes, and `aud` is
  one, or a list of them.

A token is at most 4096 bytes; a longer text is `malformed` before any of
it is decoded. A header that is no JSON object, or whose `kid` is no text,
is `malformed` too.

## Finding a token

A token is a JWT, so every secret scanner that knows a JWT finds one, and
no pattern of its own is needed. `lunarlight-redact` withholds it as the
shape `jwt`.

## Reading a token

A token is read in this order, and refused at the first step it fails:

1. what is expected: the purpose is one as above, else `bad_purpose`,
   and the issuer and the audience, where the case names them, are 1 to
   128 bytes, else `bad_issuer` and `bad_audience`;
2. the form above, but for its claims: `malformed`;
3. the key id among the keys: `unknown_key`, and so for a header with no
   `kid`;
4. the algorithm, which is that key's: `wrong_algorithm` for any other
   `alg`, for none, and for a header with a `crit`;
5. the signature, by that key: `bad_signature`, without asking a verifier
   where it is not as long as that key's is;
6. the type, compared byte for byte with the one of the purpose expected:
   `wrong_purpose`;
7. the claims above: `malformed`;
8. the issuer, where the case names one, compared byte for byte:
   `wrong_issuer`, also where the token names none;
9. the audience: `wrong_audience` where the case names one the token does
   not, and where the token names any and the case none;
10. the time: with `now` its whole second, rounded down, and the leeway in
    whole seconds (60 where the case names none, and 34 560 000 where it
    names more), `not_yet_valid` where `now + leeway < iat`, or where it
    is less than an `nbf`, and `expired` where `now >= exp + leeway`;
11. in `once/`, the store: `already_used` where the write was not the
    first.

A token that holds is kept, where it is spent once, until `exp + leeway`,
its `until`.

A token's hash is `sha256:` and the 64 lowercase hex digits of the SHA-256
of its UTF-8. A kept hash in capitals, without the prefix or of another
length is `bad_hash`. A store that keeps the digits alone is read by a call of
its own, to which the prefix is `bad_hash`.

## One-time codes

A code is 6 digits unless a case names `digits`, from 6 to 10. It is drawn
from 8 bytes at a time, read as a big-endian unsigned number `n`.

With `codes` ten to the power of the digits, and `whole` the largest
multiple of `codes` that is at most 2^64 − 1, a draw with `n < whole`
gives the code `n mod codes`, written in decimal with leading zeros to the
digits; a draw with `n >= whole` is put back and the next 8 bytes are
drawn. Four draws put back, or fewer than 8 bytes to draw, are `unrandom`.

The kept code is `hmac-sha256:` and the 64 lowercase hex digits of the
HMAC-SHA-256, under the key, of the bytes of `lunarlight-token-code` and a
line feed, the purpose, a line feed, the code, a line feed and the
subject's UTF-8.

The purpose is a name as a token's is, and the subject 1 to 128 bytes of
UTF-8. A presented code holds where it is exactly as many ASCII digits as
the codes have and its kept code, worked out the same way, is the one
kept; any other text holds nothing and is no error.

## TOTP

A TOTP code (RFC 6238) is worked out from a secret and a step: the number
of 30-second steps since 1970. It is the HMAC-SHA-1, under the secret, of
the step as eight big-endian bytes; the low four bits of the tag's last
byte are an offset, the four bytes of the tag from it are read as a
big-endian number with its top bit cleared, and the code is that number's
remainder by ten to the power of the digits, written with leading zeros.

A code is 6 digits unless a case names `digits`, from 6 to 8; any other
count is `bad_digits`. The cases of `rfc-6238-…` are RFC 6238's appendix
B for SHA-1, its secret the ASCII of `12345678901234567890`.

The secret is base32 (RFC 4648) of 16 to 64 bytes. It is written in
capitals without padding, and read in either case, with spaces anywhere
and `=` only at its end. Text with any other character, a last letter
that carries bits past the last whole byte, or a length of letters that
leaves five bits or more is `bad_secret`, and so is a secret of fewer than
16 or more than 64 bytes.

A presented code holds at a step where it is exactly as many ASCII digits
as the codes have and is the code of that step, among the step of `now`
and the step either side, and the step is past `after` where a case names
one. The answer is the latest step it holds at, or `null`; any other text
holds nothing and is no error.

A step, the `step` of a code or the `after` of a check, is a whole number
from 0 to 2^53 − 1, the largest every language holds exactly. Any other
value is `bad_step`: one below zero, in part, past the last, written as
text or as `null`. It is refused, never read as no step taken, so a code
taken once is not taken again by a step written another way.

An authenticator app reads the secret from an `otpauth://` address, which
no standard defines and every app reads alike: `otpauth://totp/`, the
issuer, a `:` and the account, then the query `secret` in base32,
`issuer`, `algorithm=SHA1`, `digits` and `period=30`, in that order.

Each byte of a name but the unreserved ones of RFC 3986 (section 2.3) is
escaped in capitals, a space as `%20`. A name is 1 to 128 bytes of UTF-8
with no `:` in it, or it is `bad_label`.

## The cases

Times are RFC 3339 in UTC, and an answer writes each to the second, as
`2027-01-15T08:00:00Z`. A key is `{ "id", "jwk" }`: an `oct` JWK is an
HMAC key, its bytes `k`; an `OKP` JWK on `Ed25519` is an Ed25519 key, its
private half where it signs and its public half where it reads.

- `mint/…`: `input` is `{ "signing", "purpose", "lasts", "subject",
  "issuer", "audience", "now", "nonce" }`: the key that signs, the
  purpose, how many seconds the token lasts, the subject, the issuer and
  the audience where there is one, the time the clock reads, and in hex
  the bytes the implementation draws for the `jti`. `expect` is
  `{ "ok": { "token", "hash", "issued", "expires" } }`. The errors, in the
  order they are asked: of the key, `bad_key_id` for an id that is not a
  name, `weak_key` for a shared key shorter than 32 bytes and `wrong_key`
  for a key that is neither shared nor Ed25519; then `bad_purpose`;
  `bad_lasts` for less than a second or more than 400 days; `bad_subject`
  for an empty one or one longer than 128 bytes, and `bad_issuer` and
  `bad_audience` alike; `bad_time` for a clock
  before 1970, or so late that the token would expire past
  99 999 999 999; and `unrandom` where fewer than 16 bytes are drawn.
- `read/…`: `input` is `{ "keys", "token", "purpose", "issuer",
  "audience", "now", "leeway" }`: the keys in the order they are added,
  the token, the purpose expected, the issuer and the audience where they
  are, the time the clock reads, and the leeway in seconds where it is not
  60. `expect` is `{ "ok": { "key_id", "purpose", "issued", "expires",
  "subject", "issuer", "hash", "until" } }`, the subject and the issuer
  `null` where there is none, or one of the errors above. Of the keys: `bad_key_id` for an id that is
  not a name or that two keys have, `weak_key` and `wrong_key`, asked
  before the token is.
- `once/…`: as `read/`, and `written`, whether the caller's store took the
  token's hash as the first to write it. `expect` is as `read/`'s, or
  `already_used` where it did not; a token is read before its use is.
- `hash/of/…`: `input` is `{ "token" }`, and `expect` is `{ "ok": "<its
  hash>" }`.
- `hash/read/…`: `input` is `{ "written", "token" }`, a kept hash and a
  presented token. `expect` is `{ "ok": true }` where the hash is the
  token's, `{ "ok": false }` where it is not, or `bad_hash`.
- `hash/hex/…`: as `hash/read/`, with `hex` in the place of `written`: the
  64 digits without the prefix.
- `random/…`: `input` is `{ "drawn" }`, in hex the bytes the
  implementation draws, and `expect` is `{ "ok": { "token", "hash" } }`:
  32 of them in base64url and their hash, or `unrandom` where fewer are
  drawn.
- `code/mint/…`: `input` is `{ "key", "purpose", "subject", "digits",
  "drawn" }`: an `oct` JWK of 32 bytes or more, the purpose, the subject,
  the digits where they are not 6, and in hex the bytes the
  implementation draws. `expect` is `{ "ok": { "code", "kept" } }`. The
  errors, in the order they are asked: `weak_key` for a key shorter than
  32 bytes, `bad_digits` for fewer than 6 or more than 10, `bad_purpose`,
  `bad_subject` for an empty one or one longer than 128 bytes, and
  `unrandom`.
- `code/holds/…`: `input` is `{ "key", "purpose", "subject", "digits",
  "kept", "presented" }`, the kept code as it was written and the code a
  person typed. `expect` is `{ "ok": true }` where it holds, `{ "ok":
  false }` where it does not, or, in the order they are asked,
  `weak_key`, `bad_digits`, `bad_kept` for a kept code that is not
  `hmac-sha256:` and 64 lowercase hex digits, `bad_purpose` and
  `bad_subject`.
- `totp/code/…`: `input` is `{ "secret", "digits", "step" }`, the secret
  in base32, the digits where they are not 6, and the step. `expect` is
  `{ "ok": "<the code>" }`, or `bad_secret` and then `bad_digits`.
- `totp/check/…`: `input` is `{ "secret", "digits", "now", "presented",
  "after" }`, `after` where a step was taken before. `expect` is `{ "ok":
  <the step> }` where the code holds, `{ "ok": null }` where it does
  not, or `bad_secret` and then `bad_digits`.
- `totp/base32/…`: `input` is `{ "secret" }`, as a person may type it.
  `expect` is `{ "ok": "<the secret as it is written>" }`, or
  `bad_secret`.
- `totp/uri/…`: `input` is `{ "secret", "digits", "issuer", "account" }`,
  the digits where they are not 6. `expect` is `{ "ok": "<the address>"
  }`, or `bad_secret`, `bad_digits` and `bad_label`, in that order. Each
  address was written by Python's `urllib.parse.quote`.
