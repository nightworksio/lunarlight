// What a value is sealed for and with, as the Rust crate's `Sealing` and `Cipher` name it: the
// purpose its key is derived for, the data it is bound to, and the cipher. The value is sealed by
// `@nightworksio/lunarlight-crypto-rustcrypto`, as the Rust adapter seals it beside the crate.

import type { Bytes } from '@nightworksio/lunarlight-bytes';

/**
 * The cipher a value is sealed with, by the name its standard gives it: AES-256-GCM, the default
 * and the one a host with AES in its instructions seals fastest with, or ChaCha20-Poly1305 of RFC
 * 8439, for a host without them. Either takes a 32-byte key, a 12-byte nonce and a 16-byte tag, so
 * a value sealed with either is laid out the same, and a value opens with the one it was sealed
 * with alone.
 */
export type Cipher = 'AES-256-GCM' | 'ChaCha20-Poly1305';

/** Every {@link Cipher}, the default first. */
export const CIPHERS: readonly Cipher[] = ['AES-256-GCM', 'ChaCha20-Poly1305'];

/**
 * The {@link Cipher} `name` names, in that case alone, as the Rust crate's `Cipher::named` finds
 * one.
 */
export function cipherNamed(name: string): Cipher | undefined {
    return CIPHERS.find((cipher) => cipher === name);
}

/**
 * What a value is sealed for: the purpose the key it is sealed under is derived for, and the data
 * it is bound to, both of which must be the same again for it to open, and the cipher, AES-256-GCM
 * where it names none. A value sealed for one purpose cannot be opened as another's, and bound
 * data travels beside the sealed value, not in it.
 */
export interface Sealing {
    /** The purpose the key is derived for. */
    readonly purpose: string;
    /** The data the value is bound to. */
    readonly bound: Bytes;
    /** The cipher it is sealed with. */
    readonly cipher?: Cipher | undefined;
}
