// What a plain scalar is, by the core schema of YAML 1.2.
//
// A scalar written without quotes is a null, a boolean, an integer or a float where it is spelled as
// the core schema spells one, and text otherwise. The spellings are few and exact, and they are all
// there are: `yes`, `no`, `on`, `off`, `y` and `n` are text, as are `1_000`, `1:30`, `2001-12-14`
// and `-0x1f`, whatever YAML 1.1 made of them.

import { LEAST_I64, MOST_I64 } from '@nightworksio/lunarlight-shared';

/** What a plain scalar is: text where it is `undefined`, and an integer a `bigint`. */
export type Plain = null | boolean | bigint | number | undefined;

/** An integer is spelled as the core schema spells one, and 64 bits do not hold it. */
export const OVERFLOW: unique symbol = Symbol('overflow');

const BASES: readonly (readonly [string, RegExp])[] = [
    ['0o', /^[0-7]+$/u],
    ['0x', /^[0-9a-fA-F]+$/u],
];

/**
 * What the plain scalar `text` is.
 *
 * A decimal integer is every digit of it: `017` is seventeen, and `0o17` fifteen. A float is the
 * double nearest to what is written, so `1e999` is infinity, as it is to every reader of doubles.
 */
export function plain(text: string): Plain | typeof OVERFLOW {
    switch (text) {
        case '':
        case '~':
        case 'null':
        case 'Null':
        case 'NULL':
            return null;
        case 'true':
        case 'True':
        case 'TRUE':
            return true;
        case 'false':
        case 'False':
        case 'FALSE':
            return false;
        case '.nan':
        case '.NaN':
        case '.NAN':
            return Number.NaN;
        default:
            return number(text);
    }
}

/** What `text` is where it is no word of the schema: a number, or text. */
function number(text: string): Plain | typeof OVERFLOW {
    // The two bases the schema adds take no sign.
    for (const [prefix, digits] of BASES) {
        if (text.startsWith(prefix) && digits.test(text.slice(2))) {
            return within(BigInt(text));
        }
    }
    const unsigned = /^[-+]/u.test(text) ? text.slice(1) : text;
    if (unsigned === '.inf' || unsigned === '.Inf' || unsigned === '.INF') {
        return text.startsWith('-') ? Number.NEGATIVE_INFINITY : Number.POSITIVE_INFINITY;
    }
    if (/^\d+$/u.test(unsigned)) {
        return within(BigInt(text));
    }
    if (/^(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][-+]?\d+)?$/u.test(unsigned)) {
        return Number(text);
    }
    return undefined;
}

/** `value` where 64 bits hold it. */
function within(value: bigint): bigint | typeof OVERFLOW {
    return value < LEAST_I64 || value > MOST_I64 ? OVERFLOW : value;
}
