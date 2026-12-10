// The authenticator data: what the authenticator says of a ceremony, and signs.

import { Document, Limits } from '@nightworksio/lunarlight-cbor';

import { MOST_EXTENSION_BYTES } from './bounds.ts';
import { WebAuthnError } from './error.ts';

/** The bytes before the flags say what follows: the hash of the relying party's id, the flags and the counter. */
const FIXED = 37;

const UP = 0x01;
const UV = 0x04;
const BE = 0x08;
const BS = 0x10;
const AT = 0x40;
const ED = 0x80;

/** How deep and how many items the extensions are read with. */
const EXTENSION_LIMITS = new Limits(MOST_EXTENSION_BYTES, 3, 64);

/** How deep and how many items a passkey's key is read with, as the crypto package reads a COSE key. */
export const KEY_LIMITS: Limits = new Limits().depth(2).items(64);

/** The passkey an authenticator made, as its data says, its key not yet read as a key. */
export interface Attested {
    /** The AAGUID of the authenticator's model, all zeros where it names none. */
    readonly aaguid: Uint8Array<ArrayBuffer>;
    /** The passkey's id. */
    readonly id: Uint8Array<ArrayBuffer>;
    /** The passkey's public key, in its COSE form. */
    readonly key: Uint8Array<ArrayBuffer>;
}

/**
 * The authenticator data, read: the hash of the relying party's id, the flags, the signature
 * counter, and the passkey's id and key and the extensions where the flags say they follow.
 *
 * The bytes are read within bounds and in full: attested data only where its flag is set,
 * extensions only where theirs is, and nothing after them. The two bits Web Authentication leaves
 * for later are passed over.
 */
export class AuthenticatorData {
    /** The SHA-256 of the relying party's id it was made for. */
    readonly rpIdHash: Uint8Array<ArrayBuffer>;
    /** Whether the authenticator saw the user present. */
    readonly userPresent: boolean;
    /** Whether the authenticator verified the user. */
    readonly userVerified: boolean;
    /** Whether the passkey can be backed up. */
    readonly backupEligible: boolean;
    /** Whether the passkey is backed up. */
    readonly backupState: boolean;
    /** The signature counter, 0 where the authenticator counts nothing. */
    readonly signCount: number;
    /** The passkey the authenticator made, where the data attests one. */
    readonly attested: Attested | undefined;
    /** The extensions, a CBOR map, where the authenticator answered any. */
    readonly extensions: Uint8Array<ArrayBuffer> | undefined;

    private constructor(
        bytes: Uint8Array<ArrayBuffer>,
        attested: Attested | undefined,
        extensions: Uint8Array<ArrayBuffer> | undefined,
    ) {
        const flags = bytes[32] ?? 0;
        this.rpIdHash = bytes.slice(0, 32);
        this.userPresent = (flags & UP) !== 0;
        this.userVerified = (flags & UV) !== 0;
        this.backupEligible = (flags & BE) !== 0;
        this.backupState = (flags & BS) !== 0;
        this.signCount = new DataView(bytes.buffer, bytes.byteOffset + 33, 4).getUint32(0);
        this.attested = attested;
        this.extensions = extensions;
    }

    /**
     * The authenticator data `bytes` hold. It throws a `WebAuthnError` of `authenticator_data`
     * where they are shorter than their fixed part, the attested data or the extensions are not
     * written as their flags say, or something follows them.
     */
    static read(given: Uint8Array): AuthenticatorData {
        const bytes = Uint8Array.from(given);
        const flags = bytes[32];
        if (flags === undefined || bytes.length < FIXED) {
            throw new WebAuthnError('authenticator_data');
        }
        let at = FIXED;
        let attested: Attested | undefined;
        try {
            if ((flags & AT) !== 0) {
                const length =
                    bytes.length < at + 18
                        ? -1
                        : ((bytes[at + 16] ?? 0) << 8) | (bytes[at + 17] ?? 0);
                const keyAt = at + 18 + length;
                if (length < 0 || keyAt > bytes.length) {
                    throw new WebAuthnError('authenticator_data');
                }
                const key = Document.readPrefix(bytes.subarray(keyAt), KEY_LIMITS).length();
                attested = {
                    aaguid: bytes.slice(at, at + 16),
                    id: bytes.slice(at + 18, keyAt),
                    key: bytes.slice(keyAt, keyAt + key),
                };
                at = keyAt + key;
            }
            let extensions: Uint8Array<ArrayBuffer> | undefined;
            if ((flags & ED) !== 0) {
                const rest = bytes.slice(at);
                const entries = Document.read(rest, EXTENSION_LIMITS).root().map();
                if (
                    entries === undefined ||
                    entries.pairs().some(([name]) => name.text() === undefined)
                ) {
                    throw new WebAuthnError('authenticator_data');
                }
                extensions = rest;
            } else if (at !== bytes.length) {
                throw new WebAuthnError('authenticator_data');
            }
            return new AuthenticatorData(bytes, attested, extensions);
        } catch {
            throw new WebAuthnError('authenticator_data');
        }
    }
}
