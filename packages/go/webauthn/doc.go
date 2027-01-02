// Package webauthn is passkeys on the server, with the engine of the Rust
// crate lunarlight-webauthn.
//
// A [RelyingParty] is read from the JSON text of its configuration. It
// begins a registration or an authentication with a challenge drawn from
// random bytes the caller hands, as a component reads no source of its
// own, and answers the options the browser is handed and the ceremony the
// caller keeps until the browser answers. It finishes each against that
// ceremony, every signature checked by the engine, and answers the
// credential record the caller keeps. The instant either is asked at is read
// to the millisecond, cut down.
//
// A configuration, a ceremony, a credential record and a browser's
// response are each the JSON text the crate reads and writes, kept byte
// for byte as it writes them. No secret crosses: a passkey's private half
// never leaves its authenticator. What the engine refuses is an [*Error],
// whose kind every language shares, in the order a ceremony is checked in.
//
// Apple's App Attest, Android's key attestation and the metadata of
// authenticators are not carried here.
package webauthn
