# lunarlight-openid

Checking an OpenID Connect ID token, or a bearer token, against the rules
you state, in Python, with the engine of the Rust crate
`lunarlight-openid`, reached through `lunarlight-native`.

```python
from lunarlight.openid import Refused, Rules, check
from lunarlight.secret import Secret

rules = Rules(issuers=["https://accounts.example"], audiences=["my-app"], nonce=session.nonce)
try:
    token = check(Secret(id_token), jwks=issuer_keys, rules=rules)
except Refused as refused:
    respond(401, refused.reason)
```

`check` holds a token to the `Rules` you state with the issuer's keys, as
it publishes them, and answers the `IdToken` it is:

- `issuer` and `subject`, which a bearer token may leave out;
- `claim(name)`, a claim as text, where it carries one a pattern reads;
- `id` and `until`, which you keep a token by to take it once.

The rules are the issuers and the audiences, and what narrows them: the nonce,
the access token and the code issued with the token, held as `Secret`s, whether
their hashes are required, the algorithms, the leeway, the age of the sign-in,
the lifetime, the fewest bits of an RSA key, and a pattern for each claim.

A rule is left out or has a value: a nonce that is `None` raises, and is never
one that is not asked for. `profile="jwt"` holds a bearer token, which need
name no `sub` or `iat`.

- `screen` holds a token to the rules with no key, for a caller that
  fetches the issuer's keys for each token. It answers the issuer and the
  key the token names, and proves nothing.
- `is_algorithm(name)` tells whether a token is checked with an algorithm,
  as JWS names it.

Every check reads the time through its `clock`, a `Clock`: a function of
nothing that answers a `datetime` with its offset from UTC, of which a part
of a millisecond is cut toward the past. It is asked once, and it is the
host's clock where none is given.

A refusal raises `Refused`, by a `Reason` every language shares, with
`what` it is about and the `Timing` that is not accepted. Every answer is
the engine's, the answer of the Rust crate, the PHP extension and the
TypeScript package to the cases of `vectors/openid/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
