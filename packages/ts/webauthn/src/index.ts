/**
 * Passkeys on the server: Web Authentication's registration and authentication checked by a
 * relying party, sans I/O, as the Rust crate `lunarlight-webauthn` checks them: the same checks in
 * the same order, the same refusals by the same names, and the same records and ceremonies, as
 * JSON, byte for byte.
 *
 * - {@link RelyingParty}, who asks: its id and name, the exact origins its pages and apps are at,
 *   and what it takes, refused when it is built where it could not hold. Its defaults are the
 *   safe ones: the user verified, only `none` and `packed` self-attestation until roots are given,
 *   no frame of another origin, a counter that must go up where one counts, and synced passkeys
 *   taken.
 * - Every attestation format Web Authentication defines but one ({@link Format}): `none`;
 *   `packed`, signed by the passkey itself or by a key a certificate vouches for; `tpm`;
 *   `android-key`; `fido-u2f`; `apple`; and `compound`, 2 to {@link MOST_STATEMENTS} statements of
 *   the others, every one of which must hold and be of a format the relying party allows. Each
 *   certificate is read by the crypto package's X.509,
 *   held to what its format requires of it, and its chain checked to the roots the relying party
 *   gives for that format. A format that vouches by a chain alone is refused when the relying
 *   party is built unless its roots are given or a chain that reaches none is taken
 *   ({@link Unrooted}), and an Android key is taken only where the phone's secure hardware keeps it
 *   ({@link Keystore}), each unless the relying party says otherwise. Given Google's
 *   {@link StatusList}, as its roots are given, the relying party refuses an Android key whose chain
 *   holds a certificate the list names. `android-safetynet` is not
 *   read: Google does not issue it, and it is refused as a format not read here.
 * - {@link Models}, the authenticator models a relying party takes: each {@link Model} with its own
 *   roots, found by the AAGUID the authenticator names, so that an attestation is held to the model
 *   it names and not to any root, and with each {@link Report} of a {@link ModelStatus} and the day
 *   it took effect, so that one revoked, or compromised and not certified again since, is refused.
 *   {@link MetadataService} reads them from the FIDO Metadata Service, version 3, with this
 *   package's own code whatever module is in use.
 * - {@link RelyingParty.beginRegistration} and {@link RelyingParty.beginAuthentication} draw a
 *   challenge and write the options a browser's `parseCreationOptionsFromJSON()` and
 *   `parseRequestOptionsFromJSON()` read, with the {@link Ceremony} the caller keeps until the
 *   browser answers.
 * - {@link RegistrationResponse} and {@link AuthenticationResponse}, what the browser's `toJSON()`
 *   hands back, read within {@link MOST_RESPONSE_BYTES}.
 * - {@link RelyingParty.register} checks a registration and answers the passkey's
 *   {@link CredentialRecord}; {@link RelyingParty.authenticate} checks an assertion against that
 *   record and answers it brought up to date.
 * - {@link AppAttest}, Apple's App Attest, which a server checks an app's key with: the attestation
 *   an app makes of a key in the Secure Enclave, checked in Apple's order to
 *   {@link APP_ATTESTATION_ROOT} and answered as the {@link AppKey} the server keeps, and the
 *   assertions the app signs with it afterwards, each counted, for the App IDs and the
 *   {@link Environment}s it takes.
 * - {@link AndroidAttest}, Android's key attestation outside Web Authentication, its counterpart for
 *   an app's key in an Android phone's keystore: the chain the keystore answers, checked to
 *   {@link ANDROID_ATTESTATION_ROOTS} or the caller's, for a key made with the server's challenge
 *   for an app it takes, kept at the {@link SecurityLevel} it takes or above.
 * - {@link unverifiedKeyDescription}, what an Android phone says of a key, read out of the key's
 *   certificate by itself for a server that checks the chain its own way: a claim, and no proof,
 *   until what {@link KeyDescription} lists has been checked. {@link AndroidAttest} checks all of it.
 * - {@link AuthenticatorData}, the authenticator's data read within bounds.
 * - Each refusal is a {@link WebAuthnError} whose kind is the same in every language. The kinds are
 *   for the caller's logs: a person is shown one refusal whatever the kind, since one that tells a
 *   wrong origin from a wrong challenge from a wrong signature answers whoever probes it.
 *
 * Nothing is kept, and nothing is fetched but by {@link MetadataService.fetch}, with what the caller
 * sends by: the caller stores the ceremony and the records, and an app's keys, hands them back with
 * the browser's answer and the time, and drops a ceremony once it is answered, taken or refused, so
 * that a challenge is answered once. No certificate of an attestation has its revocation looked up:
 * the roots, and which of them the relying party still trusts, are its own, and so is fetching
 * Google's status list. The revocation lists of authorities are asked of the certificates that sign
 * FIDO's metadata alone, as its specification requires.
 */

export {
    ANDROID_ATTESTATION_ROOTS,
    type AndroidApp,
    AndroidAttest,
    type AndroidAttestConfiguration,
    type AndroidAttested,
    SECURITY_LEVELS,
    type SecurityLevel,
} from './androidAttest.ts';
export {
    APP_ATTESTATION_ROOT,
    type AppAsserted,
    AppAttest,
    type AppAttestConfiguration,
    type AppAttested,
} from './appAttest.ts';
export { AppKey, ENVIRONMENTS, type Environment } from './appKey.ts';
export { AuthenticatorData, type Attested } from './authData.ts';
export {
    ALGORITHMS,
    CHALLENGE_LENGTH,
    FEWEST_CHALLENGE_BYTES,
    FEWEST_LIFETIME,
    LIFETIME,
    MOST_APP_ID_BYTES,
    MOST_CEREMONY_BYTES,
    MOST_CHALLENGE_BYTES,
    MOST_CLIENT_DATA_BYTES,
    MOST_CONFIGURATION_BYTES,
    MOST_EXTENSION_BYTES,
    MOST_ID_BYTES,
    MOST_LIFETIME,
    MOST_LISTED,
    MOST_METADATA_BYTES,
    MOST_MODEL_KEYS,
    MOST_MODEL_ROOTS,
    MOST_MODELS,
    MOST_NAME_BYTES,
    MOST_RECORD_BYTES,
    MOST_RESPONSE_BYTES,
    MOST_SKEW,
    MOST_STATEMENTS,
    MOST_TRANSPORT_CHARS,
    MOST_TRANSPORTS,
    MOST_USER_BYTES,
} from './bounds.ts';
export { Begun, Ceremony, type User } from './ceremony.ts';
export type { Random } from '@nightworksio/lunarlight-shared';
export type { Authenticated, Registered } from './check.ts';
export { KINDS, type Kind, WebAuthnError, says } from './error.ts';
export {
    type AndroidPackage,
    KEY_ORIGINS,
    type KeyDescription,
    type KeyOrigin,
    unverifiedKeyDescription,
} from './keyDescription.ts';
export {
    type Anchor,
    type Loosened,
    METADATA_ROOT,
    METADATA_SIGNER,
    METADATA_URL,
    MetadataService,
} from './metadata.ts';
export { METADATA_KINDS, MetadataError, type MetadataKind } from './metadataError.ts';
export {
    ATTACHMENTS,
    type Attachment,
    type Judging,
    MODEL_STATUSES,
    Model,
    type ModelMembers,
    type ModelStatus,
    Models,
    type Overdue,
    REFUSED_STATUSES,
    type Report,
} from './models.ts';
export { RelyingParty } from './party.ts';
export { type Attestation, CredentialRecord } from './record.ts';
export { AuthenticationResponse, RegistrationResponse } from './response.ts';
export { StatusList } from './status.ts';
export { VERSION, requireWasm, useWasm, whyNot } from './wasm.ts';
export { ModuleRequired } from '@nightworksio/lunarlight-handoff';
export type {
    Backup,
    Configuration,
    Counter,
    Discoverable,
    Format,
    Keystore,
    Roots,
    UnnamedTop,
    Unrooted,
    UserVerification,
} from './settings.ts';
