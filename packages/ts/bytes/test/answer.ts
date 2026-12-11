// What this package answers for a case, here and inside workerd, where the encoder and the decoders
// are the runtime's own.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    base64,
    fromBase64,
    fromLenientBase64,
    joined,
    jsonTree,
    lossy,
    lower,
    same,
    textOf,
    utf8,
} from '../src/index.ts';

/** The bytes a case writes as a list of numbers. */
function bytes(written: unknown): Uint8Array {
    return Uint8Array.from(list(written).map(Number));
}

const numbers = (held: Uint8Array | undefined): number[] | null =>
    held === undefined ? null : Array.from(held);

/**
 * A list of JSON read exact, each integer written as its decimal digits and an `n`, since the
 * engine's own source of a number is what tells an integer.
 */
function exact(json: string): unknown {
    return list(jsonTree(json, true)?.[0]).map((value) =>
        typeof value === 'bigint' ? `${value}n` : value,
    );
}

/** Every reading of the `text`, the `bytes` and the `base64` of an input, or the `json` read exact. */
export function answer(input: Fields): unknown {
    const given = fields(input, ['text', 'bytes', 'base64', 'json']);
    if (given['json'] !== undefined) {
        return exact(text(given['json']));
    }
    const held = bytes(given['bytes']);
    const written = text(given['base64']);
    return {
        utf8: numbers(utf8(text(given['text']))),
        lower: lower(text(given['text'])),
        strict: textOf(held) ?? null,
        lossy: lossy(held),
        joined: numbers(joined([held, held])),
        same: [same(held, held), same(held, joined([held, held]))],
        base64: [base64(held), base64(held, false)],
        read: [numbers(fromBase64(written)), numbers(fromLenientBase64(written))],
    };
}
