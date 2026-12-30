# LunarlightWebhook

A webhook's delivery verified, accepted once and signed, and the tokens of a
push and of the Bot Framework checked.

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

`PushedToken` checks a token pushed with a delivery, and `Bot` the Bot
Framework's, under the rules of [`LunarlightOpenID`](../openid/README.md),
which checks any other ID token. `Verified(token)` makes what a token of
`LunarlightOpenID` proved a delivery, so `once` takes each token once.

A refusal is a `WebhookRefusal`, by its `reason`, and its message quotes no
key and no signature.

Every answer is the engine's, the Rust crate `lunarlight-webhook`, and `swift
test` holds the module to the vectors of `vectors/webhook/`.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components, under
`MIT OR Apache-2.0`.
