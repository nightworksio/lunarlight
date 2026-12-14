# @nightworksio/lunarlight-webauthn

Passkeys on the server: Web Authentication's registration and
authentication checked by a relying party, sans I/O, as the Rust crate
`lunarlight-webauthn` checks them: the same checks in the same order, the
same refusals by the same names, and the same records and ceremonies, as
JSON, byte for byte. Its signatures are checked through the
crypto-rustcrypto package, and it needs nothing of Node's: it runs in a
Worker as it does in Node.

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

The defaults are the safe ones: the user verified, `none` and `packed`
self-attestation only, no frame of another origin, a signature counter that
must go up where one counts, and synced passkeys taken. A ceremony is
dropped once it is answered, taken or refused. A refusal is a
`WebAuthnError` whose `kind` is for the logs: show the person one refusal
whatever the kind.

Apple's App Attest is checked the same way, for an app in place of a
browser: the attestation an app makes of a key in an Apple device's
Secure Enclave, checked in Apple's order to Apple App Attestation Root
CA, and each assertion it signs with that key afterwards, counted.

```ts
import { AppAttest, AppKey } from '@nightworksio/lunarlight-webauthn';

const check = AppAttest.of({ appIds: ['ABCDE12345.com.example.app'] });

// Attesting: the key id and the attestation the app's attestKey() made,
// over the hash of a challenge this server drew and answers once.
const attested = await check.attest(keyId, attestation, clientDataHash, new Date());
store(attested.key.toJson());

// Asserting: the key kept, brought up to date and kept in its place.
const asserted = await check.assert(
    AppKey.fromJson(lookUp(keyId)),
    assertion,
    clientDataHash,
);
store(asserted.key.toJson());
```

Production alone is taken unless `environments` says otherwise, and the
receipt Apple wrote beside an attestation is handed back for the caller to
send to Apple.

Android's key attestation is its counterpart for an app's key in an
Android phone's keystore: the chain `getCertificateChain()` answers,
checked to Google's roots for a key made with the server's challenge, for
an app taken by its package name and the SHA-256 of each certificate it is
signed with, kept in the trusted environment or above, on a phone whose
secure hardware says its bootloader is locked and it booted verified. The
app a key names is the operating system's word, and an unlocked or
modified phone can name any app, so such a phone is refused as
`root_of_trust`.

```ts
import { AndroidAttest } from '@nightworksio/lunarlight-webauthn';

const check = AndroidAttest.of({
    apps: [{ package: 'com.example.app', signatures: [signingCertificateSha256] }],
});

// The chain, each certificate's DER, and the challenge this server drew
// and answers once.
const attested = await check.attest(chain, challenge, new Date());
store(attested.key.toSpki());
```

`securityLevel: 'strong_box'` takes a key in StrongBox alone, `roots`
replaces Google's, and `statusList`, Google's status list as the caller
fetched it, refuses a chain any of whose certificates it names.
`trustUnlockedOrUnverifiedDevices: true` takes a phone that is unlocked or
did not boot verified: set it only where a key of a genuine phone,
whatever app holds it, is enough.
