// Apple's App Attest, as the Rust crate's `AppAttest` checks it: a key an app made in the Secure
// Enclave of an Apple device, which Apple vouches is a genuine instance of the app, and the
// assertions the app signs with it afterwards.
//
// App Attest writes Web Authentication's shapes, an attestation object and authenticator data, and
// checks them in its own order, which Apple gives in "Validating apps that connect to your server"
// (https://developer.apple.com/documentation/devicecheck/validating-apps-that-connect-to-your-server).
// An attestation is checked in that order, after it is read whole: the chain to Apple's App
// Attestation Root CA; the nonce, the SHA-256 of the authenticator data and of the client data's
// hash, in the credential certificate's extension `1.2.840.113635.100.8.2`; the certificate's key
// whose SHA-256 is the key id the app named; the RP ID hash of an App ID taken; a counter of 0;
// the AAGUID of an environment taken; and the credential id the key id. An assertion's signature
// is the key's, ES256 over the nonce; its RP ID hash that of the key's App ID; and its counter
// went up. Apple's own sample, in its "Attestation object validation guide", is among the vectors.
//
// The client data's hash is the one the app handed over: Apple has the app hash the server's
// challenge, or the request it signs, with SHA-256, and its sample hands over the challenge itself,
// so the caller, who knows which, hands the hash over as the app made it. Since 2025 the
// authenticator data carries two extensions after the attested data without the flag that says
// extensions follow, and each is answered where it is written. An app for macOS, named by its
// code-signing requirement, is not read: no App ID a check takes is written as one.

import { fromBase64, joined, same, sha256, utf8 } from '@nightworksio/lunarlight-bytes';
import { Document } from '@nightworksio/lunarlight-cbor';
import { type Verify, x509 } from '@nightworksio/lunarlight-crypto';
import { verify as verified } from '@nightworksio/lunarlight-crypto-rustcrypto';

import { NONCE, nonce } from './apple.ts';
import { AppKey, ENVIRONMENTS, type Environment, isAppId } from './appKey.ts';
import {
    type Trust,
    type X5c,
    certificates,
    chain,
    holds,
    readAttestationObject,
    rooted,
} from './attestation.ts';
import { AuthenticatorData } from './authData.ts';
import { MOST_CONFIGURATION_BYTES } from './bounds.ts';
import { readOr, refuse } from './error.ts';
import { JsonObject } from './object.ts';

/**
 * Apple App Attestation Root CA, the root every App Attest chain reaches, as Apple publishes it at
 * https://www.apple.com/certificateauthority/Apple_App_Attestation_Root_CA.pem: DER in base64 with
 * padding, as a configuration writes a root. It holds until 15 March 2045.
 */
export const APP_ATTESTATION_ROOT =
    'MIICITCCAaegAwIBAgIQC/O+DvHN0uD7jG5yH2IXmDAKBggqhkjOPQQDAzBSMSYwJAYDVQQDDB1BcHBsZSBBcHAgQXR0ZXN0YXRpb24gUm9vdCBDQTETMBEGA1UECgwKQXBwbGUgSW5jLjETMBEGA1UECAwKQ2FsaWZvcm5pYTAeFw0yMDAzMTgxODMyNTNaFw00NTAzMTUwMDAwMDBaMFIxJjAkBgNVBAMMHUFwcGxlIEFwcCBBdHRlc3RhdGlvbiBSb290IENBMRMwEQYDVQQKDApBcHBsZSBJbmMuMRMwEQYDVQQIDApDYWxpZm9ybmlhMHYwEAYHKoZIzj0CAQYFK4EEACIDYgAERTHhmLW07ATaFQIEVwTtT4dyctdhNbJhFs/Ii2FdCgAHGbpphY3+d8qjuDngIN3WVhQUBHAoMeQ/cLiP1sOUtgjqK9auYen1mMEvRq9Sk3Jm5X8U62H+xTD3FE9TgS41o0IwQDAPBgNVHRMBAf8EBTADAQH/MB0GA1UdDgQWBBSskRBTM72+aEH/pwyp5frq5eWKoTAOBgNVHQ8BAf8EBAMCAQYwCgYIKoZIzj0EAwMDaAAwZQIwQgFGnByvsiVbpTKwSga0kP0e8EeDS4+sQmTvb7vn53O5+FRXgeLhpJ06ysC5PrOyAjEAp5U4xDgEgllF7En3VcE3iexZZtKeYnpqtijVoyFraWVIyd/dganmrduC1bmTBGwD';

/** The format an App Attest attestation object names. */
const FORMAT = 'apple-appattest';

/** The extension naming how the app was distributed. */
const CATEGORY = 'apple_validation_category_01';

/** The extension naming the app's version. */
const VERSION = 'apple_bundle_version_01';

/** The members of a configuration's JSON, in the order they are read in. */
const MEMBERS: readonly string[] = ['app_ids', 'environments', 'roots'];

/** The AAGUID the authenticator data names each environment by. */
const AAGUIDS: Readonly<Record<Environment, Uint8Array<ArrayBuffer>>> = {
    production: utf8('appattest\0\0\0\0\0\0\0'),
    development: utf8('appattestdevelop'),
};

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

/** What the extensions of App Attest's authenticator data say of the app, where they say it. */
interface Launched {
    readonly validationCategory: number | undefined;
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
export class AppAttest {
    readonly #appIds: readonly string[];
    readonly #environments: readonly Environment[];
    readonly #roots: readonly x509.Certificate[];

    private constructor(
        appIds: readonly string[],
        environments: readonly Environment[],
        roots: readonly x509.Certificate[],
    ) {
        this.#appIds = appIds;
        this.#environments = environments;
        this.#roots = roots;
    }

    /**
     * The check `configuration` describes, with production alone and Apple's root where it names
     * none. Each value is read as what it is, since a caller in JavaScript may hand over any: one
     * not of its type, or an environment not one there is, is refused as `configuration`. It then
     * throws a `WebAuthnError` of the first that does not hold: `app_id`, no App ID, or one not a
     * Team ID, a dot and a bundle ID or given twice; `configuration`, no environment, or one given
     * twice; and `roots`, roots given and none, or one given twice. Every list is copied and frozen.
     */
    static of(configuration: AppAttestConfiguration): AppAttest {
        const appIds = Object.freeze(texts(configuration.appIds));
        const environments = Object.freeze(
            list(configuration.environments ?? ['production']).map(environment),
        );
        const roots = Object.freeze(
            configuration.roots === undefined
                ? [root(APP_ATTESTATION_ROOT)]
                : list(configuration.roots).map(certificate),
        );
        if (appIds.length === 0 || !listedOnce(appIds, isAppId)) {
            refuse('app_id');
        }
        if (environments.length === 0 || !listedOnce(environments, () => true)) {
            refuse('configuration');
        }
        const twice = roots.some((one, at) =>
            roots.slice(0, at).some((other) => same(other.der(), one.der())),
        );
        if (roots.length === 0 || twice) {
            refuse('roots');
        }
        return new AppAttest(appIds, environments, roots);
    }

    /**
     * The check a configuration's JSON describes, as the Rust crate reads it: an object with
     * `app_ids`, a list of App IDs, and, each where the default is not wanted, `environments`, a
     * list of their names, and `roots`, a list of certificates in DER, each in base64 with its
     * padding. It throws a `WebAuthnError` of `configuration` where the JSON is longer than
     * {@link MOST_CONFIGURATION_BYTES} or is not such an object, a member is not of its type or an
     * environment is not one there is; of `roots` where a root is not a certificate in base64; and
     * as {@link AppAttest.of} refuses.
     */
    static fromJson(json: string | Uint8Array): AppAttest {
        const members = JsonObject.read(
            typeof json === 'string' ? utf8(json) : json,
            MOST_CONFIGURATION_BYTES,
            'configuration',
        );
        if (members.names().some((name) => !MEMBERS.includes(name))) {
            return members.refuse();
        }
        const appIds = texts(members.list('app_ids'));
        const named = members.value('environments');
        const environments =
            named === undefined ? undefined : texts(named).map(environment);
        const written = members.value('roots');
        const roots = written === undefined ? undefined : texts(written).map(root);
        return AppAttest.of({
            appIds,
            ...(environments === undefined ? {} : { environments }),
            ...(roots === undefined ? {} : { roots }),
        });
    }

    /** The App IDs of the apps it takes. */
    appIds(): readonly string[] {
        return this.#appIds;
    }

    /** The environments it takes. */
    environments(): readonly Environment[] {
        return this.#environments;
    }

    /** The roots a chain is checked to. */
    roots(): readonly x509.Certificate[] {
        return this.#roots;
    }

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
     * check that fails, and of `unverifiable` where the verifier would not check a signature.
     */
    async attest(
        keyId: Uint8Array,
        attestation: Uint8Array,
        clientDataHash: Uint8Array,
        now: Date,
        verify: Verify = verified,
    ): Promise<AppAttested> {
        const object = readAttestationObject(Uint8Array.from(attestation));
        if (object.format !== FORMAT) {
            return refuse('unsupported_format');
        }
        const [x5c, receipt] = statement(object.statement);
        const data = AuthenticatorData.readUnflagged(object.authData);
        const attested = data.attested ?? refuse('authenticator_data');
        const launched = launchedBy(data.extensions);
        const [credential, chained] = certificates(x5c);
        const trust: Trust = {
            roots: this.#roots,
            unrooted: 'refused',
            keystore: 'hardware',
            statusList: undefined,
            now,
        };
        await rooted(verify, trust, chained);
        const expected = sha256(joined([object.authData, Uint8Array.from(clientDataHash)]));
        const extension = credential.extension(NONCE);
        const named = extension === undefined ? undefined : nonce(extension.value());
        if (named === undefined || !same(named, expected)) {
            return refuse('nonce');
        }
        const material = credential.key().material();
        if (material.kind !== 'ec' || material.curve !== 'P-256') {
            return refuse('key_id');
        }
        if (!same(sha256(material.point), keyId)) {
            return refuse('key_id');
        }
        const appId =
            this.#appIds.find((one) => same(data.rpIdHash, sha256(utf8(one)))) ??
            refuse('rp_id_hash');
        if (data.signCount !== 0) {
            return refuse('counter');
        }
        const environment =
            this.#environments.find((one) => same(AAGUIDS[one], attested.aaguid)) ??
            refuse('environment');
        if (!same(attested.id, keyId)) {
            return refuse('key_id');
        }
        return {
            key: new AppKey(material.point, credential.key(), appId, environment, 0),
            receipt,
            ...launched,
        };
    }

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
    async assert(
        key: AppKey,
        assertion: Uint8Array,
        clientDataHash: Uint8Array,
        verify: Verify = verified,
    ): Promise<AppAsserted> {
        const [signature, authData] = readAssertion(Uint8Array.from(assertion));
        const data = AuthenticatorData.readUnflagged(authData);
        if (data.attested !== undefined) {
            return refuse('authenticator_data');
        }
        const launched = launchedBy(data.extensions);
        const signed = sha256(joined([authData, Uint8Array.from(clientDataHash)]));
        if (!(await holds(verify, 'EcdsaP256Sha256', key.publicKey, signed, signature))) {
            return refuse('signature');
        }
        if (
            !this.#appIds.includes(key.appId) ||
            !same(data.rpIdHash, sha256(utf8(key.appId)))
        ) {
            return refuse('rp_id_hash');
        }
        if (!this.#environments.includes(key.environment)) {
            return refuse('environment');
        }
        if (data.signCount <= key.counter) {
            return refuse('counter');
        }
        return { key: key.counted(data.signCount), ...launched };
    }
}

/**
 * What `extensions`, a CBOR map named by texts, say of the app, where any are written: the category
 * four bytes of a number written little-endian, the version a text, and the others passed over.
 */
function launchedBy(extensions: Uint8Array<ArrayBuffer> | undefined): Launched {
    let validationCategory: number | undefined;
    let bundleVersion: string | undefined;
    if (extensions !== undefined) {
        const root = readOr('authenticator_data', () => Document.read(extensions).root());
        const members = root.map() ?? refuse('authenticator_data');
        for (const [name, value] of members.pairs()) {
            const named = name.text();
            if (named === CATEGORY) {
                const bytes = value.bytes();
                if (bytes?.length !== 4) {
                    return refuse('authenticator_data');
                }
                validationCategory = new DataView(bytes.buffer, bytes.byteOffset).getUint32(
                    0,
                    true,
                );
            } else if (named === VERSION) {
                bundleVersion = value.text() ?? refuse('authenticator_data');
            }
        }
    }
    return { validationCategory, bundleVersion };
}

/**
 * The certificates and the receipt an App Attest statement holds: a map of `x5c`, 1 to
 * `MOST_CHAIN` certificates' bytes, the credential certificate first, and `receipt`, bytes, each
 * once and nothing else. @internal
 */
export function statement(written: Uint8Array<ArrayBuffer>): [X5c, Uint8Array<ArrayBuffer>] {
    const root = readOr('attestation_statement', () => Document.read(written).root());
    const members = root.map() ?? refuse('attestation_statement');
    let x5c: X5c | undefined;
    let receipt: Uint8Array<ArrayBuffer> | undefined;
    for (const [name, value] of members.pairs()) {
        const named = name.text();
        if (named === 'x5c') {
            x5c = chain(value) ?? refuse('attestation_statement');
        } else if (named === 'receipt') {
            receipt = value.bytes() ?? refuse('attestation_statement');
        } else {
            return refuse('attestation_statement');
        }
    }
    return x5c === undefined || receipt === undefined
        ? refuse('attestation_statement')
        : [x5c, receipt];
}

/**
 * The signature and the authenticator data an assertion holds: a CBOR map of `signature` and
 * `authenticatorData`, each bytes, each once and nothing else, and nothing after it. @internal
 */
export function readAssertion(
    assertion: Uint8Array<ArrayBuffer>,
): [Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>] {
    const root = readOr('assertion', () => Document.read(assertion).root());
    const members = root.map() ?? refuse('assertion');
    let signature: Uint8Array<ArrayBuffer> | undefined;
    let authData: Uint8Array<ArrayBuffer> | undefined;
    for (const [name, value] of members.pairs()) {
        const named = name.text();
        if (named === 'signature') {
            signature = value.bytes();
        } else if (named === 'authenticatorData') {
            authData = value.bytes();
        } else {
            return refuse('assertion');
        }
    }
    return signature === undefined || authData === undefined
        ? refuse('assertion')
        : [signature, authData];
}

/** The root `written` writes, a certificate in DER in base64 with padding. */
function root(written: string): x509.Certificate {
    return readOr('roots', () => x509.Certificate.read(fromBase64(written) ?? refuse('roots')));
}

/** `value` as a certificate already read. */
function certificate(value: unknown): x509.Certificate {
    return value instanceof x509.Certificate ? value : refuse('configuration');
}

/** `value` as the name of an environment. */
function environment(value: unknown): Environment {
    return ENVIRONMENTS.find((one) => one === value) ?? refuse('configuration');
}

/** `value` as a list. */
function list(value: unknown): readonly unknown[] {
    return Array.isArray(value) ? value : refuse('configuration');
}

/** `value` as a list of texts. */
function texts(value: unknown): string[] {
    return list(value).map((item) => (typeof item === 'string' ? item : refuse('configuration')));
}

/** Whether every item of `items` is `fit` and none is given twice. */
function listedOnce<T>(items: readonly T[], fit: (item: T) => boolean): boolean {
    return items.every((item, at) => fit(item) && !items.slice(0, at).includes(item));
}
