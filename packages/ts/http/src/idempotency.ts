// The `Idempotency-Key` a request carries, so that a service that receives it twice carries it out
// once, made, carried and read as the Rust crate's `IdempotencyKey` is. A key is no credential, so
// it is shown.

import { longerThan, lower, RefusedAt, trimmed } from '@nightworksio/lunarlight-shared';
import { fromHex, hex } from '@nightworksio/lunarlight-encoding';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { unwrittenAt } from './field.ts';
import { type HttpRequest, replacing } from './flow.ts';
import type { Headers } from './retry.ts';

/** The text of a UUID, in either case: five groups of 8, 4, 4, 4 and 12 hexadecimal digits. */
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/iu;

/**
 * The 16 `bytes` as the text of a UUID, in lower case, as RFC 9562 has one written and the crate's
 * `uuid_text` writes it: the one text {@link uuidBytes} reads back to them that no one writes in
 * another case.
 *
 * @throws {RangeError} where there are not 16 of them, which the Rust crate's type does not allow
 */
export function uuidText(bytes: Uint8Array): string {
    if (bytes.length !== 16) {
        throw new RangeError(`a UUID is 16 bytes, and ${String(bytes.length)} are none`);
    }
    const digits = hex(bytes);
    return `${digits.slice(0, 8)}-${digits.slice(8, 12)}-${digits.slice(12, 16)}-${digits.slice(16, 20)}-${digits.slice(20)}`;
}

/**
 * The 16 bytes the text of a UUID writes, in either case, as the crate's `uuid_bytes` reads them,
 * or nothing where it is not one. A reader that keeps one spelling of each value compares the text
 * with {@link uuidText} of what this reads.
 */
export function uuidBytes(text: string): Uint8Array<ArrayBuffer> | undefined {
    if (!UUID.test(text)) {
        return undefined;
    }
    return fromHex(text.replaceAll('-', ''));
}

/** The header a key travels in. */
export const IDEMPOTENCY_HEADER = 'Idempotency-Key';
/** The most bytes of a key. */
export const MOST_KEY_BYTES = 255;

/** What makes a text no idempotency key, by its name in every language. */
export type IdempotencyKeyKind = 'empty' | 'too_long' | 'character';

const SAYS: Readonly<Record<IdempotencyKeyKind, string>> = {
    empty: 'an idempotency key is not empty',
    too_long: 'an idempotency key is at most 255 bytes',
    character:
        'an idempotency key is printable ASCII and spaces, with no space at an end and no `"` first',
};

/** Why a text is no idempotency key, and the byte it is at. */
export class IdempotencyKeyError extends RefusedAt<IdempotencyKeyKind> {
    override readonly name = 'IdempotencyKeyError';

    /** @internal */
    constructor(kind: IdempotencyKeyKind, at: number) {
        super(kind, SAYS[kind], at);
    }
}

/**
 * The name of one attempt at a change: printable ASCII and spaces, with no space at either end and
 * no `"` first, so that it cannot end the header it travels in and every service reads it as
 * written; a key written bare that started with a quote would be read as a quoted string.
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
        if (longerThan(key, MOST_KEY_BYTES)) {
            throw new IdempotencyKeyError('too_long', MOST_KEY_BYTES);
        }
        // A key written bare that starts with a quote is read as a quoted string; every other byte
        // is held to what a header carries.
        const refused = key.startsWith('"') ? 0 : unwrittenAt(key);
        if (refused !== undefined) {
            throw new IdempotencyKeyError('character', refused);
        }
        return new IdempotencyKey(key);
    }

    /**
     * A key made of sixteen `bytes` drawn at random, written as a version 4 UUID.
     *
     * @throws {RangeError} where there are not sixteen of them
     */
    static fromRandom(bytes: Uint8Array): IdempotencyKey {
        const drawn = Uint8Array.from(bytes);
        // The version is the high nibble of the byte at 6, and the variant the two high bits of
        // the byte at 8.
        drawn[6] = ((drawn[6] ?? 0) & 0x0f) | 0x40;
        drawn[8] = ((drawn[8] ?? 0) & 0x3f) | 0x80;
        return new IdempotencyKey(uuidText(drawn));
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
        const value = trimmed(one[1], ' \t');
        const key = value.startsWith('"') ? unquoted(value.slice(1)) : value;
        try {
            return key === undefined ? undefined : IdempotencyKey.new(key);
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
 * The rest of a structured-field string after its opening quote, its escapes undone, where it is
 * closed at its end: a `\` stands only before a `"` or a `\`. Read a character at a time, so a value
 * of any length is read without a pattern that runs out of stack.
 */
function unquoted(quoted: string): string | undefined {
    const end = quoted.length - 1;
    if (quoted.charAt(end) !== '"') {
        return undefined;
    }
    let text = '';
    for (let at = 0; at < end; at++) {
        let character = quoted.charAt(at);
        if (character === '\\') {
            at++;
            character = quoted.charAt(at);
            // An escape is of a `"` or a `\`, and the quote that closes the string is none.
            if (at === end || (character !== '"' && character !== '\\')) {
                return undefined;
            }
        } else if (character === '"') {
            return undefined;
        }
        text += character;
    }
    return text;
}

/**
 * `request` carrying `key` as its `Idempotency-Key`, in place of any it carried, and said to be
 * repeatable: a service that honours the key carries out a request it receives twice once.
 */
export function idempotent(request: HttpRequest, key: IdempotencyKey): HttpRequest {
    const keyed = replacing(request, IDEMPOTENCY_HEADER, SecretText.of(key.asStr()));
    return keyed.with({ repeatable: true });
}
