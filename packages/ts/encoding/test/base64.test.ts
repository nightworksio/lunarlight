import { expect, test } from 'vitest';

import {
    BASE64_ALPHABET,
    BASE64URL_ALPHABET,
    BCRYPT_ALPHABET,
    base64,
    base64Bcrypt,
    base64Unpadded,
    base64url,
    base64urlPadded,
    fromBase64,
    fromBase64Bcrypt,
    fromBase64Into,
    fromBase64Unpadded,
    fromBase64url,
    fromBase64urlInto,
    fromBase64urlPadded,
    fromLenientBase64,
} from '../src/index.ts';
import { ascii } from './ascii.ts';

/** The test vectors of RFC 4648, section 10. */
const RFC4648 = [
    ['', ''],
    ['f', 'Zg=='],
    ['fo', 'Zm8='],
    ['foo', 'Zm9v'],
    ['foob', 'Zm9vYg=='],
    ['fooba', 'Zm9vYmE='],
    ['foobar', 'Zm9vYmFy'],
] as const;

test('each alphabet holds every character of base64 at the place of its value', () => {
    for (const [value, character] of Array.from(BASE64_ALPHABET).entries()) {
        expect(base64Unpadded(Uint8Array.of(value << 2)).charAt(0)).toBe(character);
        expect(fromLenientBase64(`${character}A`)).toEqual(Uint8Array.of(value << 2));
    }
    for (const [value, character] of Array.from(BASE64URL_ALPHABET).entries()) {
        expect(base64url(Uint8Array.of(value << 2)).charAt(0)).toBe(character);
        expect(fromBase64url(`${character}A`)).toEqual(Uint8Array.of(value << 2));
    }
    for (const [value, character] of Array.from(BCRYPT_ALPHABET).entries()) {
        expect(base64Bcrypt(Uint8Array.of(value << 2)).charAt(0)).toBe(character);
        expect(fromBase64Bcrypt(`${character}.`)).toEqual(Uint8Array.of(value << 2));
    }
    expect(new Set(BASE64_ALPHABET).size).toBe(64);
    expect(new Set(BCRYPT_ALPHABET).size).toBe(64);
    expect(BASE64URL_ALPHABET).toBe(BASE64_ALPHABET.replace('+', '-').replace('/', '_'));
});

test('RFC 4648’s examples are written and read in each spelling', () => {
    for (const [text, padded] of RFC4648) {
        const bare = padded.replaceAll('=', '');
        expect(base64(ascii(text))).toBe(padded);
        expect(base64urlPadded(ascii(text))).toBe(padded);
        expect(base64Unpadded(ascii(text))).toBe(bare);
        expect(base64url(ascii(text))).toBe(bare);
        expect(fromBase64(padded)).toEqual(ascii(text));
        expect(fromBase64urlPadded(padded)).toEqual(ascii(text));
        expect(fromBase64Unpadded(bare)).toEqual(ascii(text));
        expect(fromBase64url(bare)).toEqual(ascii(text));
        expect(fromLenientBase64(padded)).toEqual(ascii(text));
        expect(fromLenientBase64(bare)).toEqual(ascii(text));
    }
});

test('the bytes at the ends of each alphabet are written in it', () => {
    const ends = Uint8Array.of(0xfb, 0xff, 0xbf);
    expect(base64(ends)).toBe('+/+/');
    expect(base64Unpadded(ends)).toBe('+/+/');
    expect(base64url(ends)).toBe('-_-_');
    expect(base64urlPadded(ends)).toBe('-_-_');
    expect(base64(Uint8Array.of(0, 0, 0, 255, 255))).toBe('AAAA//8=');
    expect(base64urlPadded(Uint8Array.of(0, 0, 0, 255, 255))).toBe('AAAA__8=');
    expect(base64url(Uint8Array.of(0xfb, 0xff))).toBe('-_8');
    expect(base64Unpadded(Uint8Array.of(0xfb, 0xff))).toBe('+/8');
    expect(base64(Uint8Array.of(0xfb))).toBe('+w==');
    expect(base64urlPadded(Uint8Array.of(0xfb))).toBe('-w==');
});

test('standard base64 is read with its padding, in its one spelling', () => {
    expect(fromBase64('+/8=')).toEqual(Uint8Array.of(0xfb, 0xff));
    for (const wrong of [
        'Zg',
        'Zg=',
        'Zh==',
        'Z===',
        'Zm9=',
        'Zm9v=',
        'Zm9v Zg==',
        ' Zg==',
        'Zg==\n',
        'Zg==Zg==',
        '====',
        '=',
        'Zm-v',
        'Zm_v',
        '-_8=',
        'Zm9vé',
    ]) {
        expect(fromBase64(wrong), wrong).toBeUndefined();
    }
});

test('standard base64 without padding is read without it, in its one spelling', () => {
    expect(fromBase64Unpadded('+/8')).toEqual(Uint8Array.of(0xfb, 0xff));
    for (const wrong of ['Zg==', 'Zg=', 'Zh', 'Z', 'Zm9', 'Zm8=', 'Zm 9v', '-_8', 'Zm9v\n', '=']) {
        expect(fromBase64Unpadded(wrong), wrong).toBeUndefined();
    }
});

test('base64url is read without padding, in its one spelling', () => {
    expect(fromBase64url('-_8')).toEqual(Uint8Array.of(0xfb, 0xff));
    for (const wrong of ['Zg==', 'Zg=', 'Zh', 'Z', 'Zm9', '-_8=', '+/8', 'Zm 9v', ' Zg', 'Zg\n']) {
        expect(fromBase64url(wrong), wrong).toBeUndefined();
    }
});

test('base64url with padding is read with it, in its one spelling', () => {
    expect(fromBase64urlPadded('-_8=')).toEqual(Uint8Array.of(0xfb, 0xff));
    for (const wrong of ['Zg', 'Zg=', 'Zh==', '-_8', '+/8=', 'Zm9v=', 'Zg== ', '-_9=', '====']) {
        expect(fromBase64urlPadded(wrong), wrong).toBeUndefined();
    }
});

test('bcrypt’s base64 is written and read in its own alphabet, in its one spelling', () => {
    expect(base64Bcrypt(ascii('foobar'))).toBe('Xk7tWkDw');
    expect(base64Bcrypt(ascii('fo'))).toBe('Xk6');
    expect(fromBase64Bcrypt('Xk6')).toEqual(ascii('fo'));
    expect(fromBase64Bcrypt('896')).toEqual(Uint8Array.of(0xfb, 0xff));
    for (const wrong of ['Xe==', 'Xf', 'X', '+/8', '-_8', 'Xk 7', 'Xk7t\n']) {
        expect(fromBase64Bcrypt(wrong), wrong).toBeUndefined();
    }
});

test('base64 is read into a buffer of exactly its length and no shorter', () => {
    for (const [text, padded] of RFC4648) {
        const bytes = ascii(text);
        const exact = new Uint8Array(bytes.length);
        expect(fromBase64Into(padded, exact)).toBe(bytes.length);
        expect(exact).toEqual(bytes);
        const roomy = new Uint8Array(bytes.length + 2).fill(0xaa);
        expect(fromBase64urlInto(padded.replaceAll('=', ''), roomy)).toBe(bytes.length);
        expect(roomy).toEqual(Uint8Array.of(...bytes, 0xaa, 0xaa));
    }
    const short = new Uint8Array(2).fill(0xaa);
    expect(fromBase64Into('Zm9v', short)).toBeUndefined();
    expect(fromBase64urlInto('Zm9v', short)).toBeUndefined();
    expect(short).toEqual(Uint8Array.of(0xaa, 0xaa));
    expect(fromBase64Into('Zm9', new Uint8Array(8))).toBeUndefined();
    expect(fromBase64Into('-_8=', new Uint8Array(8))).toBeUndefined();
    expect(fromBase64urlInto('Zg==', new Uint8Array(8))).toBeUndefined();
    expect(fromBase64urlInto('+/8', new Uint8Array(8))).toBeUndefined();
    expect(fromBase64Into('', new Uint8Array())).toBe(0);
});

test('the lenient reader takes padding whole, in part or missing', () => {
    for (const text of ['Zg==', 'Zg=', 'Zg']) {
        expect(fromLenientBase64(text), text).toEqual(ascii('f'));
    }
    for (const text of ['Zm8=', 'Zm8']) {
        expect(fromLenientBase64(text), text).toEqual(ascii('fo'));
    }
    expect(fromLenientBase64('Zm9v')).toEqual(ascii('foo'));
    expect(fromLenientBase64('Zm9vYg')).toEqual(ascii('foob'));
    expect(fromLenientBase64('Zm9vYmE=')).toEqual(ascii('fooba'));
    expect(fromLenientBase64('Zm9vYmFyZm9v')).toEqual(ascii('foobarfoo'));
    expect(fromLenientBase64('')).toEqual(new Uint8Array());
});

test('the lenient reader passes over bits set past the last byte', () => {
    expect(fromLenientBase64('Zh==')).toEqual(ascii('f'));
    expect(fromLenientBase64('Zh=')).toEqual(ascii('f'));
    expect(fromLenientBase64('Zh')).toEqual(ascii('f'));
    expect(fromLenientBase64('Zm9=')).toEqual(ascii('fo'));
    expect(fromLenientBase64('+/9')).toEqual(Uint8Array.of(0xfb, 0xff));
    for (const last of 'ghijklmnopqrstuv') {
        expect(fromLenientBase64(`Z${last}`), last).toEqual(ascii('f'));
        expect(fromBase64(`Z${last}==`) !== undefined, last).toBe(last === 'g');
    }
});

test('the lenient reader refuses everything else a strict one does', () => {
    for (const wrong of [
        '-_8=',
        'Zg_-',
        'Zm9v YmFy',
        'Zm9v\nYmFy',
        ' Zm9v',
        'Zm9v ',
        ' Zg',
        'Zg ',
        'Zg!',
        '!Zg==',
        'Zg==!',
        'Z!g',
        'Zg==Zg==',
        'Zm9v=',
        'Zm9v==',
        'Zm9vZm9v=',
        'Zg===',
        'Zm8==',
        'Zm=8',
        'Z=g=',
        'Z=m9v',
        'Z',
        'Zm9vY',
        'Z===',
        'Z=',
        '=',
        '==',
        '====',
        'Zm9vé',
    ]) {
        expect(fromLenientBase64(wrong), wrong).toBeUndefined();
    }
});
