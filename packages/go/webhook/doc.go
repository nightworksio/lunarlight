// Package webhook verifies a webhook's delivery and accepts it once,
// checks an OpenID Connect ID token, and signs a delivery as its vendor
// would, with the engine of the Rust crate lunarlight-webhook.
//
// [Verify] holds a [Delivery] to its vendor's scheme, one of [Vendors] or a
// [Scheme] of one's own, with the [Key] it is signed with, at the instant
// the caller reads from its own clock, and answers what is [Verified];
// [Verified.Once] accepts it once, asking the caller's [Seen] store whether
// it has seen it, and [Verified.Release] forgets one whose handling failed.
// How far its signed time may be from now, and how many signatures it may
// carry, are the caller's to narrow, within [MostTolerance] and
// [MostSignatures]. [VerifyToken] checks a token pushed to the caller, such
// as Google's, [CheckIDToken] an ID token against the rules the caller
// states, [CheckBotFramework] the token Microsoft's Bot Framework sends
// with an activity under the framework's rules, [BotFrameworkEndorsement]
// names the keys of the framework's set endorsed for a channel and those
// passed over, and [Sign] writes the headers that sign a delivery. A
// refusal is a [*RefusedError], by a [Reason] every language shares.
//
// A key is held as a [secret.Secret], so nothing prints it.
package webhook
