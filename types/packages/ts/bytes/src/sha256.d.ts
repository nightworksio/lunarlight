import type { Bytes } from './text.ts';
/** The SHA-256 of `bytes`, its 32 bytes, in memory of their own, as WebCrypto takes them. */
export declare function sha256(bytes: Uint8Array): Bytes;
/**
 * A SHA-256 taken as its bytes come: each whole block is worked into the hash as it is handed over,
 * and only the block not yet whole is kept, so a digest of many parts is taken in time and memory
 * that do not grow with how often it is asked for. {@link Sha256.digest} leaves it as it was, and
 * more bytes may follow.
 */
export declare class Sha256 {
    #private;
    constructor();
    /** Adds `bytes` after those before them, and answers this hash for the next. */
    update(bytes: Uint8Array): this;
    /** The SHA-256 of every byte handed over, its 32 bytes, in memory of their own. */
    digest(): Bytes;
}
