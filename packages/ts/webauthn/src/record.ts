// What a relying party keeps of a passkey once it is registered.

import { jsonObject, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    type CoseKey,
    KeyError,
    PublicKey,
    base64url,
    fromBase64url,
    fromCose,
} from '@nightworksio/lunarlight-crypto';

import {
    MOST_ID_BYTES,
    MOST_RECORD_BYTES,
    MOST_TRANSPORT_CHARS,
    MOST_TRANSPORTS,
    MOST_USER_BYTES,
} from './bounds.ts';
import { fromUuid, integer, uuid } from './encoding.ts';
import { WebAuthnError } from './error.ts';
import { FORMATS, type Format } from './settings.ts';

/**
 * What the authenticator's attestation vouched for: nothing (`none`); that it holds the key, which
 * it signed with (`self`); that it is of a model one of the relying party's roots vouches for
 * (`certified`); or that a certificate was made for its key, by a chain that reaches none of the
 * roots, which the relying party allowed (`uncertified`). With the format beside it, it is the
 * attestation type Web Authentication names. A `compound` attestation vouched for what the most of
 * its statements did, in the order none, self-signed, uncertified, certified.
 */
export type Attestation = 'none' | 'self' | 'certified' | 'uncertified';

/** Every attestation a record names. */
const ATTESTATIONS: readonly Attestation[] = ['none', 'self', 'certified', 'uncertified'];

/**
 * Every attestation, from what vouches for least to what vouches for most: a chain that reaches no
 * root still says a certificate was made for the key, which a self-signed statement does not.
 */
export const STRENGTH: readonly Attestation[] = ['none', 'self', 'uncertified', 'certified'];

/** A transport's name: lower-case letters, digits and hyphens. */
const TRANSPORT = new RegExp(`^[a-z0-9-]{1,${MOST_TRANSPORT_CHARS}}$`, 'u');

/** Whether `name` is written as a transport's name is. */
export function isTransport(name: string): boolean {
    return TRANSPORT.test(name);
}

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
export class CredentialRecord {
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
    constructor(members: Members) {
        this.id = members.id;
        this.user = members.user;
        this.key = members.key;
        this.algorithm = members.algorithm;
        this.signCount = members.signCount;
        this.uvInitialized = members.uvInitialized;
        this.backupEligible = members.backupEligible;
        this.backupState = members.backupState;
        this.transports = members.transports;
        this.aaguid = members.aaguid;
        this.format = members.format;
        this.attestation = members.attestation;
        this.discoverable = members.discoverable;
    }

    /** The same record, its counter, its backup state and its verifying brought up to date. @internal */
    updated(signCount: number, backupState: boolean, uvInitialized: boolean): CredentialRecord {
        return new CredentialRecord({ ...this.#members(), signCount, backupState, uvInitialized });
    }

    /** Its members. */
    #members(): Members {
        return {
            id: this.id,
            user: this.user,
            key: this.key,
            algorithm: this.algorithm,
            signCount: this.signCount,
            uvInitialized: this.uvInitialized,
            backupEligible: this.backupEligible,
            backupState: this.backupState,
            transports: this.transports,
            aaguid: this.aaguid,
            format: this.format,
            attestation: this.attestation,
            discoverable: this.discoverable,
        };
    }

    /**
     * The passkey's public key, read. It throws a `WebAuthnError` of `public_key` where it cannot
     * be read, which a record read whole never has.
     */
    publicKey(): CoseKey {
        try {
            return PublicKey.fromCose(this.key);
        } catch (error) {
            throw error instanceof KeyError ? new WebAuthnError('public_key', error) : error;
        }
    }

    /** The record as JSON: an object of its members by name, in the order of their names. */
    toJson(): string {
        return JSON.stringify({
            aaguid: uuid(this.aaguid),
            algorithm: this.algorithm,
            attestation: this.attestation,
            backup_eligible: this.backupEligible,
            backup_state: this.backupState,
            discoverable: this.discoverable ?? null,
            format: this.format,
            id: base64url(this.id),
            key: base64url(this.key),
            sign_count: this.signCount,
            transports: this.transports,
            user: base64url(this.user),
            uv_initialized: this.uvInitialized,
        });
    }

    /**
     * The record {@link CredentialRecord.toJson} wrote. A member it does not write is passed over.
     * It throws a `WebAuthnError` of `record` where the JSON is longer than
     * {@link MOST_RECORD_BYTES}, lacks a member or holds one that is not of its type, or its key is
     * not a COSE key of its algorithm.
     */
    static fromJson(json: string | Uint8Array): CredentialRecord {
        const record = read(typeof json === 'string' ? utf8(json) : json);
        if (record === undefined) {
            throw new WebAuthnError('record');
        }
        return record;
    }
}

/** The record `json` writes, where it is one. */
function read(json: Uint8Array): CredentialRecord | undefined {
    const members = json.length > MOST_RECORD_BYTES ? undefined : jsonObject(json, true);
    if (members === undefined) {
        return undefined;
    }
    const discoverable = members['discoverable'];
    if (discoverable !== undefined && discoverable !== null && typeof discoverable !== 'boolean') {
        return undefined;
    }
    const id = bytes(members['id']);
    const user = bytes(members['user']);
    const key = bytes(members['key']);
    // An algorithm past what a number holds exactly is no algorithm there is, and refused below
    // as one, as the crate refuses it.
    const algorithm = integer(members['algorithm'], SAFE);
    const signCount = integer(members['sign_count'], U32);
    const uvInitialized = members['uv_initialized'];
    const backupEligible = members['backup_eligible'];
    const backupState = members['backup_state'];
    const transports = kept(members['transports']);
    const aaguid = typeof members['aaguid'] === 'string' ? fromUuid(members['aaguid']) : undefined;
    const format = FORMATS.find((name) => name === members['format']);
    const attestation = ATTESTATIONS.find((name) => name === members['attestation']);
    if (
        id === undefined ||
        id.length === 0 ||
        id.length > MOST_ID_BYTES ||
        user === undefined ||
        user.length === 0 ||
        user.length > MOST_USER_BYTES ||
        key === undefined ||
        algorithm === undefined ||
        signCount === undefined ||
        typeof uvInitialized !== 'boolean' ||
        typeof backupEligible !== 'boolean' ||
        typeof backupState !== 'boolean' ||
        transports === undefined ||
        aaguid === undefined ||
        format === undefined ||
        attestation === undefined
    ) {
        return undefined;
    }
    const record = new CredentialRecord({
        id,
        user,
        key,
        algorithm: Number(algorithm),
        signCount: Number(signCount),
        uvInitialized,
        backupEligible,
        backupState,
        transports,
        aaguid,
        format,
        attestation,
        discoverable: discoverable ?? undefined,
    });
    try {
        const read = record.publicKey();
        return read.length() === key.length && fromCose(record.algorithm) === read.algorithm()
            ? record
            : undefined;
    } catch {
        return undefined;
    }
}

/** The integers a number holds exactly. */
const SAFE: readonly [bigint, bigint] = [
    BigInt(Number.MIN_SAFE_INTEGER),
    BigInt(Number.MAX_SAFE_INTEGER),
];

/** The integers a `u32` holds, which a signature counter is. */
const U32: readonly [bigint, bigint] = [0n, 0xffff_ffffn];

/** The bytes `value` writes in base64url, where it is a text that does. */
function bytes(value: unknown): Uint8Array<ArrayBuffer> | undefined {
    return typeof value === 'string' ? fromBase64url(value) : undefined;
}

/**
 * The transports a record keeps: each a transport's name, none twice, at most
 * {@link MOST_TRANSPORTS}.
 */
function kept(value: unknown): readonly string[] | undefined {
    if (!Array.isArray(value) || value.length > MOST_TRANSPORTS) {
        return undefined;
    }
    const names = value as readonly unknown[];
    return names.every(
        (name, at) => typeof name === 'string' && isTransport(name) && names.indexOf(name) === at,
    )
        ? (names as readonly string[])
        : undefined;
}
