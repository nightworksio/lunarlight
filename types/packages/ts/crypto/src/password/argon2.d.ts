import { type Bytes } from '../../../bytes/src/index.ts';
/** The BLAKE2b of `bytes`, `length` bytes of it (1 to 64), without a key. */
export declare function blake2b(bytes: Uint8Array, length: number): Bytes;
/**
 * The Argon2id hash of `password` with `salt`, `length` bytes of it, filling `memory` KiB in
 * `lanes` lanes `passes` times, one lane after another. The caller has held each to what Argon2
 * takes.
 */
export declare function argon2id(password: Uint8Array, salt: Uint8Array, memory: number, passes: number, lanes: number, length: number): Bytes;
