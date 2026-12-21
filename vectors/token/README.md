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

A token is eight parts of URL-safe ASCII joined by `.`:

```text
llt1.<key id>.<purpose>.<issued>.<expires>.<nonce>.<subject>.<signature>
```

| Part | What it is |
|------|------------|
| `llt1` | The version: `llt` and the version's digits. A first part of `llt` and one or more digits other than `1` is a token of another version, `unknown_version`; any other first part, `v1` or `LLT1` among them, is `malformed`. |
| key id | 1 to 64 of `A`–`Z`, `a`–`z`, `0`–`9`, `-` and `_`: the id of the key it is signed under. |
| purpose | 1 to 64 of the same: what the token is for. |
| issued | Whole seconds since 1970-01-01T00:00:00Z, in decimal, with no sign and no leading zero (`0` itself is written `0`), at most 11 digits, so at most 99 999 999 999. |
| expires | The same, after `issued` and at most 34 560 000 seconds (400 days) after it. |
| nonce | 16 random bytes in base64url: 22 characters. |
| subject | Empty, or 1 to 128 bytes of UTF-8 in base64url. |
| signature | The HMAC-SHA-256 (32 bytes, 43 characters) or the Ed25519 signature (64 bytes, 86 characters), in base64url, of the bytes of `lunarlight-token` and a line feed (`0x0A`), then the token up to, and not including, its last `.`. |

Base64url is RFC 4648's alphabet of section 5, without padding, and a part
is taken only as it is written: a character outside the alphabet, an `=`,
a length no bytes have and a bit set past the last byte are each
`malformed`. Re-encoding the decoded bytes gives the part back. A token is
at most 512 bytes; a longer text is `malformed` before its version is
read.

The algorithm is the key's: a token names none. A key id names an HMAC key
or an Ed25519 key, and a signature that is not as long as that key's is
`bad_signature`, without asking a verifier.

## Finding a token

A token's first part starts with `llt` so that a secret scanner finds one
in a log, a commit or a paste. It is joined to the key id by a `.`, as
every part is, and not by a `_`: a key id may start with `_`, and no part
holds a `.`. A scanner matches a token of
this version with this regular expression, which holds every part to the
form, so a dotted name that starts with `llt1.` is not taken for one:

```text
llt1\.[A-Za-z0-9_-]{1,64}\.[A-Za-z0-9_-]{1,64}\.(?:0|[1-9][0-9]{0,10})\.[1-9][0-9]{0,10}\.[A-Za-z0-9_-]{22}\.[A-Za-z0-9_-]{0,171}\.[A-Za-z0-9_-]{43,86}
```

`lunarlight-redact` withholds what it matches as the shape
`lunarlight_token`, and the repository's gitleaks configuration has it as
the rule `lunarlight-token`.

## Reading a token

A token is read in this order, and refused at the first step it fails:

1. the purpose expected is a name as above, else `bad_purpose`;
2. the form above: `malformed` or `unknown_version`;
3. the key id among the keys: `unknown_key`;
4. the signature, by that key: `bad_signature`;
5. the purpose, compared byte for byte with the one expected:
   `wrong_purpose`;
6. the time: with `now` its whole second, rounded down, and the leeway in
   whole seconds (60 where the case names none, and 34 560 000 where it
   names more), `not_yet_valid` where `now + leeway < issued`, and
   `expired` where `now >= expires + leeway`;
7. in `once/`, the store: `already_used` where the write was not the
   first.

A token that holds is kept, where it is spent once, until `expires +
leeway`, its `until`.

A token's hash is `sha256:` and the 64 lowercase hex digits of the SHA-256
of its UTF-8. A kept hash in capitals, without the prefix or of another
length is `bad_hash`.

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

## The cases

Times are RFC 3339 in UTC, and an answer writes each to the second, as
`2027-01-15T08:00:00Z`. A key is `{ "id", "jwk" }`: an `oct` JWK is an
HMAC key, its bytes `k`; an `OKP` JWK on `Ed25519` is an Ed25519 key, its
private half where it signs and its public half where it reads.

- `mint/…`: `input` is `{ "signing", "purpose", "lasts", "subject",
  "now", "nonce" }`: the key that signs, the purpose, how many seconds the
  token lasts, the subject where there is one, the time the clock reads,
  and in hex the bytes the implementation draws for the nonce. `expect` is
  `{ "ok": { "token", "hash", "issued", "expires" } }`. The errors, in the
  order they are asked: of the key, `bad_key_id` for an id that is not a
  name, `weak_key` for a shared key shorter than 32 bytes and `wrong_key`
  for a key that is neither shared nor Ed25519; then `bad_purpose`;
  `bad_lasts` for less than a second or more than 400 days; `bad_subject`
  for an empty one or one longer than 128 bytes; `bad_time` for a clock
  before 1970, or so late that the token would expire past
  99 999 999 999; and `unrandom` where fewer than 16 bytes are drawn.
- `read/…`: `input` is `{ "keys", "token", "purpose", "now", "leeway" }`:
  the keys in the order they are added, the token, the purpose expected,
  the time the clock reads, and the leeway in seconds where it is not 60.
  `expect` is `{ "ok": { "key_id", "purpose", "issued", "expires",
  "subject", "hash", "until" } }`, the subject `null` where there is none,
  or one of the errors above. Of the keys: `bad_key_id` for an id that is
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
