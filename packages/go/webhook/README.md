# webhook

Verifying a webhook's delivery and accepting it once, checking the tokens
of a push and of Microsoft's Bot Framework, and signing a delivery as its
vendor would, in Go, with the engine of the Rust crate `lunarlight-webhook`,
embedded in the module `github.com/nightworksio/lunarlight-go`.

```go
import (
	"github.com/nightworksio/lunarlight-go/secret"
	"github.com/nightworksio/lunarlight-go/webhook"
)

verified, err := webhook.Verify(ctx, webhook.Delivery{
	Body:    body,
	Headers: webhook.HeadersOf(request.Header),
	Keys:    []webhook.Key{webhook.NewKey(secret.NewNamed("STRIPE_WEBHOOK", signingSecret))},
	Vendor:  "stripe",
})
verified, err = verified.Once(ctx, store, time.Now().Add(24*time.Hour))
```

`Verify` holds a delivery to its vendor's scheme, one of `Vendors(ctx)` or a
`Scheme` of your own (`BodyScheme`, `StampedScheme`, `TokenScheme`), with
the key it is signed with, and answers what is `Verified`: its
`Key()` names the key that held, by its id, and its `Digest()` the body it
was checked with. Hold what you read to that digest, and to your own key.

Every check reads the time through its clock, a `func() time.Time`: the
`Clock` of a `Delivery`, a `PushedToken` or an `Activity`. It is asked
once, and it is the host's clock where it is nil, so a test or a queue
judges a delivery at the time it chooses. What it tells is cut down to the
millisecond, and until when a delivery is remembered is cut up to it.

- `Verified.Once` accepts it once, asking your `Seen` store whether it has
  seen it, in one step, and `Verified.Release` asks it to forget one whose
  handling failed, so its sender's retry is accepted. The store is handed
  the context of the call that asks it.
- A `Delivery`'s `Tolerance` narrows or widens how far its signed time is
  accepted from what the clock tells, to at most `MostTolerance` (20 minutes).
- Its `MostSignatures` refuses one that carries more signatures than it as
  `Malformed`, to at most `MostSignatures` (16); without it the first 16
  are tried and the rest passed over.

Beside `Verify`:

- `VerifyToken` checks a token pushed to you, such as Google's;
- `CheckBotFramework` checks the token Microsoft's Bot Framework sends with
  an activity, under the rules of the [`openid`](../openid/README.md)
  package, which checks any other ID token;
- `FromIDToken` makes what a token of `openid` proved a `Verified`, so
  `Once` takes each token once, as it takes a delivery;
- `BotFrameworkEndorsement` names the keys of its set endorsed for a
  channel and those passed over, whose `PassesOver` tells a token signed by
  a key published for another channel from one signed by a key not
  published at all;
- `Sign` writes the headers that sign a delivery as its vendor would.

A refusal is a `*RefusedError`, by a `Reason` every language shares, with
`What` it is about and the `Timing` that is not accepted; one that could
not be kept unwraps to what your store said. A key is a `Key` or a
`PrivateKey` made from a `secret.Secret`, and is shown as that secret's
redaction wherever Go shows a value.

A `Delivery` and a `Signing` are shown with their URL's credentials withheld
and their body by its length, and a `Header` by its name.

Every answer is the engine's, the answer of the Rust crate and every other
language's package to the cases of `vectors/webhook/`, which `go test` runs,
signing every delivery again to the same answer.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components. It is
open source under the [MIT licence](../../../LICENSE-MIT) or the
[Apache License 2.0](../../../LICENSE-APACHE), as you choose.
