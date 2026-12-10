// The attestation object, and the formats its statement is checked in.

import { Document, type Entries } from '@nightworksio/lunarlight-cbor';
import {
    type CoseKey,
    CryptoError,
    type Verify,
    curveOf,
    signatureFromDer,
} from '@nightworksio/lunarlight-crypto';

import { WebAuthnError, refuse } from './error.ts';
import type { Attestation } from './record.ts';
import type { Format } from './settings.ts';

/** The attestation object, read: its format's name, its statement as written, and the authenticator data. */
export interface AttestationObject {
    readonly format: string;
    readonly statement: Uint8Array<ArrayBuffer>;
    readonly authData: Uint8Array<ArrayBuffer>;
}

/**
 * The attestation object `bytes` hold: a CBOR map of `fmt`, a text, `attStmt`, a map, and
 * `authData`, bytes, each once and nothing else, read within the cbor package's own limits, and
 * nothing after it.
 */
export function readAttestationObject(bytes: Uint8Array): AttestationObject {
    let entries: Entries | undefined;
    try {
        entries = Document.read(bytes).root().map();
    } catch {
        entries = undefined;
    }
    let format: string | undefined;
    let statement: Uint8Array<ArrayBuffer> | undefined;
    let authData: Uint8Array<ArrayBuffer> | undefined;
    for (const [name, value] of entries?.pairs() ?? []) {
        switch (name.text()) {
            case 'fmt':
                format = value.text();
                break;
            case 'attStmt':
                statement = value.map() === undefined ? undefined : value.raw();
                break;
            case 'authData':
                authData = value.bytes();
                break;
            default:
                return refuse('attestation_object');
        }
    }
    if (format === undefined || statement === undefined || authData === undefined) {
        return refuse('attestation_object');
    }
    return { format, statement, authData };
}

/** What a statement's signature is over, and with which key. */
export interface Signed {
    /** The authenticator data and the SHA-256 of the client data, one after the other. */
    readonly message: Uint8Array<ArrayBuffer>;
    /** The passkey's key. */
    readonly key: CoseKey;
    /** The COSE number the passkey's key names its algorithm by. */
    readonly algorithm: number;
}

/** Checks the statement of `format`, written as `statement`, over `signed`, and says what it vouched for. */
export async function checked(
    verify: Verify,
    format: Format,
    statement: Uint8Array,
    signed: Signed,
): Promise<Attestation> {
    const members = Document.read(statement).root().map();
    if (members === undefined) {
        return refuse('attestation_statement');
    }
    if (format === 'none') {
        return members.size === 0 ? 'none' : refuse('attestation_statement');
    }
    let algorithm: bigint | undefined;
    let signature: Uint8Array<ArrayBuffer> | undefined;
    let chain = false;
    for (const [name, value] of members.pairs()) {
        switch (name.text()) {
            case 'alg':
                algorithm = value.integer()?.toBigInt();
                break;
            case 'sig':
                signature = value.bytes();
                break;
            case 'x5c':
                chain = true;
                break;
            default:
                return refuse('attestation_statement');
        }
    }
    if (algorithm === undefined || signature === undefined) {
        return refuse('attestation_statement');
    }
    // A statement with a certificate is checked by its chain, to roots the relying party gives, and
    // none is given here.
    if (chain) {
        return refuse('no_root');
    }
    // Self-attestation: the passkey signed the statement itself, under its own algorithm.
    if (algorithm !== BigInt(signed.algorithm)) {
        return refuse('attestation_algorithm');
    }
    return (await holds(verify, signed.key, signed.message, signature))
        ? 'self'
        : refuse('attestation_signature');
}

/**
 * Whether `signature` is `key`'s of `message`, under the algorithm the key is for. Web
 * Authentication writes an ECDSA signature as DER, and the ports take `r` and `s` at the length of
 * the curve, so it is converted here; one that is not DER does not hold. A verifier that will not
 * check it throws `unverifiable`.
 */
export async function holds(
    verify: Verify,
    key: CoseKey,
    message: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
    const curve = curveOf(key.key().kind());
    const fixed = curve === undefined ? signature : signatureFromDer(curve, signature);
    if (fixed === undefined) {
        return false;
    }
    try {
        return await verify(key.algorithm(), key.key(), message, fixed);
    } catch (error) {
        if (error instanceof CryptoError) {
            throw new WebAuthnError('unverifiable', error);
        }
        throw error;
    }
}
