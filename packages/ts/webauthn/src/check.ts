// A registration and an authentication checked, each in the order of Web Authentication's sections
// 7.1 and 7.2, as the Rust crate checks them.

import { joined, same, sha256, utf8 } from '@nightworksio/lunarlight-bytes';
import { Document } from '@nightworksio/lunarlight-cbor';
import { KeyError, PublicKey, type Verify } from '@nightworksio/lunarlight-crypto';

import { type Signed, checked, holds, readAttestationObject } from './attestation.ts';
import { AuthenticatorData, KEY_LIMITS } from './authData.ts';
import { MOST_ID_BYTES } from './bounds.ts';
import type { Ceremony } from './ceremony.ts';
import { CREATE, GET, checkClientData } from './clientData.ts';
import { I64, coseAlgorithm, integer } from './encoding.ts';
import { WebAuthnError, refuse } from './error.ts';
import { CredentialRecord } from './record.ts';
import type { AuthenticationResponse, RegistrationResponse } from './response.ts';
import { FORMATS, type Settings, takes } from './settings.ts';

/** A passkey registered: its record, for the caller to keep under the user, and what the ceremony said. */
export interface Registered {
    readonly record: CredentialRecord;
    /** Whether the authenticator verified the user. */
    readonly userVerified: boolean;
    /** The extensions the authenticator answered with, a CBOR map, where it answered any. */
    readonly extensions: Uint8Array<ArrayBuffer> | undefined;
}

/** A person signed in with a passkey: its record as it is now, for the caller to keep, and what the ceremony said. */
export interface Authenticated {
    readonly record: CredentialRecord;
    /** Whether the authenticator verified the user. */
    readonly userVerified: boolean;
    /** Whether the signature counter did not go up, as a sign that the passkey was copied. */
    readonly counterRegressed: boolean;
    /** The extensions the authenticator answered with, a CBOR map, where it answered any. */
    readonly extensions: Uint8Array<ArrayBuffer> | undefined;
}

/** Checks a registration, as `RelyingParty.register` says. @internal */
export async function register(
    settings: Settings,
    verify: Verify,
    ceremony: Ceremony,
    response: RegistrationResponse,
    now: Date,
): Promise<Registered> {
    const user = ceremony.user() ?? refuse('ceremony');
    ceremony.stands(settings.lifetime, now);
    checkClientData(settings, response.clientData, CREATE, ceremony.challenge());
    const object = readAttestationObject(response.attestationObject);
    const data = AuthenticatorData.read(object.authData);
    const attested = data.attested ?? refuse('authenticator_data');
    checkFlags(settings, data, undefined);
    if (attested.id.length > MOST_ID_BYTES || !same(attested.id, response.id)) {
        refuse('id');
    }
    const algorithm = namedAlgorithm(attested.key);
    if (algorithm !== undefined) {
        const named = coseAlgorithm(algorithm);
        if (named === undefined || !takes(settings, named)) {
            refuse('algorithm');
        }
    }
    const key = coseKey(attested.key);
    if (!key.key().takes()) {
        refuse('public_key');
    }
    const format = FORMATS.find((name) => name === object.format) ?? refuse('unsupported_format');
    if (!settings.formats.includes(format)) {
        refuse('format_not_allowed');
    }
    const signed: Signed = {
        authData: object.authData,
        clientHash: sha256(response.clientData) as Uint8Array<ArrayBuffer>,
        rpIdHash: data.rpIdHash,
        id: attested.id,
        aaguid: attested.aaguid,
        key,
        // A key read names its algorithm, one there is, so this is never the 0 that stands in
        // for none.
        algorithm: Number(algorithm ?? 0n),
    };
    const attestation = await checked(verify, format, object.statement, signed, settings, now);
    return {
        record: new CredentialRecord({
            id: attested.id,
            user,
            key: attested.key,
            algorithm: signed.algorithm,
            signCount: data.signCount,
            uvInitialized: data.userVerified,
            backupEligible: data.backupEligible,
            backupState: data.backupState,
            transports: response.transports(),
            aaguid: attested.aaguid,
            format,
            attestation,
            discoverable: response.discoverable(),
        }),
        userVerified: data.userVerified,
        extensions: data.extensions,
    };
}

/** Checks an assertion, as `RelyingParty.authenticate` says. @internal */
export async function authenticate(
    settings: Settings,
    verify: Verify,
    ceremony: Ceremony,
    response: AuthenticationResponse,
    record: CredentialRecord,
    now: Date,
): Promise<Authenticated> {
    const allowed = ceremony.allowed() ?? refuse('ceremony');
    ceremony.stands(settings.lifetime, now);
    if (
        !same(response.id, record.id) ||
        !(allowed.length === 0 || allowed.some((id) => same(id, response.id)))
    ) {
        refuse('not_allowed');
    }
    const handle = response.userHandle;
    if (handle === undefined ? allowed.length === 0 : !same(handle, record.user)) {
        refuse('user_handle');
    }
    checkClientData(settings, response.clientData, GET, ceremony.challenge());
    const data = AuthenticatorData.read(response.authenticatorData);
    if (data.attested !== undefined) {
        refuse('authenticator_data');
    }
    checkFlags(settings, data, record);
    const key = record.publicKey();
    const message = signedOver(response.authenticatorData, response.clientData);
    if (!(await holds(verify, key.algorithm(), key.key(), message, response.signature))) {
        refuse('signature');
    }
    // An authenticator that counts nothing writes 0 each time, and both 0 is no sign of anything.
    const counted = data.signCount !== 0 || record.signCount !== 0;
    const regressed = counted && data.signCount <= record.signCount;
    if (regressed && settings.counter === 'increasing') {
        refuse('counter');
    }
    return {
        record: record.updated(
            Math.max(data.signCount, record.signCount),
            data.backupState,
            record.uvInitialized || data.userVerified,
        ),
        userVerified: data.userVerified,
        counterRegressed: regressed,
        extensions: data.extensions,
    };
}

/**
 * Checks the authenticator data's relying party and flags: of a registration where `record` is
 * none, and of an assertion by the passkey of `record` where it is one.
 */
function checkFlags(
    settings: Settings,
    data: AuthenticatorData,
    record: CredentialRecord | undefined,
): void {
    if (!same(data.rpIdHash, sha256(utf8(settings.id)))) {
        refuse('rp_id_hash');
    }
    if (!data.userPresent) {
        refuse('user_present');
    }
    if (settings.userVerification === 'required' && !data.userVerified) {
        refuse('user_verified');
    }
    if (data.backupState && !data.backupEligible) {
        refuse('backup_state');
    }
    const eligible =
        record === undefined
            ? !data.backupEligible || settings.backup === 'allowed'
            : data.backupEligible === record.backupEligible;
    if (!eligible) {
        refuse('backup_eligible');
    }
}

/**
 * The COSE number a key's `alg` names, where the key is a CBOR map that names one as an integer an
 * `i64` holds, as the Rust crate reads it: read before the key itself, so that a key of an
 * algorithm the relying party does not take is refused for that, and read exact, so that a number
 * past 2⁵³ is refused as one too.
 */
function namedAlgorithm(key: Uint8Array): bigint | undefined {
    try {
        const named = Document.read(key, KEY_LIMITS).root().map()?.integer(3)?.integer();
        return integer(named?.toBigInt(), I64);
    } catch {
        return undefined;
    }
}

/** The passkey's key, read, or `public_key` thrown with the key's refusal. */
function coseKey(bytes: Uint8Array<ArrayBuffer>): ReturnType<typeof PublicKey.fromCose> {
    try {
        return PublicKey.fromCose(bytes);
    } catch (error) {
        throw error instanceof KeyError ? new WebAuthnError('public_key', error) : error;
    }
}

/** What a passkey signs: the authenticator data, then the SHA-256 of the client data. */
function signedOver(authData: Uint8Array, clientData: Uint8Array): Uint8Array<ArrayBuffer> {
    return joined([authData, sha256(clientData)]);
}
