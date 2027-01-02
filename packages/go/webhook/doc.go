// Package webhook verifies a webhook's delivery and accepts it once,
// checks the tokens of a push and of Microsoft's Bot Framework, and signs a
// delivery as its vendor would, with the engine of the Rust crate
// lunarlight-webhook.
//
// [Verify] holds a [Delivery] to its vendor's scheme, one of [Vendors] or a
// [Scheme] of one's own, with the [Key] it is signed with, at the instant
// its Clock tells, and answers what is [Verified]; [Verified.Once] accepts
// it once, asking the caller's [Seen] store whether it has seen it, and
// [Verified.Release] forgets one whose handling failed. How far its signed
// time may be from that instant, and how many signatures it may carry, are
// the caller's to narrow, within [MostTolerance] and
// [MostSignatures]. [VerifyToken] checks a token pushed to the caller, such
// as Google's, [CheckBotFramework] the token Microsoft's Bot Framework
// sends with an activity, under the rules of the openid package and the
// framework's own, [BotFrameworkEndorsement] names the keys of the
// framework's set endorsed for a channel and those passed over,
// [FromIDToken] makes what a token of the openid package proved a delivery
// that [Verified.Once] accepts once, and [Sign] writes the headers that
// sign a delivery. A refusal is a [*RefusedError], by a [Reason] every
// language shares.
//
// Every check reads the time through the clock it is handed, a function
// that answers the instant it is, which it asks once, before the engine
// is: the host's clock where it is handed none, so a test or a queue
// judges a delivery at the time it chooses. What it tells is cut down to the
// millisecond, and until when a delivery is remembered is cut up to it.
//
// A key is held as a [secret.Secret], so nothing prints it.
package webhook
