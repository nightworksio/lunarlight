// The values a message is given, of a closed set, and how English writes each in a sentence, as
// the Rust crate `lunarlight-said` does.

import { numbered } from '@nightworksio/lunarlight-bytes';

import type { Said } from './said.ts';

/** A decimal as it is written, its zeros kept: `1.10` is not `1.1`. */
export interface Decimal {
    readonly kind: 'decimal';
    readonly value: string;
}

/** An instant as RFC 3339 writes one. */
export interface Instant {
    readonly kind: 'instant';
    readonly value: string;
}

/**
 * A value a message is given. Each is made by the function of its kind, and none is made of
 * whatever has a `toString`: a type that holds a credential is no argument.
 */
export type Argument =
    | { readonly kind: 'text' | 'name'; readonly value: string }
    | { readonly kind: 'whole' | 'bytes'; readonly value: bigint }
    | { readonly kind: 'lasting'; readonly value: number }
    | { readonly kind: 'list'; readonly value: readonly string[] }
    | { readonly kind: 'said'; readonly value: Said }
    | { readonly kind: 'withheld' }
    | Decimal
    | Instant;

function worded(kind: 'text' | 'name', value: string): Argument {
    return { kind, value };
}

/** A text, which is written as it is. */
export function text(value: string): Argument {
    return worded('text', value);
}

/** A name of a closed set, which no language translates. */
export function name(value: string): Argument {
    return worded('name', value);
}

/**
 * A whole number.
 *
 * @throws RangeError where it is a number that is not whole, or past what a number holds exactly,
 * which a bigint does
 */
export function whole(value: number | bigint): Argument {
    return { kind: 'whole', value: exactly(value) };
}

/**
 * A size in bytes.
 *
 * @throws RangeError as {@link whole} does
 */
export function bytes(value: number | bigint): Argument {
    return { kind: 'bytes', value: exactly(value) };
}

/** `value` as the whole number it is. */
function exactly(value: number | bigint): bigint {
    if (typeof value === 'number' && !Number.isSafeInteger(value)) {
        throw new RangeError(`${String(value)} is no whole number a number holds exactly`);
    }
    return BigInt(value);
}

/**
 * The decimal `value` writes: digits, with a `-` before them or none, and with a point and more
 * digits after them or none. Nothing for any other text.
 */
export function decimal(value: string): Decimal | undefined {
    return /^-?\d+(?:\.\d+)?$/.test(value) ? { kind: 'decimal', value } : undefined;
}

/**
 * The instant `value` writes in the form of RFC 3339, its `T` and `Z` in capitals. Nothing for any
 * other text. The form is held, and not whether the calendar has the date.
 */
export function instant(value: string): Instant | undefined {
    const form = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})$/;
    return form.test(value) ? { kind: 'instant', value } : undefined;
}

/**
 * A length of time, in milliseconds.
 *
 * @throws RangeError where it is not a whole number of them, or is below none
 */
export function lasting(milliseconds: number): Argument {
    if (!Number.isSafeInteger(milliseconds) || milliseconds < 0) {
        throw new RangeError(`${String(milliseconds)} is no length of time in milliseconds`);
    }
    return { kind: 'lasting', value: milliseconds };
}

/** Several texts, all of which are meant. */
export function list(value: readonly string[]): Argument {
    return { kind: 'list', value: [...value] };
}

/** Another message, said in the same language as the one it is in. */
export function nested(value: Said): Argument {
    return { kind: 'said', value };
}

/** Whether English counts `value` in the singular: 1, and 1 below nothing. */
export function one(value: number | bigint): boolean {
    return /^-?1$/.test(String(value));
}

/** Whether English counts `value` in the plural, as it counts nothing. */
export function many(value: number | bigint): boolean {
    return !one(value);
}

/** How many digits English writes between two commas. */
const GROUP = 3;

/**
 * A whole number as English writes one for a reader, a comma between each three digits from the
 * last: `65,536`.
 */
export function grouped(value: number | bigint): string {
    const written = String(value);
    const sign = written.startsWith('-') ? '-' : '';
    const digits = written.slice(sign.length);
    // The first group has the digits that are over.
    const over = digits.length % GROUP;
    const first = over === 0 ? [] : [digits.slice(0, over)];
    const groups = Array.from({ length: Math.floor(digits.length / GROUP) }, (_, at) =>
        digits.slice(over + at * GROUP, over + (at + 1) * GROUP),
    );
    return sign + [...first, ...groups].join(',');
}

/** A length of time in milliseconds as English says it in seconds: `1 second`, `0.25 seconds`. */
export function seconds(milliseconds: number): string {
    return `${milliseconds / 1000} ${milliseconds === 1000 ? 'second' : 'seconds'}`;
}

/** A size as English says it: `1 byte`, `512 bytes`. */
export function sized(value: number): string {
    return numbered(value, 'byte', 'bytes');
}

/** Several texts as CLDR has English list them: `a`, `a and b`, and `a, b, and c`. */
export function listed(texts: readonly string[]): string {
    const last = texts.at(-1) ?? '';
    const before = texts.slice(0, -1);
    if (before.length === 0) {
        return last;
    }
    return `${before.join(', ')}${before.length === 1 ? '' : ','} and ${last}`;
}
