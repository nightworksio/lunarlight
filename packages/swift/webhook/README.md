# LunarlightWebhook

A webhook's delivery verified, accepted once and signed, and the tokens a
push or a sign-in carries checked.

```swift
import LunarlightSecret
import LunarlightWebhook

let delivery = Delivery(body: body, headers: headers)
let verified = try delivery.verified(by: .vendor("stripe"), keys: [Key(Secret(signingKey))])
let new = try await verified.once(store, until: Date().addingTimeInterval(86_400))
```

The body is the bytes as they arrived. `Scheme` is a vendor's, by the names
of `Scheme.vendors`, or one of your own. `Seen` is your store of the
deliveries already handled, whose `insert` looks and remembers in one step.

`IDTokenRules` checks an ID token, `PushedToken` a token pushed with a
delivery, and `Bot` the Bot Framework's. What a token is held to, such as
the nonce of its sign-in, is stated by a method that takes a value, so one
your session has lost does not leave the rule out.

A refusal is a `WebhookRefusal`, by its `reason`, and its message quotes no
key and no signature.

Every answer is the engine's, the Rust crate `lunarlight-webhook`, and `swift
test` holds the module to the vectors of `vectors/webhook/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
