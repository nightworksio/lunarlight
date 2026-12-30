# lunarlight-webauthn

Passkeys on the server in Python, with the engine of the Rust crate
`lunarlight-webauthn`, reached through `lunarlight-native`.

```python
import secrets
from lunarlight.webauthn import RelyingParty, User

party = RelyingParty(configuration_json)
begun = party.begin_registration(User(handle, "ada@example.org", "Ada"), now, secrets.token_bytes(32))
# Hand begun.options to the browser, keep begun.ceremony until it answers.
registered = party.finish_registration(begun.ceremony, response_json, now)
# Keep registered.record; sign in later with begin_authentication and
# finish_authentication, and keep the record it answers in its place.
```

A `RelyingParty` is read from the JSON text of its configuration, and a
setting that cannot hold is refused as it is read. Each ceremony is begun
with a challenge drawn from random bytes the caller hands, as a component
reads no source of its own, and finished against the ceremony it began,
every signature checked by the engine.

A configuration, a ceremony, a credential record and a browser's response
are each the JSON text the crate reads and writes, kept byte for byte.
`record` and `ceremony` read one and write it again. No secret crosses: a
passkey's private half never leaves its authenticator.

What the engine refuses raises `WebauthnError`, whose `kind` every language
shares, in the order a ceremony is checked in. Apple's App Attest, Android's
key attestation and the metadata of authenticators are not carried here.

Every answer is the engine's, the answer of the Rust crate and of every
binding to the cases of `vectors/webauthn/` the bridge carries.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
