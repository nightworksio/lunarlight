import { type Bytes } from '../../bytes/src/index.ts';
/**
 * `text` under the key stream from block `first` on, under `key` and `nonce` (section 2.4). Each
 * block is drawn at the first byte it covers, and wiped once the next is drawn and at the end.
 */
export declare function chacha20(key: Bytes, first: number, nonce: Bytes, text: Bytes): Bytes;
/** The Poly1305 tag of `message` under the one-time key `key` (section 2.5). */
export declare function poly1305(key: Bytes, message: Bytes): Bytes;
/**
 * `plain` sealed under `key` with `nonce`, bound to `bound`: the ciphertext and then the tag. The key
 * is of 32 bytes and the nonce of 12, as the `Sealer` port hands them.
 */
export declare function chacha20Poly1305Sealed(key: Bytes, nonce: Bytes, bound: Bytes, plain: Bytes): Bytes;
/**
 * What `sealed`, the ciphertext and then the tag, holds under `key` with `nonce`, bound to
 * `bound`; nothing where its tag does not hold, which is compared in full before anything is
 * deciphered. The key is of 32 bytes, the nonce of 12 and `sealed` at least as long as a tag, as
 * the `Sealer` port hands them.
 */
export declare function chacha20Poly1305Opened(key: Bytes, nonce: Bytes, bound: Bytes, sealed: Bytes): Bytes | undefined;
