import { expect, test } from 'vitest';

import {
    FORM_KEPT,
    PercentError,
    UNRESERVED,
    percentDecode,
    percentDecodeText,
    percentEncode,
    percentForm,
} from '../src/index.ts';

test('the unreserved characters are kept and every other byte escaped in capitals', () => {
    expect(percentEncode(UNRESERVED)).toBe(UNRESERVED);
    expect(percentEncode('a b/c?d#e%f+g')).toBe('a%20b%2Fc%3Fd%23e%25f%2Bg');
    expect(percentEncode('é')).toBe('%C3%A9');
    expect(percentEncode(Uint8Array.of(0x00, 0x7f, 0xff))).toBe('%00%7F%FF');
    expect(percentEncode('')).toBe('');
});

test('a set keeps what it is told to, but never a percent or a character past ASCII', () => {
    expect(percentEncode('a/b:c d', '/:')).toBe('a/b:c%20d');
    expect(percentEncode('100%', '%')).toBe('100%25');
    expect(percentEncode('é', 'é')).toBe('%C3%A9');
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
    expect(percentDecodeText('﻿a')).toBe('﻿a');
    for (const [text, kind, at] of [
        ['100%', 'escape', 3],
        ['%4g', 'escape', 0],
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
