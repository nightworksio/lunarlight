// Package openid checks an OpenID Connect ID token, or another signed
// token that says who presented it, against the rules a caller states,
// with the engine of the Rust crate lunarlight-openid.
//
// [Check] holds a token to its [Rules] with the issuer's keys, at the
// instant its clock tells, and answers the [IDToken] it accepts: who
// issued it, whom it is about, its claims, and the [IDToken.ID] and
// [IDToken.Until] a caller that takes each token once keeps it by.
// [Screen] holds a token to the same rules with no key, for a caller that
// fetches the issuer's keys for each token, and [IsAlgorithm] names the
// algorithms a token is checked with. A refusal is a [*RefusedError], by a
// [Reason] every language shares.
//
// Every check reads the time through the clock it is handed, a function
// that answers the instant it is, which it asks once, before the engine
// is: the host's clock where it is handed none, so a test or a queue
// judges a token at the time it chooses. It is read to the millisecond, cut
// down, and [IDToken.Until] is cut up to it.
//
// The token, the nonce, and the access token and the code issued with it
// are held as a [secret.Secret], so nothing prints them.
package openid
