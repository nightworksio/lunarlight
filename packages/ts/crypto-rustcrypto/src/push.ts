// Bodies sealed in RFC 8188's `aes128gcm` content coding, and Web Push's messages in it as RFC 8291
// has them, with WebCrypto, byte for byte as the Rust implementation of the ports writes them.

import { type Bytes, joined, utf8 } from '@nightworksio/lunarlight-bytes';
import {
    type AgreementPrivateKey,
    AGREEMENT_PUBLIC_LENGTH,
    AgreementPublicKey,
    type AuthSecret,
    CryptoError,
    type SharedKey,
    type Subscription,
} from '@nightworksio/lunarlight-crypto';

import { agree, half, imported, privateKey, publicKey, takes, throwing } from './agreement.ts';

/** The record size a push message's header names. */
export const PUSH_RECORD_SIZE = 4096;

/** The most bytes a push message and its padding may have together. */
export const MOST_PUSH_BYTES = 3993;

/** The least record size the coding allows. */
export const FEWEST_RECORD_BYTES = 18;

/** The bytes of a salt and of a tag. */
const SALT = 16;
const TAG = 16;

/** How many times a scalar is drawn before the source is taken to give none. */
const SCALAR_DRAWS = 4;

/** Fills its bytes with random ones, or throws where it has none to give. */
export type Random = (bytes: Uint8Array<ArrayBuffer>) => void;

/** The host's source of random bytes. */
const HOST: Random = (bytes) => {
    crypto.getRandomValues(bytes);
};

/** `count` bytes from `random`, or nothing where it gives none. */
function drawn(random: Random, count: number): Bytes | undefined {
    const bytes = new Uint8Array(count);
    try {
        random(bytes);
    } catch {
        return undefined;
    }
    return bytes;
}

/** A scalar drawn from `random`, drawn again where it is none of the curve's, at most four times. */
function scalar(random: Random): Bytes | undefined {
    for (let draw = 0; draw < SCALAR_DRAWS; draw += 1) {
        const bytes = drawn(random, 32);
        if (bytes === undefined || takes(bytes)) {
            return bytes;
        }
    }
    return undefined;
}

/** `length` bytes HKDF-SHA256 derives from `keying` under `salt` with `info`. */
async function hkdf(keying: Bytes, salt: Bytes, info: Bytes, length: number): Promise<Bytes> {
    const key = await crypto.subtle.importKey('raw', keying, 'HKDF', false, ['deriveBits']);
    return new Uint8Array(
        await crypto.subtle.deriveBits(
            { name: 'HKDF', hash: 'SHA-256', salt, info },
            key,
            length * 8,
        ),
    );
}

/** The content key and the first nonce under `keying` and `salt`. */
async function keys(keying: Bytes, salt: Bytes): Promise<readonly [CryptoKey, Bytes]> {
    const key = await hkdf(keying, salt, utf8('Content-Encoding: aes128gcm\0'), 16);
    const nonce = await hkdf(keying, salt, utf8('Content-Encoding: nonce\0'), 12);
    return [
        await crypto.subtle.importKey('raw', key, 'AES-GCM', false, ['encrypt', 'decrypt']),
        nonce,
    ];
}

/** The nonce of record `number`: its number, big-endian, put by exclusive or into the last bytes. */
function nonce(first: Bytes, number: number): Bytes {
    const made = first.slice();
    let left = number;
    for (let at = made.length - 1; at >= 4 && left > 0; at -= 1) {
        made[at] = Number(made[at]) ^ (left % 256);
        left = Math.floor(left / 256);
    }
    return made;
}

/** The keying material of a push message between `browser` and `message` from their secret. */
function keying(
    auth: AuthSecret,
    secret: Bytes,
    browser: AgreementPublicKey,
    message: AgreementPublicKey,
): Promise<Bytes> {
    return hkdf(
        secret,
        auth.exposeBytes(),
        joined([utf8('WebPush: info\0'), browser.bytes(), message.bytes()]),
        32,
    );
}

/** `plain` coded under `keying`, its last record followed by `padding` zero bytes. */
async function coded(
    keying: Bytes,
    salt: Bytes,
    recordSize: number,
    keyId: Bytes,
    plain: Uint8Array,
    padding: number,
): Promise<Bytes> {
    const [key, first] = await keys(keying, salt);
    const room = recordSize - TAG - 1;
    const parts: Uint8Array[] = [];
    for (let at = 0; at < plain.length; at += room) {
        parts.push(plain.subarray(at, at + room));
    }
    if (parts.length === 0) {
        parts.push(new Uint8Array());
    }
    const size = new Uint8Array(4);
    new DataView(size.buffer).setUint32(0, recordSize);
    const out: Uint8Array[] = [salt, size, Uint8Array.of(keyId.length), keyId];
    for (const [number, part] of parts.entries()) {
        const end =
            number === parts.length - 1
                ? joined([Uint8Array.of(2), new Uint8Array(padding)])
                : Uint8Array.of(1);
        const record = joined([part, end]);
        out.push(
            new Uint8Array(
                await crypto.subtle.encrypt(
                    { name: 'AES-GCM', iv: nonce(first, number), tagLength: 128 },
                    key,
                    record,
                ),
            ),
        );
    }
    return joined(out);
}

/** The salt, the record size, the key id and the records of `sealed`, or nothing where it is no header. */
function header(sealed: Bytes): readonly [Bytes, number, Bytes, Bytes] | undefined {
    if (sealed.length < SALT + 5) {
        return undefined;
    }
    const recordSize = new DataView(sealed.buffer, sealed.byteOffset).getUint32(SALT);
    const length = Number(sealed[SALT + 4]);
    const keyId = sealed.slice(SALT + 5, SALT + 5 + length);
    if (recordSize < FEWEST_RECORD_BYTES || keyId.length !== length) {
        return undefined;
    }
    return [sealed.slice(0, SALT), recordSize, keyId, sealed.slice(SALT + 5 + length)];
}

/** What the records `body` hold under `keying`, or nothing where a tag or a delimiter does not hold. */
async function opened(
    keying: Bytes,
    salt: Bytes,
    recordSize: number,
    body: Bytes,
): Promise<Bytes | undefined> {
    if (body.length === 0) {
        return undefined;
    }
    const [key, first] = await keys(keying, salt);
    const plain: Uint8Array[] = [];
    const count = Math.ceil(body.length / recordSize);
    for (let number = 0; number < count; number += 1) {
        const record = body.slice(number * recordSize, (number + 1) * recordSize);
        if (record.length < TAG) {
            return undefined;
        }
        let text: Uint8Array;
        try {
            text = new Uint8Array(
                await crypto.subtle.decrypt(
                    { name: 'AES-GCM', iv: nonce(first, number), tagLength: 128 },
                    key,
                    record,
                ),
            );
        } catch {
            return undefined;
        }
        let at = text.length - 1;
        while (at >= 0 && text[at] === 0) {
            at -= 1;
        }
        if (at < 0 || text[at] !== (number === count - 1 ? 2 : 1)) {
            return undefined;
        }
        plain.push(text.subarray(0, at));
    }
    return joined(plain);
}

/**
 * `plain` sealed as a push message for `to`, followed by `padding` zero bytes. The message key's
 * scalar is drawn first from `random`, the host's where none is given, 32 bytes read big-endian,
 * drawn again where it is zero or not below the curve's order, at most four times; then the 16
 * bytes of the salt. It throws a {@link CryptoError}: `too_long` past {@link MOST_PUSH_BYTES},
 * which is asked first; `refused` for a browser key off the curve; `unsealable` where `random`
 * gives no bytes or four draws give no scalar.
 */
export async function sealPush(
    to: Subscription,
    plain: Uint8Array,
    padding = 0,
    random: Random = HOST,
): Promise<Bytes> {
    if (padding < 0 || plain.length > MOST_PUSH_BYTES - padding) {
        throw new CryptoError('too_long');
    }
    const browser = (await publicKey(to.public.bytes())) ?? throwing(new CryptoError('refused'));
    const unsealable = new CryptoError('unsealable', to.auth.name());
    const drawnScalar = scalar(random) ?? throwing(unsealable);
    const salt = drawn(random, SALT) ?? throwing(unsealable);
    const ours = await imported(drawnScalar);
    const message = await half(ours);
    const secret = await agree(ours, browser);
    return coded(
        await keying(to.auth, secret, to.public, message),
        salt,
        PUSH_RECORD_SIZE,
        message.bytes(),
        plain,
        padding,
    );
}

/**
 * What the push message `sealed` holds, for the browser whose private key is `key` and whose `auth`
 * secret is `auth`. It throws a {@link CryptoError}: `unsealed` where it was sealed for another
 * browser, changed since, or is no coded body; `refused` where `key` is not a scalar of the curve.
 */
export async function openPush(
    key: AgreementPrivateKey,
    auth: AuthSecret,
    sealed: Bytes,
): Promise<Bytes> {
    const ours =
        (await privateKey(key.exposeBytes())) ?? throwing(new CryptoError('refused', key.name()));
    const browser = await half(ours);
    const read = header(sealed);
    // A key id that is no uncompressed point is a body sealed for nobody, as Rust reads it.
    const point = read?.[2];
    const message =
        point?.length === AGREEMENT_PUBLIC_LENGTH && point[0] === 4
            ? AgreementPublicKey.of(point)
            : undefined;
    const theirs = message === undefined ? undefined : await publicKey(message.bytes());
    const plain =
        read === undefined || message === undefined || theirs === undefined
            ? undefined
            : await opened(
                  await keying(auth, await agree(ours, theirs), browser, message),
                  read[0],
                  read[1],
                  read[3],
              );
    return plain ?? throwing(new CryptoError('unsealed', key.name()));
}

/**
 * `plain` coded under the keying material `key` in records of `recordSize` bytes under the key id
 * `keyId`, with a salt of 16 bytes drawn from `random`. It throws a {@link CryptoError} as
 * `uncodable` for a record size below 18 or past 2^32 - 1 or a key id past 255 bytes, which is
 * asked before anything is drawn, and as `unsealable` where no bytes are drawn.
 */
export async function sealCoded(
    key: SharedKey,
    recordSize: number,
    keyId: Bytes,
    plain: Uint8Array,
    random: Random = HOST,
): Promise<Bytes> {
    if (
        !Number.isInteger(recordSize) ||
        recordSize < FEWEST_RECORD_BYTES ||
        recordSize > 0xffff_ffff ||
        keyId.length > 255
    ) {
        throw new CryptoError('uncodable');
    }
    const salt = drawn(random, SALT) ?? throwing(new CryptoError('unsealable', key.name()));
    return coded(key.exposeBytes(), salt, recordSize, keyId, plain, 0);
}

/**
 * What the coded body `sealed` holds under the keying material `key`. It throws a
 * {@link CryptoError} as `unsealed` where it was coded under other keying material, changed since,
 * cut short, or is no coded body.
 */
export async function openCoded(key: SharedKey, sealed: Bytes): Promise<Bytes> {
    const read = header(sealed);
    const plain =
        read === undefined ? undefined : await opened(key.exposeBytes(), read[0], read[1], read[3]);
    return plain ?? throwing(new CryptoError('unsealed', key.name()));
}
