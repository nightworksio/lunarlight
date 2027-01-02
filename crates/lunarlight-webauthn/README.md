# lunarlight-webauthn

Layer 2, engines: passkeys on the server, Web Authentication's
registration and authentication checked by a relying party, sans I/O.

A passkey is a key pair an authenticator makes for one relying party: a
phone, a laptop's chip or a security key keeps the private half, and the
relying party keeps the public half.

To register one, the relying party hands the browser options with a
random challenge, and checks what the browser hands back:

- the client data, which says which page asked;
- the authenticator data, which says which relying party the key is
  for, whether the person was present and verified, and the key itself
  in its COSE form;
- and the attestation, which says what made it.

To sign in, it hands out another challenge and checks the signature over
it.

Every check is one an attacker probes, so each is made here, in the
order Web Authentication Level 3 has a relying party make them (sections
7.1 and 7.2), and the first that fails names the refusal.

What is here:

- `RelyingParty`, who asks: its id and name, the exact origins its
  pages and apps are at, and what it takes, built by
  `RelyingParty::builder` or read from JSON by
  `RelyingParty::from_json`, and refused then where it could not hold.
  Its defaults are the safe ones: the user verified
  (a `Requirement`), only `none` and `packed` self-attestation until
  roots are given, a ceremony in a frame of another origin refused
  unless the browser names a top origin given (`UnnamedTop`), a
  signature counter that must go up where one counts (`Counter`), and
  synced passkeys taken (`Backup`), with the `ALGORITHMS` and a
  challenge that stands for `LIFETIME` seconds.
- `RelyingParty::begin_registration` and
  `RelyingParty::begin_authentication`, which draw a challenge from
  `lunarlight-rand`'s `Random` and write the
  options a browser's `parseCreationOptionsFromJSON()` and
  `parseRequestOptionsFromJSON()` read, with the `Ceremony` the caller
  keeps until the browser answers, as JSON.
- `RegistrationResponse` and `AuthenticationResponse`, what the
  browser's `toJSON()` hands back, read within
  `MOST_RESPONSE_BYTES`.
- Every attestation format Web Authentication defines but one
  (`Format`): `none`; `packed`, signed by the passkey itself or by a
  key a certificate vouches for; `tpm`; `android-key`; `fido-u2f`;
  `apple`; and `compound`, 2 to `MOST_STATEMENTS` statements of the
  others, every one of which must hold and be of a format the relying
  party allows. Each certificate is read by `lunarlight-crypto`'s X.509,
  held to what its format requires of it, and its chain checked to the
  roots the relying party gives for that format, at the moment of the
  ceremony. A format that vouches by a chain alone is refused when the
  relying party is built unless its roots are given or a chain that
  reaches none is taken (`Unrooted`), and an Android key is taken only
  where the phone's secure hardware keeps it (`Keystore`), each unless
  the relying party says otherwise. Given Google's `StatusList`, as
  its roots are given, the relying party refuses an Android key whose
  chain holds a certificate the list names. `android-safetynet` is not read:
  Google does not issue it, and it is refused as a format not read
  here.
- `Models`, the authenticator models a relying party takes: each
  `Model` with its own roots, found by the AAGUID the authenticator
  names, so that an attestation is held to the model it names and not to
  any root, and with each `Report` of a `ModelStatus` and the day it
  took effect, so that one revoked, or compromised and not certified
  again since, is refused. `MetadataService` reads them from
  the FIDO Metadata Service, version 3: the metadata's certificates
  checked to FIDO's root and against their revocation lists, its
  signature, who signed it, its number and the day its next is due.
  A relying party handed the metadata by hand names each check it does
  without, and none is left out by itself: `Revocation::Unchecked`,
  `Overdue::Allowed` and `Anchor::NameAndKey`. `Judging::Latest` has a model
  judged by its latest report alone, and `Attachment` is how its vendor says it
  is attached.
- `RelyingParty::register`, which checks a registration and answers
  the passkey's `CredentialRecord`, and
  `RelyingParty::authenticate`, which checks an assertion against
  that record and answers it brought up to date. A record is written as
  JSON, the same in every language.
- `AppAttest`, Apple's App Attest, which a server checks an app's
  key with: the attestation an app makes of a key in the Secure Enclave,
  checked in Apple's order to `APP_ATTESTATION_ROOT` and answered as
  the `AppKey` the server keeps, and the assertions the app signs with
  it afterwards, each counted, for the App IDs and the `Environment`s
  it takes, built by `AppAttest::builder` or read from JSON by
  `AppAttest::from_json`.
- `AndroidAttest`, Android's key attestation outside Web
  Authentication, App Attest's counterpart: the chain an app's key in
  an Android phone's keystore answers, its description holding the
  challenge, the key's `SecurityLevel`, the phone's root of trust
  and the `AndroidApp` it was made for, checked to
  `ANDROID_ATTESTATION_ROOTS` and against Google's status list where
  it is handed over, a phone that is unlocked or did not boot verified
  refused unless the check is told to trust one, built by
  `AndroidAttest::builder` or read from JSON by
  `AndroidAttest::from_json`.
  A factory's key whose certificates are past their end is taken as
  Google says, where the list is handed over, and the answer says so.
- `KeyDescription`, what an Android phone says of a key, read out of the
  key's certificate by itself for a server that checks the chain its own
  way: a claim, and no proof, until the chain, the status list, the
  phone's boot and a signature of the key have been checked as its
  documentation lists them. `AndroidAttest` checks all of it.
- `AuthenticatorData`, the authenticator's data read within bounds:
  attested data and extensions only where the flags say, and nothing
  after them.
- `Error`, why, by its `Kind`, one name in every language, and
  `MetadataError`, why metadata was not taken.

With the `problem` feature, which is off by default, an `Error` and a
`MetadataError` each explain themselves as a
`lunarlight_problem::Problem`.

Nothing is kept, and nothing is fetched but by
`MetadataService::fetch`, through the caller's client: the caller stores the ceremony,
the records and an app's keys, hands them back with the browser's or the
app's answer and the time, and drops a ceremony once it is answered,
taken or refused, so that a challenge is answered once.

Signatures are checked through `lunarlight-crypto`'s
`Verifier` port, and CBOR and COSE are
read by `lunarlight-cbor` and `lunarlight-crypto` within their bounds.

A TPM made to sign with RSA over SHA-1 is checked only by a verifier
that checks it, such as `lunarlight-crypto-rustcrypto` with its `sha1`
feature.

No certificate of an attestation has its revocation looked up: the
roots, and which of them the relying party still trusts, are its own,
and so is fetching Google's status list. The revocation lists of
authorities are asked of the certificates that sign FIDO's metadata
alone, as its specification requires.

A refusal's kind is for the caller's logs. A person is shown one
refusal whatever the kind: one that tells a wrong origin from a wrong
challenge from a wrong signature answers the questions of whoever
probes it.

## Registering a passkey and signing in with it

The server hands each ceremony's options to the page, keeps the
ceremony in the session until the page answers, and keeps the record
the registration answers beside the user.

```rust
use jiff::Timestamp;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::FakeRandom;
use lunarlight_webauthn::{
    AuthenticationResponse, Ceremony, CredentialRecord, RegistrationResponse, RelyingParty,
    Requirement, User,
};

let party = RelyingParty::builder("example.org", "Example")
    .origin("https://example.org")
    // The passkey of Web Authentication's own example does not verify
    // its user. Leave this out, and a passkey must.
    .user_verification(Requirement::Preferred)
    .build()?;
let verifier = RustCrypto::verifying();
let now = Timestamp::from_second(1_800_000_000)?;
// An application draws from `SystemRandom`. This draws the challenges
// the example passkey answered, so that its answers hold.
let random = FakeRandom::of(challenges);

// Registering: the options go to `parseCreationOptionsFromJSON()`.
let user = User::new(b"user", "ada@example.org", "Ada");
let (options, ceremony) = party.begin_registration(&random, now, &user, &[])?.into_parts();
let kept = ceremony.to_json();
// The page posts what its credential's `toJSON()` wrote.
let ceremony = Ceremony::from_json(kept.as_bytes())?;
let response = RegistrationResponse::from_json(CREATED.as_bytes())?;
let registered = party.register(&verifier, &ceremony, &response, now).await?;
let stored = registered.into_record().to_json();

// Signing in: the options go to `parseRequestOptionsFromJSON()`, and
// naming no passkey lets the person pick any of theirs.
let (options, ceremony) = party.begin_authentication(&random, now, &[])?.into_parts();
let response = AuthenticationResponse::from_json(SIGNED.as_bytes())?;
// The passkey names its user, whose record is looked up by its id.
assert_eq!(response.user_handle(), Some(&b"user"[..]));
let record = CredentialRecord::from_json(stored.as_bytes())?;
let signed_in = party.authenticate(&verifier, &ceremony, &response, &record, now).await?;
// The record comes back brought up to date, and is stored again.
let stored = signed_in.into_record().to_json();
```

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
