import { type Item } from '../../cbor/src/index.ts';
import { type Algorithm, type CoseKey, type PublicKey, type Verify, x509 } from '../../crypto/src/index.ts';
import { type Attestation } from './record.ts';
import { type Format, type Keystore, type Settings, type Unrooted } from './settings.ts';
import type { StatusList } from './status.ts';
/** The attestation object, read: its format's name, its statement as written, and the authenticator data. */
export interface AttestationObject {
    readonly format: string;
    readonly statement: Uint8Array<ArrayBuffer>;
    readonly authData: Uint8Array<ArrayBuffer>;
}
/**
 * The attestation object `bytes` hold: a CBOR map of `fmt`, a text, `attStmt`, a map, or a list in
 * its place where the format is `compound`, and `authData`, bytes, each once and nothing else,
 * read within the cbor package's own limits, and nothing after it.
 */
export declare function readAttestationObject(bytes: Uint8Array<ArrayBuffer>): AttestationObject;
/** What a statement is checked against: the ceremony's data, and the passkey the authenticator data attests. */
export interface Signed {
    /** The authenticator data, as it is written. */
    readonly authData: Uint8Array<ArrayBuffer>;
    /** The SHA-256 of the client data. */
    readonly clientHash: Uint8Array<ArrayBuffer>;
    /** The SHA-256 of the relying party's id the authenticator data names. */
    readonly rpIdHash: Uint8Array<ArrayBuffer>;
    /** The passkey's id. */
    readonly id: Uint8Array<ArrayBuffer>;
    /** The AAGUID of the authenticator's model. */
    readonly aaguid: Uint8Array<ArrayBuffer>;
    /** The passkey's key. */
    readonly key: CoseKey;
    /** The COSE number the passkey's key names its algorithm by. */
    readonly algorithm: number;
}
/** What every format but `fido-u2f` signs or names: the authenticator data, then the client data's hash. */
export declare function message(signed: Signed): Uint8Array<ArrayBuffer>;
/**
 * What a chain is checked to, and what is taken of an attestation: the roots the relying party
 * gives for the format, whether a chain that reaches none is taken, where an Android key may be
 * kept and the status list its chain is checked against, and the moment of the ceremony.
 */
export interface Trust {
    readonly roots: readonly x509.Certificate[];
    readonly unrooted: Unrooted;
    readonly keystore: Keystore;
    readonly statusList: StatusList | undefined;
    readonly now: Date;
}
/** The certificates' bytes an `x5c` holds: the attestation's own, then those of the authorities above it. */
export interface X5c {
    readonly own: Uint8Array<ArrayBuffer>;
    readonly above: readonly Uint8Array<ArrayBuffer>[];
}
/** A statement's members, each read where it is written and is of its type. */
export interface Statement {
    alg?: bigint;
    sig?: Uint8Array<ArrayBuffer>;
    x5c?: X5c;
    ver?: string;
    certInfo?: Uint8Array<ArrayBuffer>;
    pubArea?: Uint8Array<ArrayBuffer>;
}
/**
 * The members of `item`, a map, where each is one of `names` and of its type: `alg` an integer,
 * `ver` a text, `x5c` 1 to `MOST_CHAIN` certificates' bytes, and the rest bytes.
 */
export declare function readStatement(item: Item, names: readonly string[]): Statement;
/** The `x5c` `item` is: a list of 1 to `MOST_CHAIN` certificates' bytes. */
export declare function chain(item: Item): X5c | undefined;
/**
 * Checks the statement of `format`, written as `statement`, over `signed`, each chain to the roots
 * `settings` give for its format at `now`, and says what it vouched for.
 */
export declare function checked(verify: Verify, format: Format, statement: Uint8Array<ArrayBuffer>, signed: Signed, settings: Settings, now: Date): Promise<Attestation>;
/** The certificates of an `x5c`, read: the attestation's own, and the whole chain, that one first. */
export declare function certificates(x5c: X5c): [x509.Certificate, x509.Certificate[]];
/** Whether the AAGUID `own` names, where it names one, is `aaguid`: an `OCTET STRING` of 16 bytes inside the extension's own. */
export declare function sameModel(own: x509.Certificate, aaguid: Uint8Array<ArrayBuffer>): void;
/** Whether an AAGUID extension `own` carries is one a reader that does not understand it may pass over. */
export declare function aaguidNotCritical(own: x509.Certificate): boolean;
/**
 * The algorithm the COSE number `alg` names, where it signs with a key of `key`'s kind: RSA over
 * SHA-1 only where `sha1` says a TPM's attestation may be signed with it, which no other is.
 */
export declare function signingAlgorithm(alg: bigint, key: PublicKey, sha1?: boolean): Algorithm;
/** Checks the attestation's signature `signature` of `bytes` by `key` under `algorithm`. */
export declare function signedBy(verify: Verify, algorithm: Algorithm, key: PublicKey, bytes: Uint8Array<ArrayBuffer>, signature: Uint8Array<ArrayBuffer>): Promise<void>;
/**
 * What `certificates` vouches for, checked to `trust`'s roots, with the dates of the attestation's
 * own certificate set aside where `dated` is false, as only an Android key's are: `certified` where
 * it reaches one of them, and `uncertified` where it reaches none and the relying party allows that.
 */
export declare function rooted(verify: Verify, trust: Trust, certificates: readonly x509.Certificate[], dated?: boolean): Promise<Attestation>;
/**
 * Whether `signature` is `key`'s of `bytes`, under `algorithm`. Web Authentication writes an ECDSA
 * signature as DER, and the ports take `r` and `s` at the length of the curve, so it is converted
 * here; one that is not DER does not hold. A verifier that will not check it throws
 * `unverifiable`.
 */
export declare function holds(verify: Verify, algorithm: Algorithm, key: PublicKey, bytes: Uint8Array<ArrayBuffer>, signature: Uint8Array<ArrayBuffer>): Promise<boolean>;
