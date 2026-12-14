// The authenticator data: what the authenticator says of a ceremony, and signs.

import { ByteReader } from '@nightworksio/lunarlight-bytes';
import { Document, type Item, Limits } from '@nightworksio/lunarlight-cbor';
import { COSE_KEY_LIMITS } from '@nightworksio/lunarlight-crypto';

import { MOST_EXTENSION_BYTES } from './bounds.ts';
import { readOr, refuse } from './error.ts';

const UP = 0x01;
const UV = 0x04;
const BE = 0x08;
const BS = 0x10;
const AT = 0x40;
const ED = 0x80;

/** How deep and how many items the extensions are read with. */
const EXTENSION_LIMITS = new Limits(MOST_EXTENSION_BYTES, 3, 64);

/** The extensions as they are written, and each as its name, a text, and its value. */
interface Extensions {
    readonly bytes: Uint8Array<ArrayBuffer>;
    readonly pairs: readonly (readonly [Item, Item])[];
}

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
    /** Each extension as its name and its value, read once with the data. */
    readonly #named: readonly (readonly [Item, Item])[];

    private constructor(
        rpIdHash: Uint8Array<ArrayBuffer>,
        flags: number,
        signCount: number,
        attested: Attested | undefined,
        extensions: Extensions | undefined,
    ) {
        this.rpIdHash = rpIdHash;
        this.userPresent = (flags & UP) !== 0;
        this.userVerified = (flags & UV) !== 0;
        this.backupEligible = (flags & BE) !== 0;
        this.backupState = (flags & BS) !== 0;
        this.signCount = signCount;
        this.attested = attested;
        this.extensions = extensions?.bytes;
        this.#named = extensions?.pairs ?? [];
    }

    /** Each extension as its name, a text, and its value, none where there are none. @internal */
    named(): readonly (readonly [Item, Item])[] {
        return this.#named;
    }

    /**
     * The authenticator data `bytes` hold. It throws a `WebAuthnError` of `authenticator_data`
     * where they are shorter than their fixed part, the attested data or the extensions are not
     * written as their flags say, or something follows them.
     */
    static read(given: Uint8Array): AuthenticatorData {
        return AuthenticatorData.#reading(given, false);
    }

    /**
     * The authenticator data App Attest writes in `given`, read as {@link AuthenticatorData.read}
     * reads one, but for its extensions: App Attest writes them after the attested data without
     * the flag that says they follow, so whatever follows is read as them. @internal
     */
    static readUnflagged(given: Uint8Array): AuthenticatorData {
        return AuthenticatorData.#reading(given, true);
    }

    /** The data `given` holds, its extensions read wherever bytes follow where `unflagged` says so. */
    static #reading(given: Uint8Array, unflagged: boolean): AuthenticatorData {
        const reader = new ByteReader(Uint8Array.from(given), () => refuse('authenticator_data'));
        const rpIdHash = reader.take(32);
        const flags = reader.byte();
        const signCount = reader.u32();
        const attested = (flags & AT) === 0 ? undefined : readAttested(reader);
        const follow = (flags & ED) !== 0 || (unflagged && reader.left().length > 0);
        const extensions = follow ? readExtensions(reader) : undefined;
        reader.end();
        return new AuthenticatorData(rpIdHash, flags, signCount, attested, extensions);
    }
}

/** The passkey the attested data `reader` is at describes: its model, its id and its key. */
function readAttested(reader: ByteReader): Attested {
    const aaguid = reader.take(16);
    const id = reader.countedU16();
    // Where the key ends is found within the bounds the crypto package reads it within, so that a
    // key found here is one it reads whole.
    const length = readOr('authenticator_data', () =>
        Document.readPrefix(reader.left(), COSE_KEY_LIMITS).length(),
    );
    return { aaguid, id, key: reader.take(length) };
}

/** The extensions that are the rest of what `reader` reads: a CBOR map of them, each named by text. */
function readExtensions(reader: ByteReader): Extensions {
    const bytes = reader.take(reader.left().length);
    const root = readOr('authenticator_data', () => Document.read(bytes, EXTENSION_LIMITS).root());
    const pairs = root.map()?.pairs();
    return pairs?.every(([name]) => name.text() !== undefined) === true
        ? { bytes, pairs }
        : reader.refuse();
}
