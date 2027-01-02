import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { MOST_DIGITS, Value } from '../src/index.ts';
import { walked } from './walked.ts';
import { quick } from '../../tools/quick.ts';

function value(written: string): Value {
    const read = Value.of(written);
    if (read === undefined) {
        throw new Error(`${written} is no value`);
    }
    return read;
}

test('a value is quoted or has no quote, comma or space', () => {
    expect(value('"a, b"').asQuoted()).toBe('a, b');
    expect(value('""').asQuoted()).toBe('');
    expect(value('VOD').asEnumerated()).toBe('VOD');
    for (const refused of [
        '',
        '"',
        '"a',
        'a"',
        '"a"b"',
        'a,b',
        'a b',
        'a\tb',
        '"a\nb"',
        '"a\rb"',
        'a\r',
        'a\n',
    ]) {
        expect(Value.of(refused), JSON.stringify(refused)).toBeUndefined();
    }
});

test('a value is written as it was', () => {
    expect(value('"x"').written()).toBe('"x"');
    expect(value('x').written()).toBe('x');
    expect(value('"x"').text).toBe('x');
    expect(value('"x"').isQuoted).toBe(true);
    expect(value('x').isQuoted).toBe(false);
});

test('a quoted value is no other type', () => {
    const quoted = value('"12"');
    expect(quoted.asEnumerated()).toBeUndefined();
    expect(quoted.asInteger()).toBeUndefined();
    expect(quoted.asHex()).toBeUndefined();
    expect(quoted.asHexBytes()).toBeUndefined();
    expect(quoted.asFloat()).toBeUndefined();
    expect(quoted.asSignedFloat()).toBeUndefined();
    expect(quoted.asResolution()).toBeUndefined();
    expect(value('"0x12"').asHex()).toBeUndefined();
    expect(value('"-1"').asSignedFloat()).toBeUndefined();
    expect(value('"1x2"').asResolution()).toBeUndefined();
    expect(value('12').asQuoted()).toBeUndefined();
    expect(value('12').asList()).toBeUndefined();
});

test('an integer is up to twenty digits within sixty-four bits', () => {
    expect(MOST_DIGITS).toBe(20);
    expect(value('0').asInteger()).toBe(0n);
    expect(value('007').asInteger()).toBe(7n);
    expect(value('18446744073709551615').asInteger()).toBe(2n ** 64n - 1n);
    expect(value('00000000000000000009').asInteger()).toBe(9n);
    expect(value('18446744073709551616').asInteger()).toBeUndefined();
    expect(value('000000000000000000001').asInteger()).toBeUndefined();
    expect(value('+1').asInteger()).toBeUndefined();
    expect(value('1.0').asInteger()).toBeUndefined();
    expect(value('1a').asInteger()).toBeUndefined();
    expect(value('a1').asInteger()).toBeUndefined();
});

test('a hexadecimal sequence is read in either case', () => {
    expect(value('0x1A2b').asHex()).toBe('1A2b');
    expect(value('0X00').asHex()).toBe('00');
    expect(value('0xfF09').asHex()).toBe('fF09');
    expect(value('0x').asHex()).toBeUndefined();
    expect(value('1A').asHex()).toBeUndefined();
    expect(value('10x1').asHex()).toBeUndefined();
    expect(value('0x1G').asHex()).toBeUndefined();
    expect(value('0xG1').asHex()).toBeUndefined();
    expect(value('0x1A2b').asHexBytes()).toEqual(new Uint8Array([0x1a, 0x2b]));
    expect(value('0xabc').asHexBytes()).toEqual(new Uint8Array([0x0a, 0xbc]));
    expect(value('0xF').asHexBytes()).toEqual(new Uint8Array([0x0f]));
    expect(value('x').asHexBytes()).toBeUndefined();
});

test('a float is digits with at most one point', () => {
    expect(value('6.006').asFloat()).toBe(6.006);
    expect(value('6').asFloat()).toBe(6);
    expect(value('6.').asFloat()).toBe(6);
    expect(value('.5').asFloat()).toBe(0.5);
    expect(value('.25').asFloat()).toBe(0.25);
    for (const refused of ['.', '1.2.3', '-1', '1e3', '1_0', 'a', '1a', 'a1', '..5']) {
        expect(value(refused).asFloat(), refused).toBeUndefined();
    }
    expect(value('-2.5').asSignedFloat()).toBe(-2.5);
    expect(value('2.5').asSignedFloat()).toBe(2.5);
    expect(value('--1').asSignedFloat()).toBeUndefined();
    expect(value('-').asSignedFloat()).toBeUndefined();
    expect(value('1-').asSignedFloat()).toBeUndefined();
});

test('a resolution is two integers parted by a small x', () => {
    expect(value('416x234').asResolution()).toEqual([416n, 234n]);
    for (const refused of ['416X234', '416x', 'x234', '416x234x1', '4.1x2', '416', '4x2.1']) {
        expect(value(refused).asResolution(), refused).toBeUndefined();
    }
});

test('no walk of the properties of a value reaches what it says', () => {
    const secret = value('"https://a.example/k?token=hush"');
    expect(walked(secret)).not.toContain('hush');
    expect(secret.text).toBe('https://a.example/k?token=hush');
});

test('a list is the items of a quoted string', () => {
    expect(value('"public.accessibility.describes-video,public.easy-to-read"').asList()).toEqual([
        'public.accessibility.describes-video',
        'public.easy-to-read',
    ]);
});

test('a value never shows what it says', () => {
    const secret = value('"https://a.example/k?token=hushé"');
    expect(inspect(secret)).toBe('Value { quoted: true, length: 32 }');
    expect(JSON.stringify(secret)).toBe('{"quoted":true,"length":32}');
    expect(JSON.stringify(value('VOD'))).toBe('{"quoted":false,"length":3}');
});

test('a value of ten million characters is read without running out of stack', () => {
    const text = '\u4e00'.repeat(quick(10_000_000, 100_000));
    // Held to its length and to what is beside the run, so that a failure prints neither text.
    const read = Value.of(text)?.text;
    expect(read).toHaveLength(text.length);
    expect(read?.replaceAll('\u4e00', '')).toBe('');
    expect(Value.of(`${text} `)).toBeUndefined();
});
