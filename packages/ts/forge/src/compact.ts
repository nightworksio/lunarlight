// A value written back as JSON as the Rust crate writes one it read without knowing its shape.

import { type Node, quoted } from '@nightworksio/lunarlight-json';

import { malformed, textIn } from './read.ts';

/** The most a whole number is kept as written: 2^64 - 1. */
const MOST_UNSIGNED = '18446744073709551615';

/** The least a whole number is kept as written: -2^63. */
const MOST_NEGATIVE = '9223372036854775808';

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
        // The reader gives every member of an object its key.
        found.set(String(member.key?.name), member);
    }
    const written = [...found]
        .sort(([one], [other]) => byBytes(one, other))
        .map(([name, member]) => `${quoted(name)}:${compact(member)}`);
    return `{${written.join(',')}}`;
}

/** The order of `one` and `other` by their bytes of UTF-8, which is the order of their code points. */
export function byBytes(one: string, other: string): number {
    const points = (text: string): number[] =>
        Array.from(text, (character) => Number(character.codePointAt(0)));
    const [a, b] = [points(one), points(other)];
    for (let at = 0; at < Math.min(a.length, b.length); at++) {
        const differs = Number(a[at]) - Number(b[at]);
        if (differs !== 0) {
            return differs;
        }
    }
    return a.length - b.length;
}

function numberWritten(written: string): string {
    const whole = /^(-?)([0-9]+)$/.exec(written);
    if (whole !== null) {
        const digits = String(whole[2]);
        const most = whole[1] === '-' ? MOST_NEGATIVE : MOST_UNSIGNED;
        const fits =
            digits.length < most.length || (digits.length === most.length && digits <= most);
        // A negative zero is no integer to the Rust crate: it is the double -0.0.
        if (fits && written !== '-0') {
            return written;
        }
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
    const magnitude = Math.abs(value);
    if (magnitude === 0) {
        return `${sign}0.0`;
    }
    // With no digits named, the fewest that read back as it.
    const [mantissa = '', power = '0'] = magnitude.toExponential().split('e');
    const digits = mantissa.replace('.', '');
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
        shown = `${digits}${exponent(point - 1)}`;
    } else {
        shown = `${digits.slice(0, 1)}.${digits.slice(1)}${exponent(point - 1)}`;
    }
    return sign + shown;
}

/** The exponent `power`, as the Rust crate writes it: with its sign, `+` too. */
function exponent(power: number): string {
    return power < 0 ? `e${power}` : `e+${power}`;
}
