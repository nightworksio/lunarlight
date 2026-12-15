// What this package answers for a case, here and inside workerd, where the encoder and the decoders
// are the runtime's own.

import { type Fields, fields, hexBytes, list, number, text } from '../../tools/vectors.ts';
import {
    base64,
    ByteReader,
    fromBase64,
    fromLenientBase64,
    hex,
    isLowerHex,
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

/** A read of a structure refused, by the kind of refusal the vectors of `vectors/bytes/` name. */
class Refused extends Error {
    readonly kind: 'short' | 'trailing';

    constructor(kind: 'short' | 'trailing') {
        super(kind);
        this.kind = kind;
    }
}

/**
 * What the `reads` of a vector of `vectors/bytes/` answer of the bytes its `hex` writes, whose shape
 * is written at the head of `crates/lunarlight-bytes/tests/vectors.rs`. The reader refuses through
 * the caller's own refusal, which says no more than that it refused: `end` refuses as bytes left
 * behind, and every other read as too few bytes left.
 */
function read(written: string, reads: readonly unknown[]): unknown[] {
    let refusal: Refused['kind'] = 'short';
    const reader = new ByteReader(hexBytes(written), () => {
        throw new Refused(refusal);
    });
    return reads.map((one) => {
        refusal = one === 'end' ? 'trailing' : 'short';
        if (typeof one === 'object') {
            return hex(reader.take(number(fields(one, ['take'])['take'])));
        }
        const name = text(one);
        switch (name) {
            case 'byte':
                return reader.byte();
            case 'u16':
                return reader.u16();
            case 'u32':
                return reader.u32();
            case 'u64':
                return String(reader.u64());
            case 'counted_u8':
                return hex(reader.countedU8());
            case 'counted_u16':
                return hex(reader.countedU16());
            case 'left':
                return hex(reader.left());
            case 'end':
                reader.end();
                return null;
            default:
                throw new TypeError(`no read named ${name}`);
        }
    });
}

/**
 * Every reading of the `text`, the `bytes` and the `base64` of an input, the `json` read exact,
 * the `reads` of the bytes its `hex` writes, or whether its `lower_hex` is hexadecimal in lower case.
 */
export function answer(input: Fields): unknown {
    const given = fields(input, ['text', 'bytes', 'base64', 'json', 'hex', 'reads', 'lower_hex']);
    if (given['lower_hex'] !== undefined) {
        return isLowerHex(text(given['lower_hex']));
    }
    if (given['reads'] !== undefined) {
        return read(text(given['hex']), list(given['reads']));
    }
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
