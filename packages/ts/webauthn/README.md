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
