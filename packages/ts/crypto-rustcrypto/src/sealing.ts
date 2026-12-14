// Values sealed and opened as the Rust crate's `Sealer` port writes them, byte for byte as its Rust
// implementation seals them: AES-256-GCM with WebCrypto, ChaCha20-Poly1305 with the code beside
// this, each under the key HKDF-SHA256 derives from the shared key with the info `sealingInfo`
// writes, which names the cipher where it is not AES-256-GCM.

import { type Bytes, HOST_RANDOM, type Random } from '@nightworksio/lunarlight-bytes';
import {
    type Cipher,
    CryptoError,
    type Sealing,
    type SharedKey,
    cipherNamed,
    sealingInfo,
} from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';

import { throwing } from './agreement.ts';
import { chacha20Poly1305Opened, chacha20Poly1305Sealed } from './chacha.ts';
import { hkdf } from './push.ts';
import { withBytes } from './wiping.ts';

/** The bytes of a nonce, of a tag and of a key. */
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

/**
 * The key HKDF-SHA256 derives from `key` for `purpose` and `cipher`, with no salt, from a copy of
 * its bytes that is wiped once it is derived.
 */
function derived(key: SharedKey, purpose: string, cipher: Cipher): Promise<Bytes> {
    // An empty salt is the salt of zeros RFC 5869 takes where none is given.
    return withBytes(key.exposeBytes(), (bytes) =>
        hkdf(bytes, new Uint8Array(), sealingInfo(purpose, cipher), KEY),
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
 * `plain` sealed under `key` as `sealing` says, as the `Sealer` port seals it: the 12 bytes of a
 * nonce drawn from `random`, the ciphertext and the 16 bytes of the tag, with the cipher the
 * sealing names, under the key HKDF-SHA256 derives from the key's bytes with no salt and
 * `sealingInfo`'s info, the bound data as the associated data. It throws a `CryptoError` of
 * `unsealable` where `random` gives no nonce.
 */
export async function seal(
    key: SharedKey,
    sealing: Sealing,
    plain: Bytes,
    random: Random = HOST_RANDOM,
): Promise<Bytes> {
    const cipher = cipherOf(sealing);
    const nonce = new Uint8Array(NONCE);
    try {
        random(nonce);
    } catch {
        return throwing(new CryptoError('unsealable', key.name()));
    }
    const sealed = await withBytes(await derived(key, sealing.purpose, cipher), (under) =>
        cipher === 'AES-256-GCM'
            ? aesSealed(under, nonce, sealing.bound, plain)
            : chacha20Poly1305Sealed(under, nonce, sealing.bound, plain),
    );
    const out = new Uint8Array(NONCE + sealed.length);
    out.set(nonce);
    out.set(sealed, NONCE);
    return out;
}

/**
 * What `sealed` holds, sealed under `key` as `sealing` says, as a secret with no name. It throws a
 * `CryptoError` of `unsealed` where it was sealed under another key, for another purpose, bound to
 * other data, with another cipher, or changed since, and where it is too short to be a nonce and
 * a tag.
 */
export async function open(key: SharedKey, sealing: Sealing, sealed: Bytes): Promise<SecretBytes> {
    const cipher = cipherOf(sealing);
    const unsealed = (): never => throwing(new CryptoError('unsealed', key.name()));
    if (sealed.length < NONCE + TAG) {
        return unsealed();
    }
    const nonce = sealed.subarray(0, NONCE);
    const body = sealed.subarray(NONCE);
    const plain = await withBytes(await derived(key, sealing.purpose, cipher), (under) =>
        cipher === 'AES-256-GCM'
            ? aesOpened(under, nonce, sealing.bound, body)
            : chacha20Poly1305Opened(under, nonce, sealing.bound, body),
    );
    return plain === undefined ? unsealed() : SecretBytes.of(plain);
}
