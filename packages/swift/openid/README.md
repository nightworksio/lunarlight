# LunarlightOpenID

An OpenID Connect ID token, or another signed token that says who presented
it, checked against the rules you state.

```swift
import LunarlightOpenID
import LunarlightSecret

let rules = IDTokenRules(issuers: ["https://accounts.example"], audiences: ["my-client-id"])
    .held(toNonce: Secret(session.nonce))
let token = try rules.check(Secret(idToken), jwks: jwks)
```

`check` answers the `IDToken` it accepts: its `issuer`, `subject` and
`claim(_:)`, and its `id` and `until`, which a caller that takes each token
once keeps it by. `screen` holds a token to the same rules with no key, and
names the key it names, for a caller that fetches the issuer's keys for each
token.

What a token is held to, such as the nonce of its sign-in, is stated by a
`held(to…:)` that takes a value, so one your session has lost does not leave
the rule out. Every check reads the time through its clock, which it asks
once.

A refusal is an `OpenIDRefusal`, by its `reason`, and its message quotes no
token and no key. `LunarlightWebhook` checks the Bot Framework's token under
these rules, and takes a token once as it takes a delivery.

Every answer is the engine's, the Rust crate `lunarlight-openid`, and `swift
test` holds the module to the vectors of `vectors/openid/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
