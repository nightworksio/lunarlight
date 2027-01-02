// What a relying party keeps of a passkey once it is registered.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { type CoseKey, fromCose } from '@nightworksio/lunarlight-crypto';
import { uuidText } from '@nightworksio/lunarlight-http';

import {
    MOST_ID_BYTES,
    MOST_RECORD_BYTES,
    MOST_TRANSPORT_CHARS,
    MOST_TRANSPORTS,
    MOST_USER_BYTES,
} from './bounds.ts';
import { I64, coseKey, fromUuid } from './encoding.ts';
import { readOr } from './error.ts';
import { JsonObject } from './object.ts';
import { FORMATS, type Format } from './settings.ts';
import { handed, recordOf } from './wasm.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

/**
 * What the authenticator's attestation vouched for: nothing (`none`); that it holds the key, which
 * it signed with (`self`); that it is of a model one of the relying party's roots vouches for
 * (`certified`); the same by a chain with a certificate past its end, of a key put into an Android
 * phone in the factory, which Google has verifiers trust still (`certified_expired`); or that a
 * certificate was made for its key, by a chain that reaches none of the
 * roots, which the relying party allowed (`uncertified`). With the format beside it, it is the
 * attestation type Web Authentication names. A `compound` attestation vouched for what the most of
 * its statements did, in the order none, self-signed, uncertified, certified past its end, certified.
 */
export type Attestation = 'none' | 'self' | 'certified' | 'certified_expired' | 'uncertified';

/** Every attestation a record names. */
const ATTESTATIONS: readonly Attestation[] = [
    'none',
    'self',
    'certified',
    'certified_expired',
    'uncertified',
];

/**
 * Every attestation, from what vouches for least to what vouches for most: a chain that reaches no
 * root still says a certificate was made for the key, which a self-signed statement does not.
 */
export const STRENGTH: readonly Attestation[] = [
    'none',
    'self',
    'uncertified',
    'certified_expired',
    'certified',
];

/**
 * Whether `name` is written as a transport's name is: lower-case letters, digits and hyphens, at
 * most {@link MOST_TRANSPORT_CHARS} of them.
 */
export function isTransport(name: string): boolean {
    return name.length <= MOST_TRANSPORT_CHARS && /^[a-z0-9-]+$/u.test(name);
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
    /**
     * The AAGUID of the authenticator's model, all zeros where it named none.
     *
     * It is as true as the attestation is: only the passkey says it where that is `none` or `self`.
     * A `fido-u2f` attestation's signature covers no AAGUID, so beside one nothing vouches for it
     * either, whatever its certificate's chain leads to. Where the relying party takes `Models`, one
     * that is named there is refused; without them it is kept as the authenticator data has it.
     */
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
        return coseKey(this.key);
    }

    /** The record as JSON: an object of its members by name, in the order of their names. */
    toJson(): string {
        return JSON.stringify({
            aaguid: uuidText(this.aaguid),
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
        const asked = handed();
        return CredentialRecord.read(asked === undefined ? json : recordOf(asked, json));
    }

    /** The same by the package's own code, which reads what the module answers. @internal */
    static read(json: string | Uint8Array): CredentialRecord {
        const members = JsonObject.read(
            typeof json === 'string' ? utf8(json) : json,
            MOST_RECORD_BYTES,
            'record',
        );
        // Whether the passkey can be found with no id named is not always known, and is written as
        // `null` or left out then.
        const discoverable =
            (members.value('discoverable') ?? null) === null
                ? undefined
                : members.flag('discoverable');
        const record = new CredentialRecord({
            id: members.bytes('id', 1, MOST_ID_BYTES),
            user: members.bytes('user', 1, MOST_USER_BYTES),
            key: members.bytes('key'),
            // An algorithm past what a number holds exactly is no algorithm there is, and refused
            // below as one, as the crate refuses it.
            algorithm: Number(members.integer('algorithm', I64)),
            signCount: Number(members.integer('sign_count', U32)),
            uvInitialized: members.flag('uv_initialized'),
            backupEligible: members.flag('backup_eligible'),
            backupState: members.flag('backup_state'),
            transports: kept(members.list('transports')) ?? members.refuse(),
            aaguid: fromUuid(members.text('aaguid')) ?? members.refuse(),
            format: FORMATS.find((name) => name === members.text('format')) ?? members.refuse(),
            attestation:
                ATTESTATIONS.find((name) => name === members.text('attestation')) ??
                members.refuse(),
            discoverable,
        });
        const key = readOr('record', () => record.publicKey());
        if (key.length() !== record.key.length || fromCose(record.algorithm) !== key.algorithm()) {
            members.refuse();
        }
        return record;
    }
}

/** The integers a `u32` holds, which a signature counter is. */
const U32: readonly [bigint, bigint] = [0n, 0xff_ff_ff_ffn];

/**
 * The transports a record keeps: each a transport's name, none twice, at most
 * {@link MOST_TRANSPORTS}.
 */
function kept(names: readonly unknown[]): readonly string[] | undefined {
    return names.length <= MOST_TRANSPORTS &&
        names.every(
            (name, at) =>
                typeof name === 'string' && isTransport(name) && names.indexOf(name) === at,
        )
        ? (names as readonly string[])
        : undefined;
}
