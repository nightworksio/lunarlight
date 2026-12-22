import { expect, test } from 'vitest';

import {
    FORM_KEPT,
    UNRESERVED,
    percentDecode,
    percentEncode,
    percentEscape,
    percentForm,
    unescaped,
} from '../src/index.ts';
import { ascii } from './ascii.ts';

test('the unreserved characters are kept and every other byte escaped in capitals', () => {
    expect(percentEncode(UNRESERVED)).toBe(UNRESERVED);
    expect(percentEncode('a b/c?d#e%f+g')).toBe('a%20b%2Fc%3Fd%23e%25f%2Bg');
    expect(percentEncode('é')).toBe('%C3%A9');
    expect(percentEncode('\u{d800}')).toBe('%EF%BF%BD');
    expect(percentEncode(Uint8Array.of(0x00, 0x7f, 0xff))).toBe('%00%7F%FF');
    expect(percentEncode('')).toBe('');
    expect(percentEncode(new Uint8Array())).toBe('');
});

test('each set keeps its sixty-six characters and no other byte', () => {
    for (let byte = 0; byte < 256; byte += 1) {
        const character = String.fromCodePoint(byte);
        const escaped = percentEscape(byte);
        const written = Uint8Array.of(byte);
        const unreserved = /^[A-Za-z0-9._~-]$/.test(character);
        const form = /^[A-Za-z0-9._*-]$/.test(character);
        expect(percentEncode(written), escaped).toBe(unreserved ? character : escaped);
        expect(percentEncode(written, '', FORM_KEPT), escaped).toBe(form ? character : escaped);
    }
});

test('a set keeps what it is told to, but never a character past ASCII', () => {
    expect(percentEncode('a/b:c d', '/:')).toBe('a/b:c%20d');
    expect(percentEncode('é', 'é')).toBe('%C3%A9');
    // A character past ASCII in `kept` keeps nothing else either.
    expect(percentEncode('!Sa', 'é')).toBe('%21Sa');
    expect(percentEncode('$&', '$')).toBe('$%26');
    expect(percentEncode('\0\x7f\u{80}', '\0\x7f\u{80}')).toBe('\0\x7f%C2%80');
    expect(percentEncode('aZ09*-._~ /', '', FORM_KEPT)).toBe('aZ09*-._%7E%20%2F');
    expect(percentEncode('a*~/', '/', FORM_KEPT)).toBe('a*%7E/');
    expect(percentEncode('a/a', 'a//a')).toBe('a/a');
});

test('a set that keeps a percent keeps an escape and escapes a percent that starts none', () => {
    const cases: [string, string][] = [
        ['a%20b', 'a%20b'],
        ['a%2fb%2F', 'a%2fb%2F'],
        ['100%', '100%25'],
        ['%4', '%254'],
        ['%zz', '%25zz'],
        ['%4g', '%254g'],
        ['%g4', '%25g4'],
        ['%%41', '%25%41'],
        ['%41%4', '%41%254'],
        ['%4%41', '%254%41'],
        ['%2541', '%2541'],
        ['%', '%25'],
        ['', ''],
    ];
    for (const [text, written] of cases) {
        expect(percentEncode(text, '%/:?=&'), text).toBe(written);
        expect(percentEncode(percentEncode(text, '%'), '%')).toBe(percentEncode(text, '%'));
    }
    expect(percentEncode('https://x.example/a b?q=%C3%A9&r=é', '%/:?=&')).toBe(
        'https://x.example/a%20b?q=%C3%A9&r=%C3%A9',
    );
    expect(percentEncode('a%2Bb+c', '%', FORM_KEPT)).toBe('a%2Bb%2Bc');
    expect(percentEncode('%41')).toBe('%2541');
    expect(percentEncode(' !', '%')).toBe('%20%21');
});

test('a form writes a space as a plus and a plus escaped', () => {
    expect(percentForm('a b+c*~')).toBe('a+b%2Bc*%7E');
    expect(percentForm('  ')).toBe('++');
    expect(percentForm('')).toBe('');
    expect(percentForm('%20')).toBe('%2520');
    expect(percentForm(Uint8Array.of(0xc3, 0xa9))).toBe('%C3%A9');
});

test('the decoder reads an escape in either case and anything else as itself', () => {
    expect([...percentDecode('a%2Fb%2fc')]).toEqual([...ascii('a/b/c')]);
    expect([...percentDecode('%FF')]).toEqual([0xff]);
    expect([...percentDecode('%%41')]).toEqual([...ascii('%A')]);
    expect([...percentDecode('%4')]).toEqual([...ascii('%4')]);
    expect([...percentDecode('%4%41%')]).toEqual([...ascii('%4A%')]);
    expect([...percentDecode('a41')]).toEqual([...ascii('a41')]);
    expect([...percentDecode('a+b')]).toEqual([...ascii('a+b')]);
    expect([...percentDecode('%2541')]).toEqual([...ascii('%41')]);
    expect([...percentDecode('')]).toEqual([]);
    expect([...percentDecode('é')]).toEqual([0xc3, 0xa9]);
    expect([
        ...percentDecode(Uint8Array.of(0x25, 0x34, 0x31, 0xff, 0x25, 0x10, 0x19, 0x25)),
    ]).toEqual([0x41, 0xff, 0x25, 0x10, 0x19, 0x25]);
    expect([...percentDecode('%aF%Fa%g0%0g')]).toEqual([0xaf, 0xfa, ...ascii('%g0%0g')]);
});

test('every byte escaped is written in capitals and read back as itself', () => {
    for (let byte = 0; byte < 256; byte += 1) {
        const escaped = percentEscape(byte);
        expect(escaped).toBe(`%${byte.toString(16).toUpperCase().padStart(2, '0')}`);
        expect(unescaped(ascii(escaped), 0)).toBe(byte);
        expect(unescaped(ascii(escaped.toLowerCase()), 0)).toBe(byte);
        expect([...percentDecode(escaped)]).toEqual([byte]);
    }
});

test('an escape is read where a percent and two digits stand, and nowhere else', () => {
    expect(unescaped(ascii('ab%41'), 2)).toBe(0x41);
    expect(unescaped(ascii('%c3%A9'), 3)).toBe(0xa9);
    for (const [text, at] of [
        ['', 0],
        ['%', 0],
        ['%4', 0],
        ['%4g', 0],
        ['%g4', 0],
        ['A41', 0],
        ['a%41', 0],
        ['%41', 1],
        ['%41', 3],
        ['441', 0],
    ] as const) {
        expect(unescaped(ascii(text), at), `${text} at ${at}`).toBeUndefined();
    }
    expect(unescaped(Uint8Array.of(0x25, 0xc3, 0xa9), 0)).toBeUndefined();
});
