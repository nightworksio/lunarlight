// A value written back as JSON as the Rust crate writes one it read without knowing its shape.

import { byBytes, LEAST_I64, MOST_U64 } from '@nightworksio/lunarlight-shared';
import { type Node, quoted } from '@nightworksio/lunarlight-json';

import { malformed, textIn } from './read.ts';

/**
 * The digits of u64's most, and of i64's least without its sign: the whole numbers the Rust crate
 * keeps as written lie between them. A whole number's digits are compared with them as texts, so a
 * stranger's thousand digits are never read as a number at all.
 */
const MOST_WHOLE = String(MOST_U64);
const LEAST_WHOLE = String(LEAST_I64).slice(1);

/**
 * `node` written back as JSON: no space between its parts, an object's members in the order of
 * their keys' bytes and a key written twice holding its later value, a whole number as it was
 * written, and any other number as the double nearest it, in the fewest digits that read back as
 * it.
 *
 * @throws {ForgeError} `malformed` where a number is too large for a double
 */
export function compact(node: Node): string {
    switch (node.kind) {
        case 'null':
            return 'null';
        case 'bool':
            return node.said === true ? 'true' : 'false';
        case 'string':
            return quoted(textIn(node));
        case 'number':
            // A number is said as it is written.
            return numberWritten(String(node.said));
        case 'array':
            return `[${node.children.map(compact).join(',')}]`;
        case 'object':
            return object(node);
    }
}

function object(node: Node): string {
    const found = new Map<string, Node>();
    for (const member of node.children) {
        found.set(member.name(), member);
    }
    const written = [...found]
        .sort(([one], [other]) => byBytes(one, other))
        .map(([name, member]) => `${quoted(name)}:${compact(member)}`);
    return `{${written.join(',')}}`;
}

function numberWritten(written: string): string {
    const negative = written.startsWith('-');
    const digits = negative ? written.slice(1) : written;
    const bound = negative ? LEAST_WHOLE : MOST_WHOLE;
    // A whole number is kept as written from i64's least to u64's most, as the Rust crate keeps
    // it. Digits as many as the bound's compare as their numbers do, as JSON writes no number with
    // a leading zero. A negative zero is no integer to the Rust crate: it is the double -0.0.
    const within =
        digits.length < bound.length || (digits.length === bound.length && digits <= bound);
    if (/^\d+$/.test(digits) && within && written !== '-0') {
        return written;
    }
    return double(Number(written));
}

/**
 * `value` as the Rust crate writes a double: in the fewest digits that read back as it, with a
 * point, or with an exponent where it is less than 10^-5 or at least 10^16, signed either way.
 */
function double(value: number): string {
    if (!Number.isFinite(value)) {
        throw malformed();
    }
    const sign = value < 0 || Object.is(value, -0) ? '-' : '';
    // With no digits named, the fewest that read back as it, and the power of ten with its sign,
    // `+` too, as the Rust crate writes it: zero is `0e+0`.
    const exponential = Math.abs(value).toExponential();
    const e = exponential.indexOf('e');
    const digits = exponential.slice(0, e).replace('.', '');
    const power = exponential.slice(e + 1);
    const length = digits.length;
    // The value is 0.digits × 10^point.
    const point = Number(power) + 1;
    let shown: string;
    if (point >= length && point <= 16) {
        shown = `${digits}${'0'.repeat(point - length)}.0`;
    } else if (point > 0 && point <= 16) {
        shown = `${digits.slice(0, point)}.${digits.slice(point)}`;
    } else if (point > -5 && point <= 0) {
        shown = `0.${'0'.repeat(-point)}${digits}`;
    } else if (length === 1) {
        shown = `${digits}e${power}`;
    } else {
        shown = `${digits.slice(0, 1)}.${digits.slice(1)}e${power}`;
    }
    return sign + shown;
}
