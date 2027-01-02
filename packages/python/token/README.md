# lunarlight-token

Short signed tokens, random tokens, one-time codes and TOTP in Python, with
the engine of the Rust crate `lunarlight-token`, reached through
`lunarlight-native`.

```python
import secrets
from lunarlight.secret import Secret
from lunarlight.token import Codes, Key, Totp, mint, read

key = Key("k1", Secret(jwk_text))
minted = mint(key, "invite", 86_400, now, secrets.token_bytes(16), subject="ada")
claims = read(minted.token, [key], "invite", now)

sent = Codes(Secret(code_key)).mint("sign-in", "ada", secrets.token_bytes(8))
Totp.from_base32(shared).check(now, typed, after=last_step)
```

`mint` signs a token for one purpose under a key of HMAC or Ed25519, and `read`
holds one to a ring of keys, its purpose, issuer and audience at the instant it
is handed. `random_token` draws a token of random bytes alone, kept by
`hash_of` and held to it by `hash_holds`, or by `hash_hex_holds` where a store
keeps the digits alone.

`Codes` mints a one-time code for a purpose and a subject and keeps it by an
HMAC. `Totp` works out and checks the codes an authenticator app shows, and
writes the `otpauth://` address the app reads.

Every key, token and code is a `Secret` of `lunarlight-secret`: it crosses
to the engine beside the request, never written into it, and one the engine
makes comes back as one. Random bytes are the caller's to draw, as a
component reads no source of its own.

What the engine refuses raises `TokenError`, whose `kind` every language
shares.

Every answer is the engine's, the answer of the Rust crate and of every
binding to the cases of `vectors/token/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
