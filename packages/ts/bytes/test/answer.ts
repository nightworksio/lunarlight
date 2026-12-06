// What this package answers for a case, here and inside workerd, where the encoder and the decoders
// are the runtime's own.

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    base64,
    fromBase64,
    fromLenientBase64,
    joined,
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

/** Every reading of the `text`, the `bytes` and the `base64` of an input. */
export function answer(input: Fields): unknown {
    const given = fields(input, ['text', 'bytes', 'base64']);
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
