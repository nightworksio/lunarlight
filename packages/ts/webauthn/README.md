# @nightworksio/lunarlight-webauthn

Passkeys on the server: Web Authentication's registration and
authentication checked by a relying party, sans I/O, as the Rust crate
`lunarlight-webauthn` checks them: the same checks in the same order, the
same refusals by the same names, and the same records and ceremonies, as
JSON, byte for byte.

Its signatures are checked through the crypto-rustcrypto package, and it
needs nothing of Node's: it runs in a Worker as it does in Node.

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
self-attestation only, no frame of another origin (one is taken on the pages
`topOrigins` names, where the browser names the page, and `unnamedTop`
`'allowed'` takes one whose browser names none), a signature counter that must
go up where one counts, and synced passkeys taken.

A ceremony is dropped once it is answered, taken or refused. A refusal is a
`WebAuthnError` whose `kind` is for the logs: show the person one refusal
whatever the kind.

Apple's App Attest is checked the same way, for an app in place of a
browser: the attestation an app makes of a key in an Apple device's
Secure Enclave, checked in Apple's order to Apple App Attestation Root
CA, and each assertion it signs with that key afterwards, counted.

```ts
import { AppAttest, AppKey } from '@nightworksio/lunarlight-webauthn';

const check = AppAttest.of({ appIds: ['ABCDE12345.com.example.app'] });

// Attesting: the key id, or undefined where the app sent none, and the attestation its attestKey() made,
// over the hash of a challenge this server drew and answers once.
const attested = await check.attest(keyId, attestation, clientDataHash, new Date());
store(attested.key.toJson());

// Asserting: the key kept, brought up to date and kept in its place.
const asserted = await check.assert(AppKey.fromJson(lookUp(keyId)), assertion, clientDataHash);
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
secure hardware says its bootloader is locked and it booted verified.

The app a key names is the operating system's word, and an unlocked or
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

A server that never learns the challenge its app drew reads what the phone
says of a key with `unverifiedKeyDescription(chain)`. That is a claim and
no proof: whoever reads it has first to check the chain to Google's roots,
the status list, the phone's boot, and a signature by the key itself over
something of the server's own, as `KeyDescription` lists.

## Certain models only

`Models` holds an attestation to the roots of the model it names, and
refuses a model FIDO reported revoked, or compromised and not certified
again since: each report is in force from the day it took effect.
`MetadataService` reads them from the FIDO Metadata Service:

```ts
import {
    MetadataService,
    type Model,
    Models,
    RelyingParty,
} from '@nightworksio/lunarlight-webauthn';

// Once a day at the most: nothing where there is none newer than the one held.
const now = new Date();
const held = Models.fromJson(kept);
const newer = await MetadataService.fido().fetch(send, held.number, now);
const certified = (model: Model) => model.statusesAt(now).includes('FIDO_CERTIFIED_L2');
const models = (newer ?? held).only(certified);
const strict = RelyingParty.of({ ...settings, formats: ['packed', 'tpm'], models });
```

A list vouches for nothing once the day its next is due is over.

`fetch` makes every check the FIDO Metadata Service asks for. A server that
is handed the metadata by hand calls `check`, and names each check it does
without: `'unchecked'` in place of the revocation lists, `overdue:
'allowed'`, and `anchor: 'name_and_key'`, which trusts the root's name and
key and not its dates. `Models.withJudging('latest')` has a model judged by
its latest report alone. What is no longer known then is said beside each.

## The wasm module

The Rust crate, built as `@nightworksio/lunarlight-wasm` with `webauthn`, is
the engine wherever it can be loaded. Hand it over once, started:

```ts
import { requireWasm, useWasm } from '@nightworksio/lunarlight-webauthn';

await useWasm(import('@nightworksio/lunarlight-wasm')); // true where it is used

// Or, where the package's own code must never answer in its place:
await requireWasm(import('@nightworksio/lunarlight-wasm'));
```

From then on every `RelyingParty` begins and checks its passkey ceremonies
through the module: `beginRegistration`, `beginAuthentication`, `register` and
`authenticate`, with the same arguments, answers and refusals. The module
judges the relying party too, when it is built, and reads what the caller kept:
`Ceremony.fromJson` and `CredentialRecord.fromJson`.

The relying party's configuration, the ceremony, the records and the browser's
response cross as the JSON the crate reads and writes; the challenge is drawn
here, from the caller's random or the host's, and handed beside them. The
module checks every signature with the crate's own verifier, so a check given a
verifier of the caller's own is the package's own code's. Apple's App Attest
and Android's key attestation stay with the package's own code.

A module that is missing, not started, built without `webauthn`, or of
another version than this package is refused, and the package's own code
answers: `whyNot()` says which of those it was, in words for a log.

A module that breaks off where it panicked is asked nothing more: that call and
every later one throws an error of the kind `fault`, until a module started
anew is handed over, and `whyNot()` says so.

`requireWasm(module)`, or `useWasm(module, { required: true })`, requires the
module from then on, for as long as the package is loaded, and rejects with a
`ModuleRequired` where it is refused. Its `kind` is `module_required`, and its
message says why no module is in use.

A relying party built, a record or a ceremony read and every ceremony begun or
checked then throws one where it finds no module in use, and a check given a
verifier of the caller's own throws a `TypeError`.
