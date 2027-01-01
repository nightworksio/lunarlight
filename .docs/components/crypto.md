---
goal: Sign people in
---

# Keys, tokens, passkeys and push

Signatures, keys, sealed values and the formats around them, and the
engines built on them: short signed tokens, passkeys, Web Push,
Sigstore's signatures and the files a TUF repository hands out.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`crypto`](#crypto) | the ports a signature is made and checked through, and the keys they take | yes | yes | yes |
| [`crypto-rustcrypto`, `-native`, `-webcrypto`](#the-adapters) | the libraries behind the ports | yes | `rustcrypto` | `rustcrypto` |
| [`token`](#token) | short signed tokens for a purpose, with an expiry | yes | yes | yes |
| [`webauthn`](#webauthn) | passkeys on the server | yes | | yes |
| [`webpush`](#webpush) | a Web Push message as the request a push service takes | yes | yes | yes |
| [`sigstore`](#sigstore) | a release's or an image's keyless signature, verified | yes | | |
| [`tuf`](#tuf) | a TUF repository's targets, Sigstore's trusted root among them, fetched and renewed | yes | | |

## `crypto`

Signing, verifying and sealing are ports, so the host picks the library.
What every library needs alike is here once: the algorithms by their
JWS, HTTP Message Signatures and COSE names, and the keys, read from every
form they come in and checked before any library is asked to use them.

An HMAC needs no library:

<!-- from: crates/lunarlight-crypto/src/mac.rs -->

```rust
use lunarlight_crypto::{Hash, SharedKey, hmac, hmac_holds};
use lunarlight_secret::Secret;

let key = SharedKey::new(Secret::named("RECORD_KEY", b"key".to_vec())).unwrap();
let tag = hmac(&key, Hash::Sha256, b"a record");
assert_eq!(tag.len(), 32);
assert!(hmac_holds(&key, Hash::Sha256, b"a record", &tag));
assert!(!hmac_holds(&key, Hash::Sha256, b"another record", &tag));
```

A JWS signed and read back in PHP, its algorithm held to the ones you
take:

<!-- from: bindings/php/tests/CryptoJwsTest.php -->

```php
$header = Jws::jwtHeader(Algorithm::Ed25519, 'one') ?? self::fail('EdDSA has a JWS name');
$signed = Jws::sign(Algorithm::Ed25519, self::key(), $header, self::PAYLOAD);
$token = Compact::read($signed->expose());
$keys = JwkSet::of([self::public()->withId('one')]);
$algorithm = $token->algorithm([Algorithm::HmacSha256, Algorithm::Ed25519]);
$key = $token->key($keys, $algorithm);
$token->verify($algorithm, $key);
```

A password hash checked in TypeScript, whatever form it was written in:

<!-- from: packages/ts/crypto/test/password.test.ts -->

```ts
for (const written of [ARGON2ID, BCRYPT]) {
    const read = PasswordHash.read(written);
    expect(await read.verifies(PASSWORD), written).toBe(true);
    expect(await read.verifies(Secret.of('correct horse battery staple.'))).toBe(false);
}
```

What is here:

- `Algorithm`, `KeyKind` and `Curve`: ECDSA, Ed25519, RSA (PKCS#1 v1.5
  and PSS), HMAC and ML-DSA, the last checked and never made.
- `PublicKey` and `PrivateKey`, read from SPKI, PKCS#8, PKCS#1, SEC1, PEM,
  JWK and COSE, and `SharedKey`. Neither private kind prints its key, and
  both are zeroed when dropped.
- `SealingKey`, a 32-byte key of yours that values are sealed under with
  associated data, in a form that carries its version.
- `Signer`, `Verifier`, `Sealer`, `BoxSealer` and `KeyAgreement`, the ports.
- JWS and JWT, DER and PEM, VAPID, and password hashes (Argon2id, bcrypt,
  PBKDF2).
- X.509: a certificate and its names read, a chain checked to your roots
  and held to the name constraints of its authorities, and a certificate
  signed by its own key or by an authority you hold (`x509::Authority`),
  which can be one you made for a few hosts and networks alone
  (`x509::SelfSignedAuthority`).
  Hand over the issuers' revocation lists (`x509::RevocationList`,
  `Check::against`), and a certificate taken back, or one no list answers
  for, is refused.

An RSA key is taken from `FEWEST_RSA_BITS` to `MOST_RSA_BITS`. Each
refusal is a kind, such as `KeyError` or `JwsError`, that names the
reason and never the key. See the
[crate README](../../crates/lunarlight-crypto/README.md),
[the spec](../spec/l1-crypto.md) and [`vectors/crypto`](../../vectors/crypto).

## The adapters

| Adapter | Where it runs | What it uses |
|---|---|---|
| [`crypto-rustcrypto`](../../crates/lunarlight-crypto-rustcrypto/README.md) | everywhere, wasm32 included | pure Rust |
| [`crypto-native`](../../crates/lunarlight-crypto-native/README.md) | native hosts | ring or aws-lc |
| [`crypto-webcrypto`](../../crates/lunarlight-crypto-webcrypto/README.md) | Workers and browsers | the host's WebCrypto |

The pure-Rust one also writes a certificate and its key as a PKCS#12
bundle, and reads one by its password. An algorithm such as SHA-1 or triple
DES, which old bundles are under, is read only where you allow it by name.

It draws keys and signs a certificate too, from the random source you hand
it:

<!-- from: crates/lunarlight-crypto-rustcrypto/src/drawing.rs -->

```rust
// An application hands it the host's source; a test, bytes it chose.
let crypto = RustCrypto::new(FakeRandom::seeded(7));
let key = crypto.drawn(KeyKind::Ed25519).unwrap();
let asked = SelfSigned::new([Named::dns("localhost").unwrap()]).unwrap();
let certificate = answered(asked.sign(&crypto, &key)).unwrap().unwrap();
assert_eq!(certificate.key(), &crypto.public_half(&key).unwrap());
```

## `token`

Short signed tokens for a purpose, such as an invite or a reset link,
each with an expiry. The issuer keeps a token's hash, never the token.

<!-- from: crates/lunarlight-token/src/lib.rs -->

```rust
// The host's signer and verifier, its random bytes and its clock.
let crypto = RustCrypto::new(FakeRandom::seeded(1));
let random = FakeRandom::seeded(2);
let clock = StoppedClock::at(Timestamp::from_second(1_800_000_000)?);

let key = SharedKey::new(Secret::named("TOKEN_KEY", vec![7; 32]))?;
let signing = Signing::hmac("2026-12", key.clone())?;
let keys = Keys::new().hmac("2026-12", key)?;

let invite = Mint::new("invite", Duration::from_hours(24)).subject("project-7");
let minted = signing.mint(&crypto, &random, &clock, &invite).await?;
// The link carries the token; the issuer keeps its hash, never the token.
let link = format!("https://example.test/join?token={}", minted.token().expose());
let kept = minted.hash().to_string();
assert!(kept.starts_with("sha256:"));

let presented = link.split_once("token=").map_or("", |(_, token)| token);
let claims = keys.read(&crypto, &clock, presented, &Expect::new("invite")).await?;
assert_eq!(claims.subject(), Some("project-7"));
assert_eq!(claims.hash().to_string(), kept);
```

<!-- from: packages/ts/token/test/token.test.ts -->

```ts
const signing = Signing.ed25519('e1', private_);
const minted = await signing.mint(clock(), { purpose: 'invite', lasts: 60 }, zeros);
const claims = await Keys.none()
    .ed25519('e1', public_)
    .read(clock(), minted.token.expose(), { purpose: 'invite' });
expect(signing.algorithm()).toBe('Ed25519');
expect(claims.hash().equals(minted.hash)).toBe(true);
```

In PHP the extension signs, reads and keeps tokens the same way:

<!-- from: bindings/php/tests/TokenClassesTest.php -->

```php
$clock = new StoppedClock(new DateTimeImmutable('2026-12-01T10:00:00Z'));
$key = new SharedKey(random_bytes(32));
$signing = Signing::hmac('2026-12', $key);
$invite = new Mint('invite', 86_400, 'project-7', 'acme', 'shop');
$minted = $signing->mint($invite, clock: $clock);
// The link carries the token; the issuer keeps its hash, never the token.
$link = 'https://acme.example/join?token=' . $minted->token()->expose();
$kept = (string) $minted->hash;

$presented = Secret::of(substr($link, \strlen('https://acme.example/join?token=')));
$claims = new Keys()->hmac('2026-12', $key)
    ->read($presented, new Expect('invite', issuer: 'acme', audience: 'shop'), $clock);
self::assertSame([$kept, 'project-7'], [(string) $claims->hash, $claims->subject]);
```

A token is a JWT held to RFC 8725: its type names its purpose, and its
algorithm is its key's, which no token chooses. It is refused as
`expired`, `wrong_purpose`, `bad_signature`, `already_used` and the rest,
each a kind of `TokenError`. Keys rotate by id.

See the [crate README](../../crates/lunarlight-token/README.md),
[the spec](../spec/l2-signin.md) and
[`vectors/token`](../../vectors/token).

## `webauthn`

Passkeys on the server: a registration's attestation and a sign-in's
assertion checked, as Web Authentication Level 3 has a relying party
check them, with Apple's App Attest and Android's key attestation
beside. The challenge and the stored credential are yours to keep;
`lunarlight-signin`'s `Passkeys` keeps them in the store.

<!-- from: crates/lunarlight-webauthn/src/lib.rs -->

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

<!-- from: packages/ts/webauthn/README.md -->

```ts
import {
    AuthenticationResponse,
    Ceremony,
    CredentialRecord,
    RegistrationResponse,
    RelyingParty,
} from '@nightworksio/lunarlight-webauthn';

const party = RelyingParty.of({
    id: 'example.org',
    name: 'Example',
    origins: ['https://example.org'],
});

// Registering: hand the browser the options, keep the ceremony with the session.
const begun = party.beginRegistration(new Date(), {
    id: handle,
    name: 'alice@example.org',
    displayName: 'Alice',
});
session.ceremony = begun.ceremony().toJson();
// ... the browser answers with what credential.toJSON() wrote:
const registered = await party.register(
    Ceremony.fromJson(session.ceremony),
    RegistrationResponse.fromJson(body),
    new Date(),
);
store(registered.record.toJson());

// Signing in: any passkey of this relying party, the user looked up by its handle.
const asked = party.beginAuthentication(new Date());
const response = AuthenticationResponse.fromJson(body);
const record = CredentialRecord.fromJson(lookUp(response.id));
const signedIn = await party.authenticate(
    Ceremony.fromJson(session.ceremony),
    response,
    record,
    new Date(),
);
store(signedIn.record.toJson());
```

To take only certain models of authenticator, hand it `Models`: read from
the FIDO Metadata Service by `MetadataService::fetch`, or made by hand. A
model FIDO reported revoked or compromised is refused.

See the [crate README](../../crates/lunarlight-webauthn/README.md),
[the spec](../spec/l2.md), the
[TypeScript package](../../packages/ts/webauthn/README.md) and
[`vectors/webauthn`](../../vectors/webauthn).

## `session`

A cookie session's core, with no store and no cookie: the opaque id a
browser holds and the SHA-256 the store keeps it under, where a session
stands against its idle and absolute limits, and the check that a
request which changes something came from the application's own pages,
by its `Sec-Fetch-Site` and `Origin` and else its form's token.

<!-- from: crates/lunarlight-session/src/lib.rs -->

```rust
use std::time::Duration;

use lunarlight_session::{Carried, CrossSite, Limits, SessionId, SessionKey, Standing};
use lunarlight_testkit::FakeRandom;

// At sign-in: a new id for the cookie, and the key the store keeps it by.
// An application draws it from `SystemRandom`, and this from a fake.
let id = SessionId::draw(&FakeRandom::seeded(1))?;
let key = id.key();
assert!(key.to_string().starts_with("sha256:"));

// On each request: the cookie's id is looked up by its key alone.
assert_eq!(SessionKey::of(id.expose()), key);
let limits = Limits::new().idle(Duration::from_hours(1));
let (signed_in, now) = (1_800_000_000, 1_800_000_120);
assert_eq!(limits.standing(signed_in, signed_in, now), Standing::Touch);

// And before anything is changed: the browser says where it was sent from.
let site = CrossSite::new(["https://notes.example"])?;
let refused = site.check("POST", Carried::One("cross-site"), Carried::One("https://evil.example"), None);
assert_eq!(refused.unwrap_err().kind(), "cross_origin");
```

<!-- from: packages/ts/session/README.md -->

```ts
import {
    CrossSite,
    FormToken,
    Limits,
    SessionId,
    SessionKey,
} from '@nightworksio/lunarlight-session';

// At sign-in: a new id for the cookie, the key the store keeps it by, and
// the token its forms carry, kept beside it.
const id = SessionId.draw();
const formToken = FormToken.draw().expose();
const kept = id.key().toString(); // 'sha256:…'; never the id

// On each request: the cookie's id is looked up by its key alone.
const key = SessionKey.of(cookie);
const limits = Limits.of().idle(3_600);
const standing = limits.standing(record.created, record.seen, nowInSeconds);
// 'live', 'touch' (write `seen` again), 'idle' or 'expired' (end it)

// And before anything is changed: the browser says where it was sent from.
const site = CrossSite.of(['https://notes.example']);
site.check(
    request.method,
    headers.get('sec-fetch-site'),
    headers.get('origin'),
    FormToken.kept(record.formToken).form(form.get('_csrf')),
);
```

`lunarlight-signin`'s `Sessions` and `Csrf` keep and guard sessions
through it.

See the [crate README](../../crates/lunarlight-session/README.md),
[the spec](../spec/l2.md), the
[TypeScript package](../../packages/ts/session/README.md) and
[`vectors/session`](../../vectors/session).

## `webpush`

A Web Push message as the whole request a push service takes: the body
encrypted as RFC 8291 says, signed with VAPID, and the service's answer
read, an expired subscription among them. You send the request with your
own client.

<!-- from: crates/lunarlight-webpush/src/lib.rs -->

```rust
use std::time::Duration;

use lunarlight_clock::SystemClock;
use lunarlight_crypto::vapid::{Subject, VapidKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;
use lunarlight_webpush::{Answer, Message, Sender, Subscription, Topic};

// The application server's key and contact, from its configuration.
let private = Secret::named("VAPID_PRIVATE_KEY", PRIVATE.to_owned());
let key = VapidKey::from_base64url(PUBLIC, &private)?;
let subject = Subject::new("mailto:push@example.com")?;
// RustCrypto signs and seals. An application hands it `SystemRandom`, and
// this a fake, as only the application turns that source on.
let signer = RustCrypto::new(FakeRandom::seeded(1));
let sealer = RustCrypto::new(FakeRandom::seeded(2));
let sender = Sender::new(signer, sealer, SystemClock, key, subject);

// What the browser's `PushSubscription.toJSON()` wrote, kept with its user.
let subscription = Subscription::from_json(SUBSCRIBED.as_bytes())?;
let message = Message::new(b"Your order has shipped", Duration::from_hours(12))
    .with_topic(Topic::new("order-7")?);
let request = sender.request(&subscription, &message).await?;
assert_eq!(request.url.expose().as_str(), subscription.endpoint().expose());

// The application's own client sends it. A push service answers 410 for a
// subscription the browser dropped, so the application drops it too.
let response = Response::new(410, Headers::new(), Vec::new());
assert!(Answer::read(&response).is_gone());
```

<!-- from: packages/ts/webpush/README.md -->

```ts
import { systemClock } from '@nightworksio/lunarlight-clock';
import { Subject, VapidKey } from '@nightworksio/lunarlight-crypto';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { Answer, Message, Sender, Subscription } from '@nightworksio/lunarlight-webpush';

const key = VapidKey.fromBase64url(publicKey, Secret.named('VAPID_PRIVATE_KEY', privateKey));
const sender = new Sender(systemClock, key, Subject.of('mailto:push@example.com'));

const to = Subscription.fromJson(stored); // what the browser's PushSubscription.toJSON() wrote
const push = await sender.request(to, Message.of(payload, 3600).withUrgency('high'));
const response = await fetch(push.url.expose(), {
    method: push.method,
    headers: push.headers.map(([name, value]): [string, string] => [name, value.expose()]),
    body: exposedBody(push) ?? null,
});
const answer = Answer.read({
    status: response.status,
    headers: [...response.headers],
    body: null,
});
if (answer.isGone()) {
    // drop the subscription: the push service will never take another push for it
}
```

In PHP the extension writes it under `Lunarlight\WebPush\`, as
`http`'s `Request`, for your own client to send:

<!-- from: bindings/php/tests/WebPushClassesTest.php -->

```php
$sender = new Sender(self::key(), Subject::of('mailto:push@example.com'));
$clock = new StoppedClock(new DateTimeImmutable('2016-01-22T16:36:08Z'));
$message = Message::wake(60)->withTopic(Topic::of('fruit'));
$request = $sender->request(self::subscription(), $message, null, $clock);
```

See the [crate README](../../crates/lunarlight-webpush/README.md),
[the spec](../spec/l2-services.md), the
[TypeScript package](../../packages/ts/webpush/README.md) and
[`vectors/webpush`](../../vectors/webpush).

## `sigstore`

Sigstore's keyless signatures verified: a bundle beside a release or a
package, or what cosign keeps beside a container image. You hand in the
trusted root, the identity that is to have signed, and the time; nothing is
fetched and nothing is signed.

<!-- from: crates/lunarlight-sigstore/src/lib.rs -->

```rust
let expected = Expected::new(
    Rule::exactly("https://token.actions.githubusercontent.com"),
    Rule::like("https://github.com/acme/app/.github/workflows/release.yml@refs/tags/v*")?,
);
let root = TrustedRoot::from_json(root)?;
let bundle = Bundle::from_json(bundle)?;
let check = Check::new(&root, &expected, now);
check.message(verifier, &bundle, file).await?;
```

A bundle that is valid says only that somebody signed, so there is no check
without an identity. `Check::statement` reads an attestation and SLSA's
provenance in it, and `Check::image` what cosign signs of an image, which
[`oci`](services.md#oci) finds in a registry.

See the [crate README](../../crates/lunarlight-sigstore/README.md),
[the spec](../spec/l2-cloud.md) and
[`vectors/sigstore`](../../vectors/sigstore).

## `tuf`

The targets of a TUF repository, fetched and renewed: what a program
trusts, handed out so that neither the server that carries it nor one
stolen key can have it take an old or a foreign one. For Sigstore's own
repository that is the trusted root [`sigstore`](#sigstore) reads.

<!-- from: crates/lunarlight-tuf/src/lib.rs -->

```rust
let at = "https://tuf-repo-cdn.sigstore.dev";
let sigstore = Repository::new(at, &format!("{at}/targets"), first)?;
let client = Client::new(sigstore, http, store, verifier);
client.renew(now).await?.target("trusted_root.json").await
```

You hand in the first root, a client of `http`, a store and the time. The
first root is what all trust comes from: take it once from where its owner
publishes it, keep it in your own source, and ship it. Sigstore's is the
`root.json` of its `root-signing` repository, version 12 or later.

The store remembers the last file that was trusted, which is what tells a
rollback, so its reads have to be current: the types ask for a `Kv` that is
`Current`. A renewal asks for one file where nothing is new, so make one
before each use, or once an hour, and keep no answer for longer.

What is refused has a kind of its own: a rollback, a freeze, a mix of two
repositories, a file without an end, and more roots than are followed at a
time, after which the next renewal goes on from where it stopped.

The store is trusted with remembering alone: the roots are followed from the
first again each time, and every file is held to its signatures. Whoever can
write to it can still put an older state back whole, so give it one that the
application alone writes to. Several clients may share it.

See the [crate README](../../crates/lunarlight-tuf/README.md),
[the spec](../spec/l3.md) and [`vectors/tuf`](../../vectors/tuf).
