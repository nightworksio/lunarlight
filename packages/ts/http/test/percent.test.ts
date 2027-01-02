import { expect, test } from 'vitest';
import { utf8 } from '@nightworksio/lunarlight-shared';
import {
    FORM_KEPT,
    UNRESERVED,
    percentDecode,
    percentEncode,
    percentForm,
} from '@nightworksio/lunarlight-encoding';

import { PercentError, formFields, isSegmentValue, percentDecodeText } from '../src/index.ts';

test('the unreserved characters are kept and every other byte escaped in capitals', () => {
    expect(percentEncode(UNRESERVED)).toBe(UNRESERVED);
    expect(percentEncode('a b/c?d#e%f+g')).toBe('a%20b%2Fc%3Fd%23e%25f%2Bg');
    expect(percentEncode('é')).toBe('%C3%A9');
    expect(percentEncode(Uint8Array.of(0x00, 0x7f, 0xff))).toBe('%00%7F%FF');
    expect(percentEncode('')).toBe('');
});

test('a set keeps what it is told to, but never a character past ASCII', () => {
    expect(percentEncode('a/b:c d', '/:')).toBe('a/b:c%20d');
    expect(percentEncode('é', 'é')).toBe('%C3%A9');
    // A character past ASCII in `kept` keeps nothing else either.
    expect(percentEncode('!Sa', 'é')).toBe('%21Sa');
    expect(percentEncode('$&', '$')).toBe('$%26');
    expect(percentEncode('aZ09*-._~ /', '', FORM_KEPT)).toBe('aZ09*-._%7E%20%2F');
    expect(percentEncode('a*~/', '/', FORM_KEPT)).toBe('a*%7E/');
    expect(percentForm('a b+c*~')).toBe('a+b%2Bc*%7E');
    expect([percentForm('  '), percentForm(''), percentForm(Uint8Array.of(0xc3, 0xa9))]).toEqual([
        '++',
        '',
        '%C3%A9',
    ]);
});

test('a set that keeps a percent keeps an escape and escapes a percent that starts none', () => {
    const cases: [string, string][] = [
        ['a%20b', 'a%20b'],
        ['a%2fb%2F', 'a%2fb%2F'],
        ['100%', '100%25'],
        ['%4', '%254'],
        ['%zz', '%25zz'],
        ['%4g', '%254g'],
        ['%%41', '%25%41'],
        ['%2541', '%2541'],
        ['%', '%25'],
        ['', ''],
    ];
    for (const [text, written] of cases) {
        expect(percentEncode(text, '%/:?=&')).toBe(written);
        expect(percentEncode(percentEncode(text, '%'), '%')).toBe(percentEncode(text, '%'));
    }
    expect(percentEncode('https://x.example/a b?q=%C3%A9&r=é', '%/:?=&')).toBe(
        'https://x.example/a%20b?q=%C3%A9&r=%C3%A9',
    );
    expect(percentEncode('a%2Bb+c', '%', FORM_KEPT)).toBe('a%2Bb%2Bc');
    expect(percentEncode('%41')).toBe('%2541');
});

test('the lenient decoder reads an escape in either case and anything else as itself', () => {
    expect([...percentDecode('a%2Fb%2fc')]).toEqual([...new TextEncoder().encode('a/b/c')]);
    expect([...percentDecode('%FF')]).toEqual([0xff]);
    expect([...percentDecode('%%41')]).toEqual([0x25, 0x41]);
    expect([...percentDecode('%4')]).toEqual([0x25, 0x34]);
    expect([
        ...percentDecode(Uint8Array.of(0x25, 0x34, 0x31, 0xff, 0x25, 0x10, 0x19, 0x25)),
    ]).toEqual([0x41, 0xff, 0x25, 0x10, 0x19, 0x25]);
    expect([...percentDecode('%aF%Fa%g0%0g')]).toEqual([
        0xaf,
        0xfa,
        ...new TextEncoder().encode('%g0%0g'),
    ]);
});

test('the strict decoder reads whole text and refuses the rest where it stands', () => {
    expect(percentDecodeText('caf%C3%A9')).toBe('café');
    expect(percentDecodeText('caf%c3%a9%2b')).toBe('café+');
    expect(percentDecodeText('')).toBe('');
    expect(percentDecodeText('﻿a')).toBe('﻿a');
    for (const [text, kind, at] of [
        ['100%', 'escape', 3],
        ['%4g', 'escape', 0],
        ['%g4', 'escape', 0],
        ['%4', 'escape', 0],
        ['%zz%', 'escape', 0],
        ['%41%', 'escape', 3],
        ['%41%4%', 'escape', 3],
        // Where it stands is counted in bytes, as every language counts it.
        ['é%zz', 'escape', 2],
        ['\u{1f600}%', 'escape', 4],
        ['%FF', 'text', 0],
        ['a%C3%28', 'text', 1],
        ['é%ED%A0%80', 'text', 2],
        ['%F4%90%80%80', 'text', 0],
        ['%E0%80%80', 'text', 0],
        ['%F0%80%80%80', 'text', 0],
        ['%F8', 'text', 0],
    ] as const) {
        const refused = (() => {
            try {
                percentDecodeText(text);
            } catch (error) {
                return error;
            }
            throw new Error(`${text} was decoded`);
        })();
        expect(refused).toBeInstanceOf(PercentError);
        expect(refused).toMatchObject({ kind, at });
    }
});

test('an error says where and never what', () => {
    expect(() => percentDecodeText('token=s3cr3t%')).toThrow(
        'a `%` is not followed by two hexadecimal digits, at byte 12',
    );
    expect(() => percentDecodeText('%FF')).toThrow(
        'what the text decodes to is not UTF-8, at byte 0',
    );
});

test('a form is read into its fields in the order they are written, under the names they were sent with', () => {
    expect(formFields('b=2&a=1&b=3')).toEqual([
        ['b', '2'],
        ['a', '1'],
        ['b', '3'],
    ]);
    expect(formFields('a[]=1&a.b=2&a+b=3')).toEqual([
        ['a[]', '1'],
        ['a.b', '2'],
        ['a b', '3'],
    ]);
});

test('a field is a name and what follows its first equals sign, each decoded as its bytes', () => {
    expect(formFields('a=b+c&&d&e=%41%zz%4&=f&g=%ff&h=a=b&i=')).toEqual([
        ['a', 'b c'],
        ['d', ''],
        ['e', 'A%zz%4'],
        ['', 'f'],
        ['g', '\ufffd'],
        ['h', 'a=b'],
        ['i', ''],
    ]);
    expect([formFields(''), formFields('&&')]).toEqual([[], []]);
    expect(formFields('%3D')).toEqual([['=', '']]);
    expect(formFields('a%C3=%C3%A9%2B&\u00e9=\u00e9')).toEqual([
        ['a\ufffd', '\u00e9+'],
        ['\u00e9', '\u00e9'],
    ]);
    // Nothing escaped is read as it is written, half a character as U+FFFD, as its bytes read.
    expect(formFields('a=\ud800&\ud83d\ude00=b&&c&=&d==')).toEqual([
        ['a', '\ufffd'],
        ['\u{1f600}', 'b'],
        ['c', ''],
        ['', ''],
        ['d', '='],
    ]);
    expect(formFields(utf8('a=\ud800&\ud83d\ude00=b&&c&=&d=='))).toEqual(
        formFields('a=\ud800&\ud83d\ude00=b&&c&=&d=='),
    );
    // A body is cut as it is written, so half a character the other half follows encoded is whole.
    expect(formFields(Uint8Array.of(0x61, 0x3d, 0xc3, 0x25, 0x41, 0x39))).toEqual([
        ['a', '\u00e9'],
    ]);
});

test('a long text is refused where it goes wrong, and a long form read, in little memory', () => {
    const before = process.memoryUsage().heapUsed;
    expect(() => percentDecodeText(`${'a'.repeat(1_000_000)}%41%FF`)).toThrow(
        expect.objectContaining({ kind: 'text', at: 1_000_003 }),
    );
    const fields = formFields(`a=${'%41'.repeat(1_000_000)}&b+c=d+e&&f`);
    expect(fields.map(([name, value]) => [name, value.length])).toEqual([
        ['a', 1_000_000],
        ['b c', 3],
        ['f', 0],
    ]);
    expect(fields[1]).toEqual(['b c', 'd e']);
    // Holding a pair or a string for each byte took some hundred bytes a byte.
    expect(process.memoryUsage().heapUsed - before).toBeLessThan(64_000_000);
});

test('a whole path segment is anything but empty, one dot or two', () => {
    expect(['', '.', '..'].map(isSegmentValue)).toEqual([false, false, false]);
    expect(['...', '.a', 'a/b', '%2E%2E'].map(isSegmentValue)).toEqual([true, true, true, true]);
});

test('a `%` kept is not kept, and nothing is kept in its place', () => {
    expect(percentEncode(' !', '%')).toBe('%20%21');
    expect(new PercentError('text', 0).name).toBe('PercentError');
});

test('a form is cut at each `&`, an empty field and a trailing one read past', () => {
    expect(formFields('a=1&&b&')).toEqual([
        ['a', '1'],
        ['b', ''],
    ]);
    expect(formFields('')).toEqual([]);
    expect(formFields('\ud800=\udc00x')).toEqual([['�', '�x']]);
});
