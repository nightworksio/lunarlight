// The ends of a label, the lengths DNS takes and the ASCII STD3 does not, each side of each.
import { expect, test } from 'vitest';

import { type IdnaError, STRICT, toAscii } from '../src/index.ts';
import { Tables } from '../src/table.ts';

/** `name` in ASCII by every rule, or the kind it is refused with. */
function read(name: string, options = STRICT): string {
    try {
        return toAscii(name, options);
    } catch (error) {
        return (error as IdnaError).kind;
    }
}

test('a label ends in no hyphen, as it starts with none', () => {
    expect([read('abc-'), read('-abc'), read('a-bc')]).toEqual(['hyphen', 'hyphen', 'a-bc']);
});

test('a label is as long as DNS takes, and the dot of the root leaves one of no byte', () => {
    const [most, past] = ['a'.repeat(63), 'a'.repeat(64)];
    expect([read(most), read(past), read(`${most}.`)]).toEqual([most, 'length', 'length']);
    expect([read(''), read('.'), read('a..b')]).toEqual(['length', 'length', 'length']);
});

test('STD3 takes letters, digits and the hyphen of ASCII, and says nothing of the rest', () => {
    const std3 = { ...STRICT, checkHyphens: false, verifyDnsLength: false };
    for (const taken of ['a', 'z', '0', '9', 'a-b']) {
        expect(read(taken, std3)).toBe(taken);
    }
    for (const other of ['a,b', 'a/b', 'a:b', 'a@b', 'a`b', 'a{b', 'a~b', 'a_b']) {
        expect(['std3', 'disallowed'], other).toContain(read(other, std3));
        expect(read(other, { ...std3, useStd3AsciiRules: false }), other).toBe(other);
    }
    expect(read('b\u00fccher', std3)).toBe('xn--bcher-kva');
});

test('each character of ASCII is held to STD3', () => {
    const std3 = { ...STRICT, checkHyphens: false, verifyDnsLength: false };
    for (let code = 0; code < 128; code++) {
        const character = String.fromCharCode(code);
        // A letter in upper case is mapped first, and the dot is between two labels.
        const written = character.toLowerCase();
        const taken = 'abcdefghijklmnopqrstuvwxyz0123456789-.'.includes(written);
        expect(read(character, std3), String(code)).toBe(taken ? written : 'std3');
    }
});

test('a syllable of Hangul is joined by a consonant after it, whole or in its jamo', () => {
    const whole = toAscii('\uac01');
    for (const written of ['\uac00\u11a8', '\u1100\u1161\u11a8']) {
        expect(toAscii(written)).toBe(whole);
    }
    expect(toAscii('\uac01\u11a8')).toBe(toAscii('\u1100\u1161\u11a8\u11a8'));
});

test('an A-label holds nothing past ASCII, before its last hyphen or after it', () => {
    expect([read('xn--b\u00fc-kva'), read('xn--bcher-kv\u00fc')]).toEqual(['punycode', 'punycode']);
});

test('a word of the tables that says no target is left out', () => {
    expect(Tables.read('mapped 41 421').status(0x41)).toEqual({ kind: 'disallowed' });
    expect(Tables.read('mapped 41 421').status(0x42)).toEqual({ kind: 'disallowed' });
});
