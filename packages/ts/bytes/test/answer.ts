// What this package answers for a vector of `vectors/bytes/`, here and inside workerd.

import { hex } from '@nightworksio/lunarlight-encoding';

import { type Fields, fields, hexBytes, list, number, text } from '../../tools/vectors.ts';
import { ByteReader, decimal, digits, isLowerHex, leadingDigits } from '../src/index.ts';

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
 * What the `reads` of the bytes its `hex` writes answer, whether its `lower_hex` is hexadecimal in
 * lower case, or its `decimal`'s digits read within `most`.
 */
export function answer(input: Fields): unknown {
    const given = fields(input, ['hex', 'reads', 'lower_hex', 'decimal', 'most']);
    if (given['lower_hex'] !== undefined) {
        return isLowerHex(text(given['lower_hex']));
    }
    if (given['decimal'] !== undefined) {
        const written = text(given['decimal']);
        const value = decimal(written, BigInt(text(given['most'])));
        return {
            digits: digits(written),
            leading: leadingDigits(written),
            value: value === undefined ? null : String(value),
        };
    }
    return read(text(given['hex']), list(given['reads']));
}
