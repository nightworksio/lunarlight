// Values sealed and opened as the Rust crate's `Sealer` port writes them, byte for byte as its Rust
// implementation seals them: AES-256-GCM with WebCrypto, ChaCha20-Poly1305 with the code beside
// this, each under the key HKDF-SHA256 derives from the shared key with a salt drawn for the value
// and the info `sealingInfo` writes, which names the cipher where it is not AES-256-GCM. So each
// value has a key of its own, and no count of values under one shared key nears GCM's bound.

import { type Bytes, HOST_RANDOM, type Random, joined } from '@nightworksio/lunarlight-shared';
import {
    type Cipher,
    CryptoError,
    SEALING_KEY_PURPOSE,
    SEALING_KEY_VERSION,
    type Sealing,
    type SealingKey,
    type SharedKey,
    cipherNamed,
    sealingInfo,
} from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';

import { throwing } from './agreement.ts';
import { chacha20Poly1305Opened, chacha20Poly1305Sealed } from './chacha.ts';
import { hkdf } from './push.ts';
import { withBytes } from './wiping.ts';

/** The bytes of a salt, of a nonce, of a tag and of a key. */
const SALT = 16;
const NONCE = 12;
const TAG = 16;
const KEY = 32;

/**
 * The cipher `sealing` names, AES-256-GCM where it names none; a name that is none of them, from a
 * caller without types, is refused with a `TypeError`, as the crate names none but its own.
 */
function cipherOf(sealing: Sealing): Cipher {
    const cipher = cipherNamed(sealing.cipher ?? 'AES-256-GCM');
    if (cipher === undefined) {
        throw new TypeError(`no cipher is named ${JSON.stringify(sealing.cipher)}`);
    }
    return cipher;
}

/** The bytes drawn for a value: its salt, then its nonce. */
const DRAWN = SALT + NONCE;

/**
 * The key HKDF-SHA256 derives from `key` for `purpose` and `cipher` with the value's `salt`, from
 * a copy of its bytes that is wiped once it is derived. An empty salt is the salt of zeros RFC
 * 5869 takes where none is given.
 */
function derived(key: SharedKey, purpose: string, cipher: Cipher, salt: Bytes): Promise<Bytes> {
    return withBytes(key.exposeBytes(), (bytes) =>
        hkdf(bytes, salt, sealingInfo(purpose, cipher), KEY),
    );
}

/** `plain` sealed with AES-256-GCM under `key` with `nonce`, bound to `bound`: text and tag. */
async function aesSealed(key: Bytes, nonce: Bytes, bound: Bytes, plain: Bytes): Promise<Bytes> {
    const cipher = await crypto.subtle.importKey('raw', key, 'AES-GCM', false, ['encrypt']);
    return new Uint8Array(
        await crypto.subtle.encrypt(
            { name: 'AES-GCM', iv: nonce, additionalData: bound, tagLength: TAG * 8 },
            cipher,
            plain,
        ),
    );
}

/** What `sealed` holds under AES-256-GCM, or nothing where its tag does not hold. */
async function aesOpened(
    key: Bytes,
    nonce: Bytes,
    bound: Bytes,
    sealed: Bytes,
): Promise<Bytes | undefined> {
    const cipher = await crypto.subtle.importKey('raw', key, 'AES-GCM', false, ['decrypt']);
    try {
        return new Uint8Array(
            await crypto.subtle.decrypt(
                { name: 'AES-GCM', iv: nonce, additionalData: bound, tagLength: TAG * 8 },
                cipher,
                sealed,
            ),
        );
    } catch {
        return undefined;
    }
}

/**
 * `plain` sealed under `key` as `sealing` says, as the `Sealer` port seals it: the 16 bytes of a
 * salt and the 12 bytes of a nonce, drawn from `random` in one, the ciphertext and the 16 bytes of
 * the tag, with the cipher the sealing names, under the key HKDF-SHA256 derives from the key's
 * bytes with that salt and `sealingInfo`'s info, the bound data as the associated data. It throws
 * a `CryptoError` of `unsealable` where `random` gives no salt and nonce.
 */
export async function seal(
    key: SharedKey,
    sealing: Sealing,
    plain: Bytes,
    random: Random = HOST_RANDOM,
): Promise<Bytes> {
    const cipher = cipherOf(sealing);
    const drawn = new Uint8Array(DRAWN);
    try {
        random(drawn);
    } catch {
        return throwing(new CryptoError('unsealable', key.name()));
    }
    const salt = drawn.subarray(0, SALT);
    const nonce = drawn.subarray(SALT);
    const sealed = await withBytes(await derived(key, sealing.purpose, cipher, salt), (under) =>
        cipher === 'AES-256-GCM'
            ? aesSealed(under, nonce, sealing.bound, plain)
            : chacha20Poly1305Sealed(under, nonce, sealing.bound, plain),
    );
    const out = new Uint8Array(DRAWN + sealed.length);
    out.set(drawn);
    out.set(sealed, DRAWN);
    return out;
}

/**
 * What `sealed` holds, sealed under `key` as `sealing` says, as a secret with no name. It throws a
 * `CryptoError` of `unsealed` where it was sealed under another key, for another purpose, bound to
 * other data, with another cipher, or changed since, and where it is too short to be a salt, a
 * nonce and a tag.
 */
export function open(key: SharedKey, sealing: Sealing, sealed: Bytes): Promise<SecretBytes> {
    return opened(key, sealing, SALT, sealed);
}

/**
 * What `sealed` holds, sealed under `key` as `sealing` says in the earlier form, as the `Sealer`
 * port's `open_earlier` reads it: a nonce, the ciphertext and the tag, under the key derived with
 * no salt. {@link seal} writes none, and {@link open} opens none.
 *
 * It is for an application whose store holds values in that form, which asks for it by name once
 * {@link open} refused a value, and seals what it held with {@link seal} when next it writes it. A
 * build that reads the earlier form alone opens nothing {@link seal} wrote, so going back to one
 * costs what was written since. Whoever makes a value that opens here holds the key and could seal
 * one {@link open} takes, for the same purpose and data alone; but all values of one purpose are
 * under one key in this form, so it is let go of once none is left.
 *
 * It throws the `CryptoError` of `unsealed` that {@link open} throws, which tells no reason from
 * another, and throws it for a value {@link seal} wrote.
 */
export function openEarlier(
    key: SharedKey,
    sealing: Sealing,
    sealed: Bytes,
): Promise<SecretBytes> {
    return opened(key, sealing, 0, sealed);
}

/** What `sealed` holds, whose first `salted` bytes are the salt its key is derived with. */
async function opened(
    key: SharedKey,
    sealing: Sealing,
    salted: number,
    sealed: Bytes,
): Promise<SecretBytes> {
    const cipher = cipherOf(sealing);
    const unsealed = (): never => throwing(new CryptoError('unsealed', key.name()));
    const drawn = salted + NONCE;
    if (sealed.length < drawn + TAG) {
        return unsealed();
    }
    const salt = sealed.subarray(0, salted);
    const nonce = sealed.subarray(salted, drawn);
    const body = sealed.subarray(drawn);
    const plain = await withBytes(await derived(key, sealing.purpose, cipher, salt), (under) =>
        cipher === 'AES-256-GCM'
            ? aesOpened(under, nonce, sealing.bound, body)
            : chacha20Poly1305Opened(under, nonce, sealing.bound, body),
    );
    return plain === undefined ? unsealed() : SecretBytes.of(plain);
}

/**
 * `plain` sealed under `key` and bound to `bound`, data that is not in what is sealed and without
 * which it does not open, as the Rust crate's `SealingKey::seal` seals it: the version of the form
 * as one byte, and then what {@link seal} makes of it with AES-256-GCM. The salt and the nonce are
 * drawn from `random`, which is for a test to hand in. It throws what {@link seal} does.
 */
export async function sealUnder(
    key: SealingKey,
    bound: Bytes,
    plain: Bytes,
    random: Random = HOST_RANDOM,
): Promise<Bytes> {
    const sealing = { purpose: SEALING_KEY_PURPOSE, bound };
    return joined([
        Uint8Array.of(SEALING_KEY_VERSION),
        await seal(key.shared(), sealing, plain, random),
    ]);
}

/**
 * What `sealed` holds, sealed under `key` by {@link sealUnder} and bound to `bound`, as a secret
 * with no name. It throws a `CryptoError` of `unsealed` where it is of another version, was sealed
 * under another key or bound to other data, or was changed since.
 */
export async function openUnder(
    key: SealingKey,
    bound: Bytes,
    sealed: Bytes,
): Promise<SecretBytes> {
    if (sealed[0] !== SEALING_KEY_VERSION) {
        return throwing(new CryptoError('unsealed', key.name()));
    }
    return open(key.shared(), { purpose: SEALING_KEY_PURPOSE, bound }, sealed.subarray(1));
}
