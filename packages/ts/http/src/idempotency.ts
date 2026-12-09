// The `Idempotency-Key` a request carries, so that a service that receives it twice carries it out
// once, made, carried and read as the Rust crate's `IdempotencyKey` is. A key is no credential, so
// it is shown.

import { lower, utf8 } from '@nightworksio/lunarlight-bytes';
import { SecretText } from '@nightworksio/lunarlight-secret';

import type { HttpRequest } from './flow.ts';
import type { Headers } from './retry.ts';
import { trimmed } from './trim.ts';

/** The header a key travels in. */
export const IDEMPOTENCY_HEADER = 'Idempotency-Key';
/** The most bytes of a key. */
export const MOST_KEY_BYTES = 255;

/** What makes a text no idempotency key, by its name in every language. */
export type IdempotencyKeyKind = 'empty' | 'too_long' | 'character';

const SAYS: Readonly<Record<IdempotencyKeyKind, string>> = {
    empty: 'an idempotency key is not empty',
    too_long: 'an idempotency key is at most 255 bytes',
    character: 'an idempotency key is printable ASCII and spaces, with no space at an end',
};

/** Why a text is no idempotency key, and the byte it is at. */
export class IdempotencyKeyError extends Error {
    override readonly name = 'IdempotencyKeyError';
    /** The kind's name, the same in every language. */
    readonly kind: IdempotencyKeyKind;
    /** The byte the fault is at, counted from 0. */
    readonly at: number;

    /** @internal */
    constructor(kind: IdempotencyKeyKind, at: number) {
        super(`${SAYS[kind]}, at byte ${at}`);
        this.kind = kind;
        this.at = at;
    }
}

/**
 * The name of one attempt at a change: printable ASCII and spaces, with no space at either end, so
 * that it cannot end the header it travels in and every service reads it as written.
 */
export class IdempotencyKey {
    readonly #key: string;

    private constructor(key: string) {
        this.#key = key;
    }

    /** `key`, checked: an {@link IdempotencyKeyError} that names the byte where it goes wrong. */
    static new(key: string): IdempotencyKey {
        if (key === '') {
            throw new IdempotencyKeyError('empty', 0);
        }
        if (utf8(key).length > MOST_KEY_BYTES) {
            throw new IdempotencyKeyError('too_long', MOST_KEY_BYTES);
        }
        // Every character before the first that is refused is one byte, so its place is its byte.
        const refused = /^ |[^ -~]| $/.exec(key);
        if (refused !== null) {
            throw new IdempotencyKeyError('character', refused.index);
        }
        return new IdempotencyKey(key);
    }

    /** A key made of sixteen `bytes` drawn at random, written as a version 4 UUID. */
    static fromRandom(bytes: Uint8Array): IdempotencyKey {
        const hex = [...bytes].map((byte) => byte.toString(16).padStart(2, '0')).join('');
        // The version is the nibble at 12, and the variant the two bits above the one at 16.
        const variant = ((Number.parseInt(hex.charAt(16), 16) & 0x3) | 0x8).toString(16);
        return new IdempotencyKey(
            `${hex.slice(0, 8)}-${hex.slice(8, 12)}-4${hex.slice(13, 16)}-${variant}${hex.slice(17, 20)}-${hex.slice(20, 32)}`,
        );
    }

    /**
     * The key `headers` carry, as a service reads it: the one `Idempotency-Key` field, bare or a
     * structured-field string; nothing where there is none, where there are two, or where it is no key.
     */
    static read(headers: Headers): IdempotencyKey | undefined {
        const sent = headers.filter(([name]) => lower(name) === 'idempotency-key');
        const [one] = sent;
        if (one === undefined || sent.length > 1) {
            return undefined;
        }
        let value = trimmed(one[1], /[ \t]/);
        if (value.startsWith('"')) {
            if (!/^"(?:[^"\\]|\\["\\])*"$/.test(value)) {
                return undefined;
            }
            value = value.slice(1, -1).replace(/\\(.)/g, '$1');
        }
        try {
            return IdempotencyKey.new(value);
        } catch {
            return undefined;
        }
    }

    /** The key, as written. */
    asStr(): string {
        return this.#key;
    }

    /** The key as its header writes it: bare, as every service reads it. */
    toString(): string {
        return this.#key;
    }

    /** The key, which is no credential. */
    toJSON(): string {
        return this.#key;
    }
}

/**
 * `request` carrying `key` as its `Idempotency-Key`, in place of any it carried, and said to be
 * repeatable: a service that honours the key carries out a request it receives twice once.
 */
export function idempotent(request: HttpRequest, key: IdempotencyKey): HttpRequest {
    const headers = request.headers.filter(([name]) => lower(name) !== 'idempotency-key');
    return {
        ...request,
        headers: [...headers, [IDEMPOTENCY_HEADER, SecretText.of(key.asStr())]],
        repeatable: true,
    };
}
