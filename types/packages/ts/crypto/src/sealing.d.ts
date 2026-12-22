import { type Bytes } from '../../bytes/src/index.ts';
/**
 * The cipher a value is sealed with, by the name its standard gives it: AES-256-GCM, the default
 * and the one a host with AES in its instructions seals fastest with, or ChaCha20-Poly1305 of RFC
 * 8439, for a host without them. Either takes a 32-byte key, a 12-byte nonce and a 16-byte tag, so
 * a value sealed with either is laid out the same, and a value opens with the one it was sealed
 * with alone.
 */
export type Cipher = 'AES-256-GCM' | 'ChaCha20-Poly1305';
/** Every {@link Cipher}, the default first. */
export declare const CIPHERS: readonly Cipher[];
/**
 * The {@link Cipher} `name` names, in that case alone, as the Rust crate's `Cipher::named` finds
 * one.
 */
export declare function cipherNamed(name: string): Cipher | undefined;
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
/**
 * The info HKDF-SHA256 derives the key of a value sealed for `purpose` with `cipher`, as the Rust
 * crate's `Sealing::info` writes it: the purpose, and for ChaCha20-Poly1305 a zero byte and the
 * cipher's name. One shared key and purpose so never key two algorithms, as one key is held to one
 * algorithm (NIST SP 800-57, section 5.2). AES-256-GCM's info is the purpose alone, and the zero
 * byte keeps a purpose that ends in the cipher's name from running into it.
 */
export declare function sealingInfo(purpose: string, cipher: Cipher): Bytes;
