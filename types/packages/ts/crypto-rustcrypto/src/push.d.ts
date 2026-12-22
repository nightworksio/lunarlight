import { type Bytes, type Random } from '../../bytes/src/index.ts';
import { type AgreementPrivateKey, type AuthSecret, type SharedKey, type Subscription } from '../../crypto/src/index.ts';
/** `length` bytes HKDF-SHA256 derives from `keying` under `salt` with `info`. */
export declare function hkdf(keying: Bytes, salt: Bytes, info: Bytes, length: number): Promise<Bytes>;
/**
 * `plain` sealed as a push message for `to`, followed by `padding` zero bytes. The message key's
 * scalar is drawn first from `random`, the host's where none is given, 32 bytes read big-endian,
 * drawn again where it is zero or not below the curve's order, at most four times; then the 16
 * bytes of the salt. It throws a {@link CryptoError}: `too_long` past {@link MOST_PUSH_BYTES},
 * which is asked first, and for a padding that is no whole number of bytes, which Rust's count of
 * bytes cannot be, so none is sealed for it; `refused` for a browser key off the curve;
 * `unsealable` where `random` gives no bytes or four draws give no scalar.
 */
export declare function sealPush(to: Subscription, plain: Uint8Array, padding?: number, random?: Random): Promise<Bytes>;
/**
 * What the push message `sealed` holds, for the browser whose private key is `key` and whose `auth`
 * secret is `auth`. It throws a {@link CryptoError}: `unsealed` where it was sealed for another
 * browser, changed since, or is no coded body; `refused` where `key` is not a scalar of the curve.
 */
export declare function openPush(key: AgreementPrivateKey, auth: AuthSecret, sealed: Bytes): Promise<Bytes>;
/**
 * `plain` coded under the keying material `key` in records of `recordSize` bytes under the key id
 * `keyId`, with a salt of 16 bytes drawn from `random`. It throws a {@link CryptoError} as
 * `uncodable` for a record size below 18 or past 2^32 - 1 or a key id past 255 bytes, which is
 * asked before anything is drawn, and as `unsealable` where no bytes are drawn.
 */
export declare function sealCoded(key: SharedKey, recordSize: number, keyId: Bytes, plain: Uint8Array, random?: Random): Promise<Bytes>;
/**
 * What the coded body `sealed` holds under the keying material `key`. It throws a
 * {@link CryptoError} as `unsealed` where it was coded under other keying material, changed since,
 * cut short, or is no coded body.
 */
export declare function openCoded(key: SharedKey, sealed: Bytes): Promise<Bytes>;
