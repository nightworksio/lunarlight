import { type Verify, x509 } from '../../crypto/src/index.ts';
import { AppKey, type Environment } from './appKey.ts';
import { type X5c } from './attestation.ts';
/**
 * Apple App Attestation Root CA, the root every App Attest chain reaches, as Apple publishes it at
 * https://www.apple.com/certificateauthority/Apple_App_Attestation_Root_CA.pem: DER in base64 with
 * padding, as a configuration writes a root. It holds until 15 March 2045.
 */
export declare const APP_ATTESTATION_ROOT = "MIICITCCAaegAwIBAgIQC/O+DvHN0uD7jG5yH2IXmDAKBggqhkjOPQQDAzBSMSYwJAYDVQQDDB1BcHBsZSBBcHAgQXR0ZXN0YXRpb24gUm9vdCBDQTETMBEGA1UECgwKQXBwbGUgSW5jLjETMBEGA1UECAwKQ2FsaWZvcm5pYTAeFw0yMDAzMTgxODMyNTNaFw00NTAzMTUwMDAwMDBaMFIxJjAkBgNVBAMMHUFwcGxlIEFwcCBBdHRlc3RhdGlvbiBSb290IENBMRMwEQYDVQQKDApBcHBsZSBJbmMuMRMwEQYDVQQIDApDYWxpZm9ybmlhMHYwEAYHKoZIzj0CAQYFK4EEACIDYgAERTHhmLW07ATaFQIEVwTtT4dyctdhNbJhFs/Ii2FdCgAHGbpphY3+d8qjuDngIN3WVhQUBHAoMeQ/cLiP1sOUtgjqK9auYen1mMEvRq9Sk3Jm5X8U62H+xTD3FE9TgS41o0IwQDAPBgNVHRMBAf8EBTADAQH/MB0GA1UdDgQWBBSskRBTM72+aEH/pwyp5frq5eWKoTAOBgNVHQ8BAf8EBAMCAQYwCgYIKoZIzj0EAwMDaAAwZQIwQgFGnByvsiVbpTKwSga0kP0e8EeDS4+sQmTvb7vn53O5+FRXgeLhpJ06ysC5PrOyAjEAp5U4xDgEgllF7En3VcE3iexZZtKeYnpqtijVoyFraWVIyd/dganmrduC1bmTBGwD";
/** What an App Attest check is configured with. */
export interface AppAttestConfiguration {
    /** The App IDs of the apps taken: each a Team ID, a dot and a bundle ID. */
    readonly appIds: readonly string[];
    /** The environments taken, production alone by default. */
    readonly environments?: readonly Environment[];
    /** The roots a chain is checked to, Apple App Attestation Root CA by default. */
    readonly roots?: readonly x509.Certificate[];
}
/** An app's key attested: the key, for the caller to keep, and what the attestation said beside it. */
export interface AppAttested {
    /** The app's key, for the caller to keep under the user and the device. */
    readonly key: AppKey;
    /**
     * The receipt Apple wrote beside the attestation, which the caller hands back to Apple to learn
     * how many keys the device has attested, a sign of a device that serves many copies of the app.
     */
    readonly receipt: Uint8Array<ArrayBuffer>;
    /**
     * How the app was distributed, as Apple numbers it, where the authenticator data says: 4 through
     * the App Store, 2 through TestFlight, 3 signed for development, and others.
     */
    readonly validationCategory: number | undefined;
    /** The app's version, where the authenticator data says. */
    readonly bundleVersion: string | undefined;
}
/**
 * An assertion taken: the key with its counter brought up to date, for the caller to keep in place
 * of the one it gave, and what the assertion said beside it.
 */
export interface AppAsserted {
    /** The key, its counter brought up to date. */
    readonly key: AppKey;
    /** How the app was distributed, as Apple numbers it, where the authenticator data says. */
    readonly validationCategory: number | undefined;
    /** The app's version, where the authenticator data says. */
    readonly bundleVersion: string | undefined;
}
/**
 * How App Attest's attestations and assertions are checked: the App IDs of the apps taken, the
 * environments taken, and the roots a chain must reach, Apple's by default. It is built once, by
 * {@link AppAttest.of} or {@link AppAttest.fromJson}, and a configuration that could not hold is
 * refused then.
 *
 * Its signatures are checked by `@nightworksio/lunarlight-crypto-rustcrypto`'s `verify` unless the
 * caller hands over another.
 */
export declare class AppAttest {
    #private;
    private constructor();
    /**
     * The check `configuration` describes, with production alone and Apple's root where it names
     * none. Each value is read as what it is, since a caller in JavaScript may hand over any: one
     * not of its type, or an environment not one there is, is refused as `configuration`. It then
     * throws a `WebAuthnError` of the first that does not hold: `app_id`, no App ID, or one not a
     * Team ID, a dot and a bundle ID or given twice; `configuration`, no environment, or one given
     * twice; and `roots`, roots given and none, or one given twice. Every list is copied and frozen.
     */
    static of(configuration: AppAttestConfiguration): AppAttest;
    /**
     * The check a configuration's JSON describes, as the Rust crate reads it: an object with
     * `app_ids`, a list of App IDs, and, each where the default is not wanted, `environments`, a
     * list of their names, and `roots`, a list of certificates in DER, each in base64 with its
     * padding. It throws a `WebAuthnError` of `configuration` where the JSON is longer than
     * {@link MOST_CONFIGURATION_BYTES} or is not such an object, a member is not of its type or an
     * environment is not one there is; of `roots` where a root is not a certificate in base64; and
     * as {@link AppAttest.of} refuses.
     */
    static fromJson(json: string | Uint8Array): AppAttest;
    /** The App IDs of the apps it takes. */
    appIds(): readonly string[];
    /** The environments it takes. */
    environments(): readonly Environment[];
    /** The roots a chain is checked to. */
    roots(): readonly x509.Certificate[];
    /**
     * Checks `attestation`, the attestation object an app's `attestKey(_:clientDataHash:)` made of
     * the key whose id is `keyId` over `clientDataHash`, at `now`, and answers the key. It is read
     * before it is checked: the attestation object (`attestation_object`) of the format
     * `apple-appattest` (`unsupported_format`), its statement of `x5c` and `receipt` alone
     * (`attestation_statement`), and its authenticator data, which attests a key
     * (`authenticator_data`). It is then checked in Apple's order: the certificates are read
     * (`certificate`) and are a chain to the roots (`chain`, `no_root`); the certificate names the
     * nonce (`nonce`); its key is the key id's (`key_id`); the data is of an App ID taken
     * (`rp_id_hash`); its counter is 0 (`counter`); its environment is taken (`environment`); and
     * its credential id is the key id (`key_id`). It rejects with a `WebAuthnError` of the first
     * check that fails; a verifier that would not check a certificate's signature leaves the chain
     * unchecked, so it is refused as `chain`.
     */
    attest(keyId: Uint8Array, attestation: Uint8Array, clientDataHash: Uint8Array, now: Date, verify?: Verify): Promise<AppAttested>;
    /**
     * Checks `assertion`, what an app's `generateAssertion(_:clientDataHash:)` made with `key` over
     * `clientDataHash`, and answers the key with its counter brought up to date. It is refused by
     * the first check it fails, in this order: the assertion is a CBOR map of `signature` and
     * `authenticatorData`, each bytes, and nothing else (`assertion`); the authenticator data
     * attests no key (`authenticator_data`); the signature holds (`signature`); the data is of the
     * key's App ID, which this check takes (`rp_id_hash`); the key's environment is taken
     * (`environment`); and the counter went up (`counter`). It rejects with a `WebAuthnError` of
     * that check, and of `unverifiable` where the verifier would not check the signature.
     */
    assert(key: AppKey, assertion: Uint8Array, clientDataHash: Uint8Array, verify?: Verify): Promise<AppAsserted>;
}
/**
 * The certificates and the receipt an App Attest statement holds: a map of `x5c`, 1 to
 * `MOST_CHAIN` certificates' bytes, the credential certificate first, and `receipt`, bytes, each
 * once and nothing else. @internal
 */
export declare function statement(written: Uint8Array<ArrayBuffer>): [X5c, Uint8Array<ArrayBuffer>];
/**
 * The signature and the authenticator data an assertion holds: a CBOR map of `signature` and
 * `authenticatorData`, each bytes, each once and nothing else, and nothing after it. @internal
 */
export declare function readAssertion(assertion: Uint8Array<ArrayBuffer>): [Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>];
