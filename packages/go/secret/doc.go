// Package secret holds a secret's value, which nothing prints, and the
// rules that keep a credential out of what an operator is shown.
//
// A [Secret] and a [Text] show their redaction wherever Go would show a
// value, [Redacted] or [Redaction] of a name: their String, GoString and
// Format, so every verb of package fmt; their MarshalJSON and MarshalText,
// so encoding/json, encoding/xml and every encoder that writes text; and
// their LogValue, so log/slog. They refuse gob and every binary encoder,
// and hold their value where reflection does not reach it, so a struct that
// holds one in a field of its own, exported or not, prints none of it. The
// value leaves only through a method whose name starts with Expose, so
// every place it does is found by that name. Every redaction opens with
// [RedactedPrefix]. A secret issued for a time carries when it expires,
// which is no secret, and [Secret.ExpiredAt] answers whether it has passed
// at an instant the caller's clock told. A type made from a secret,
// such as a key read from one, embeds a [Held] and is shown the same way,
// as is the [Login] that [LoginIn] finds in a URL.
//
// [IsSecret] is the one rule for a setting's name that holds a credential,
// and a [Withholder], with [Withheld] and the functions beside it, takes
// credentials out of another service's words before an operator is shown
// them, as the Rust crate lunarlight-secret does, with the answers
// vectors/secret/ holds. A word is read by Unicode 17.0, the version the
// crate reads, from tables of the package's own rather than by the
// Unicode of the Go that builds it.
//
// A secret may be bound to the hosts it may be sent to ([Secret.OnlyTo]),
// and [Secret.Misdirected] refuses a request that would take it anywhere
// else, or in the clear. A [Bound] is the hosts, a [Carried] what a request
// keeps of a bound secret it writes into bytes, and a [Text] is held to
// what every bound secret in it lets through.
//
// The package is Go's own: what it holds is small, and crossing into the
// engine would cost more than the work. A host alone is read by the
// engine, since an A-label is read with IDNA's tables, which the package
// does not hold.
package secret
