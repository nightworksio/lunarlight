import { RefusedAt } from '../../bytes/src/index.ts';
import { type HttpRequest } from './flow.ts';
import type { Headers } from './retry.ts';
/**
 * A UUID written as text in lower case, and read back to its bytes in either case, as the crate's
 * `uuid_text` and `uuid_bytes` are.
 */
export { uuidBytes, uuidText } from '../../bytes/src/index.ts';
/** The header a key travels in. */
export declare const IDEMPOTENCY_HEADER = "Idempotency-Key";
/** The most bytes of a key. */
export declare const MOST_KEY_BYTES = 255;
/** What makes a text no idempotency key, by its name in every language. */
export type IdempotencyKeyKind = 'empty' | 'too_long' | 'character';
/** Why a text is no idempotency key, and the byte it is at. */
export declare class IdempotencyKeyError extends RefusedAt<IdempotencyKeyKind> {
    readonly name = "IdempotencyKeyError";
    /** @internal */
    constructor(kind: IdempotencyKeyKind, at: number);
}
/**
 * The name of one attempt at a change: printable ASCII and spaces, with no space at either end and
 * no `"` first, so that it cannot end the header it travels in and every service reads it as
 * written; a key written bare that started with a quote would be read as a quoted string.
 */
export declare class IdempotencyKey {
    #private;
    private constructor();
    /** `key`, checked: an {@link IdempotencyKeyError} that names the byte where it goes wrong. */
    static new(key: string): IdempotencyKey;
    /**
     * A key made of sixteen `bytes` drawn at random, written as a version 4 UUID.
     *
     * @throws {RangeError} where there are not sixteen of them
     */
    static fromRandom(bytes: Uint8Array): IdempotencyKey;
    /**
     * The key `headers` carry, as a service reads it: the one `Idempotency-Key` field, bare or a
     * structured-field string; nothing where there is none, where there are two, or where it is no key.
     */
    static read(headers: Headers): IdempotencyKey | undefined;
    /** The key, as written. */
    asStr(): string;
    /** The key as its header writes it: bare, as every service reads it. */
    toString(): string;
    /** The key, which is no credential. */
    toJSON(): string;
}
/**
 * `request` carrying `key` as its `Idempotency-Key`, in place of any it carried, and said to be
 * repeatable: a service that honours the key carries out a request it receives twice once.
 */
export declare function idempotent(request: HttpRequest, key: IdempotencyKey): HttpRequest;
