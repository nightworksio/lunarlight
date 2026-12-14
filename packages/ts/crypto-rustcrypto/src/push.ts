// Bodies sealed in RFC 8188's `aes128gcm` content coding, and Web Push's messages in it as RFC 8291
// has them, with WebCrypto, byte for byte as the Rust implementation of the ports writes them.

import {
    ByteReader,
    type Bytes,
    HOST_RANDOM,
    joined,
    type Random,
    utf8,
} from '@nightworksio/lunarlight-bytes';
import {
    type AgreementPrivateKey,
    AGREEMENT_PUBLIC_LENGTH,
    AgreementPublicKey,
    type AuthSecret,
    CryptoError,
    FEWEST_RECORD_BYTES,
    MOST_PUSH_BYTES,
    PUSH_RECORD_SIZE,
    SALT_LENGTH,
    type SharedKey,
    type Subscription,
} from '@nightworksio/lunarlight-crypto';

import { agree, half, imported, privateKey, publicKey, takes, throwing } from './agreement.ts';

/** The bytes of a salt and of a tag. */
const SALT = SALT_LENGTH;
const TAG = 16;

/** How many times a scalar is drawn before the source is taken to give none. */
const SCALAR_DRAWS = 4;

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
export async function hkdf(
    keying: Bytes,
    salt: Bytes,
    info: Bytes,
    length: number,
): Promise<Bytes> {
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

/**
 * The nonce of record `number`: its number, big-endian, put by exclusive or into the last eight
 * bytes. The records are counted in an array, which holds fewer than 2^32, so a number is below
 * it, and the four bytes before the last four are those of the first nonce.
 */
function nonce(first: Bytes, number: number): Bytes {
    const made = first.slice();
    const view = new DataView(made.buffer);
    view.setUint32(8, view.getUint32(8) ^ number);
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
    // Each record is sealed by its own nonce, so all of them are sealed at once.
    const records = await Promise.all(
        parts.map(async (part, number) => {
            const end =
                number === parts.length - 1
                    ? joined([Uint8Array.of(2), new Uint8Array(padding)])
                    : Uint8Array.of(1);
            return new Uint8Array(
                await crypto.subtle.encrypt(
                    { name: 'AES-GCM', iv: nonce(first, number), tagLength: 128 },
                    key,
                    joined([part, end]),
                ),
            );
        }),
    );
    return joined([salt, size, Uint8Array.of(keyId.length), keyId, ...records]);
}

/**
 * The salt, the record size, the key id and the records of `sealed`, each read from the front and
 * the record size big-endian; `refused` throws where it is no header. They are read from a copy, so
 * a caller that changes `sealed` while it is opened changes nothing that was read.
 */
function header(sealed: Bytes, refused: () => never): readonly [Bytes, number, Bytes, Bytes] {
    const reader = new ByteReader(sealed.slice(), refused);
    const salt = reader.take(SALT);
    const recordSize = reader.u32();
    const keyId = reader.countedU8();
    if (recordSize < FEWEST_RECORD_BYTES) {
        reader.refuse();
    }
    return [salt, recordSize, keyId, reader.left()];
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
        // A record shorter than its tag is refused by the cipher.
        const record = body.slice(number * recordSize, (number + 1) * recordSize);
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
        // The delimiter is the last byte that is not padding; a record of padding alone has none.
        const end = text.findLastIndex((byte) => byte !== 0);
        if (text[end] !== (number === count - 1 ? 2 : 1)) {
            return undefined;
        }
        plain.push(text.subarray(0, end));
    }
    return joined(plain);
}

/**
 * `plain` sealed as a push message for `to`, followed by `padding` zero bytes. The message key's
 * scalar is drawn first from `random`, the host's where none is given, 32 bytes read big-endian,
 * drawn again where it is zero or not below the curve's order, at most four times; then the 16
 * bytes of the salt. It throws a {@link CryptoError}: `too_long` past {@link MOST_PUSH_BYTES},
 * which is asked first, and for a padding that is no whole number of bytes, which Rust's count of
 * bytes cannot be, so none is sealed for it; `refused` for a browser key off the curve;
 * `unsealable` where `random` gives no bytes or four draws give no scalar.
 */
export async function sealPush(
    to: Subscription,
    plain: Uint8Array,
    padding = 0,
    random: Random = HOST_RANDOM,
): Promise<Bytes> {
    if (!Number.isSafeInteger(padding) || padding < 0 || plain.length > MOST_PUSH_BYTES - padding) {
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
    const unsealed = (): never => throwing(new CryptoError('unsealed', key.name()));
    const [salt, recordSize, point, body] = header(sealed, unsealed);
    // A key id that is no uncompressed point is a body sealed for nobody, as Rust reads it.
    const message =
        point.length === AGREEMENT_PUBLIC_LENGTH && point[0] === 4
            ? AgreementPublicKey.of(point)
            : unsealed();
    const theirs = (await publicKey(message.bytes())) ?? unsealed();
    const material = await keying(auth, await agree(ours, theirs), browser, message);
    return (await opened(material, salt, recordSize, body)) ?? unsealed();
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
    random: Random = HOST_RANDOM,
): Promise<Bytes> {
    if (
        !Number.isInteger(recordSize) ||
        recordSize < FEWEST_RECORD_BYTES ||
        recordSize > 0xff_ff_ff_ff ||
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
    const unsealed = (): never => throwing(new CryptoError('unsealed', key.name()));
    const [salt, recordSize, , body] = header(sealed, unsealed);
    return (await opened(key.exposeBytes(), salt, recordSize, body)) ?? unsealed();
}
