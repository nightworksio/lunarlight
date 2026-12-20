import { type CoseKey } from '../../crypto/src/index.ts';
import { type Format } from './settings.ts';
/**
 * What the authenticator's attestation vouched for: nothing (`none`); that it holds the key, which
 * it signed with (`self`); that it is of a model one of the relying party's roots vouches for
 * (`certified`); or that a certificate was made for its key, by a chain that reaches none of the
 * roots, which the relying party allowed (`uncertified`). With the format beside it, it is the
 * attestation type Web Authentication names. A `compound` attestation vouched for what the most of
 * its statements did, in the order none, self-signed, uncertified, certified.
 */
export type Attestation = 'none' | 'self' | 'certified' | 'uncertified';
/**
 * Every attestation, from what vouches for least to what vouches for most: a chain that reaches no
 * root still says a certificate was made for the key, which a self-signed statement does not.
 */
export declare const STRENGTH: readonly Attestation[];
/**
 * Whether `name` is written as a transport's name is: lower-case letters, digits and hyphens, at
 * most {@link MOST_TRANSPORT_CHARS} of them.
 */
export declare function isTransport(name: string): boolean;
/** A record's members, as {@link CredentialRecord} holds them. */
export interface Members {
    readonly id: Uint8Array<ArrayBuffer>;
    readonly user: Uint8Array<ArrayBuffer>;
    readonly key: Uint8Array<ArrayBuffer>;
    readonly algorithm: number;
    readonly signCount: number;
    readonly uvInitialized: boolean;
    readonly backupEligible: boolean;
    readonly backupState: boolean;
    readonly transports: readonly string[];
    readonly aaguid: Uint8Array<ArrayBuffer>;
    readonly format: Format;
    readonly attestation: Attestation;
    readonly discoverable: boolean | undefined;
}
/**
 * A registered passkey as a relying party keeps it: its id, its user, its public key in its COSE
 * form, its signature counter and its flags, what it can be reached over, and what its
 * attestation said.
 *
 * It holds no secret: what is kept is the public half, which proves nothing to anybody who copies
 * it. It is written as JSON, the same in every language, by {@link CredentialRecord.toJson}, and
 * read back by {@link CredentialRecord.fromJson}; an assertion answers it updated, which the
 * caller keeps in its place.
 */
export declare class CredentialRecord {
    #private;
    /** The passkey's id. */
    readonly id: Uint8Array<ArrayBuffer>;
    /** The handle of the user it belongs to, which the relying party gave when it was registered. */
    readonly user: Uint8Array<ArrayBuffer>;
    /** The passkey's public key, in its COSE form. */
    readonly key: Uint8Array<ArrayBuffer>;
    /** The COSE number of the algorithm the passkey signs with. */
    readonly algorithm: number;
    /** The signature counter, as it was last seen. */
    readonly signCount: number;
    /** Whether the authenticator has ever verified the user with it. */
    readonly uvInitialized: boolean;
    /** Whether the passkey can be backed up, as a synced one is. It does not change. */
    readonly backupEligible: boolean;
    /** Whether it was backed up when it was last used. */
    readonly backupState: boolean;
    /** The transports the browser said it can be reached over. */
    readonly transports: readonly string[];
    /** The AAGUID of the authenticator's model, all zeros where it named none. */
    readonly aaguid: Uint8Array<ArrayBuffer>;
    /** The format of its attestation. */
    readonly format: Format;
    /** What its attestation vouched for. */
    readonly attestation: Attestation;
    /** Whether the browser said it can be found with no id named, where it said. */
    readonly discoverable: boolean | undefined;
    /** @internal */
    constructor(members: Members);
    /** The same record, its counter, its backup state and its verifying brought up to date. @internal */
    updated(signCount: number, backupState: boolean, uvInitialized: boolean): CredentialRecord;
    /**
     * The passkey's public key, read. It throws a `WebAuthnError` of `public_key` where it cannot
     * be read, which a record read whole never has.
     */
    publicKey(): CoseKey;
    /** The record as JSON: an object of its members by name, in the order of their names. */
    toJson(): string;
    /**
     * The record {@link CredentialRecord.toJson} wrote. A member it does not write is passed over.
     * It throws a `WebAuthnError` of `record` where the JSON is longer than
     * {@link MOST_RECORD_BYTES}, lacks a member or holds one that is not of its type, or its key is
     * not a COSE key of its algorithm.
     */
    static fromJson(json: string | Uint8Array): CredentialRecord;
}
