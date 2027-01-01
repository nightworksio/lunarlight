// Where a range's numbers, a target's characters and a list's suffixes are read to, each side of
// each bound.
import { expect, test } from 'vitest';

import { ByteRangeError, ByteRanges, NameError, Target, TargetError } from '../src/index.ts';
import { Suffixes } from '../src/suffixes.ts';

test('a byte is read up to 64 bits, whatever zeros stand before it', () => {
    const read = (field: string): string => ByteRanges.read(field).toString();
    expect(read(`bytes=${'0'.repeat(30)}18446744073709551615-`)).toBe(
        'bytes=18446744073709551615-',
    );
    expect(read('bytes=000-010')).toBe('bytes=0-10');
    for (const past of ['18446744073709551616', '184467440737095516150', '9'.repeat(5000)]) {
        expect(() => read(`bytes=${past}-`)).toThrow(new ByteRangeError('number', 6));
    }
});

test('a character is taken by the part of a target it stands in', () => {
    const fault = (raw: string, query: 'strict' | 'as_written' = 'strict'): number | undefined => {
        try {
            Target.read(raw, 100, query);
            return undefined;
        } catch (error) {
            expect((error as TargetError).kind).toBe('character');
            return (error as TargetError).at;
        }
    };
    expect([fault('/a[b'), fault('/a[b', 'as_written')]).toEqual([2, 2]);
    expect([fault('/a?b[c'), fault('/a?b[c', 'as_written')]).toEqual([4, undefined]);
    expect([fault('/a?b?c'), fault('/a?[')]).toEqual([undefined, 3]);
    expect([fault('/a?b c'), fault('/a?b c', 'as_written')]).toEqual([4, 4]);
    expect(fault('/a')).toBeUndefined();
});

test('a comment of the list names nothing, with a space after its marks or without', () => {
    const suffixes = new Suffixes();
    for (const line of ['//comment', '// a comment', '  //', 'uk//']) {
        suffixes.add(line);
    }
    expect(suffixes.size).toBe(1);
});

test('a name that starts with a dot is not one label', () => {
    expect(new Suffixes().isPublic('.uk')).toBe(false);
});

test('a name a policy cannot hold is refused by an error of its own name', () => {
    expect(new NameError().name).toBe('NameError');
    expect(String(new NameError())).toMatch(/^NameError: /u);
});
