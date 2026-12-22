import type { Bytes } from '../../bytes/src/index.ts';
/** What `use` makes of the copy of a secret `bytes`, which is wiped once it is done. */
export declare function withBytes<T>(bytes: Bytes, use: (bytes: Bytes) => T | Promise<T>): Promise<T>;
