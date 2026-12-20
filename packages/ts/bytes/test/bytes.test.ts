import { expect, test, vi } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import {
    BASE64_ALPHABET,
    BASE64URL_ALPHABET,
    base64,
    byBytes,
    byUnits,
    bytewise,
    counted,
    counts,
    debugQuoted,
    decoderOf,
    first,
    holdsControl,
    fromBase64,
    fromHex,
    isLowerHex,
    fromLenientBase64,
    halves,
    hex,
    isControl,
    isDigit,
    joined,
    JSON_DEPTH,
    jsonObject,
    jsonTree,
    least,
    LEAST_I64,
    Limits,
    longerThan,
    lossy,
    lower,
    MOST_I64,
    MOST_U64,
    numbered,
    Numbers,
    upper,
    upperHex,
    same,
    sameAscii,
    Sha256,
    sha256,
    textOf,
    turned32,
    turned64,
    utf8,
    validUpTo,
    wellFormed,
    wholeWithin,
    widthOf,
} from '../src/index.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

/** The character at `point`, written so that no source file holds one nobody sees. */
const at = (point: number): string => String.fromCodePoint(point);

test('the cases that run inside workerd are answered here', async () => {
    expect(await failures(cases(), answer)).toEqual([]);
});

test('a text is its bytes of UTF-8, with a replacement for half a character', () => {
    expect(utf8('')).toEqual(new Uint8Array());
    expect(utf8(`a${at(0xe9)}${at(0x20ac)}${at(0x1f600)}`)).toEqual(
        Uint8Array.of(0x61, 0xc3, 0xa9, 0xe2, 0x82, 0xac, 0xf0, 0x9f, 0x98, 0x80),
    );
    expect(utf8('\ud800a')).toEqual(Uint8Array.of(0xef, 0xbf, 0xbd, 0x61));
    expect(utf8(at(0xfeff))).toEqual(Uint8Array.of(0xef, 0xbb, 0xbf));
    // Memory of its own, which WebCrypto takes.
    expect(utf8('a').buffer).toBeInstanceOf(ArrayBuffer);
});

test('a text is longer than a bound by its bytes of UTF-8', () => {
    expect([
        longerThan('', 0),
        longerThan('a', 0),
        longerThan('ab', 2),
        longerThan('abc', 2),
    ]).toEqual([false, true, false, true]);
    // Fewer code units than the bound, and more bytes.
    expect([longerThan(at(0xe9), 1), longerThan(at(0xe9), 2), longerThan('\ud800', 2)]).toEqual([
        true,
        false,
        true,
    ]);
    expect(longerThan(at(0x1f600), 3)).toBe(true);
});

test('a text is held to its bound before more than the bound of it is encoded', () => {
    const encode = vi.spyOn(TextEncoder.prototype, 'encode');
    try {
        expect(longerThan('a'.repeat(1000), 3)).toBe(true);
        expect(encode).toHaveBeenLastCalledWith('aaaa');
    } finally {
        encode.mockRestore();
    }
});

test('a character takes as many bytes of UTF-8 as its code point needs, at each edge', () => {
    for (const character of [
        '\u0000',
        '\u007f',
        '\u0080',
        '\u07ff',
        '\u0800',
        '\uffff',
        '\u{10000}',
        '\u{10ffff}',
    ]) {
        expect(widthOf(character.codePointAt(0) ?? 0)).toBe(utf8(character).length);
    }
    expect(widthOf(0xd800)).toBe(utf8('\ud800').length);
});

test('a text is cut after its first characters, and read with a replacement for half a character', () => {
    expect([first('abc', 0), first('abc', 2), first('abc', 9), first('', 1)]).toEqual([
        '',
        'ab',
        'abc',
        '',
    ]);
    expect(first(`${at(0x1f600)}${at(0x1f600)}b`, 1)).toBe(at(0x1f600));
    expect(first(`a${at(0x1f600)}`, 2)).toBe(`a${at(0x1f600)}`);
    expect(wellFormed(`a\ud800${at(0x1f600)}\udc00`)).toBe(`a\ufffd${at(0x1f600)}\ufffd`);
});

test('bytes are read strictly or with replacements, and a mark in front is kept', () => {
    expect(textOf(utf8(at(0xe9)))).toBe(at(0xe9));
    expect(textOf(new Uint8Array())).toBe('');
    expect(textOf(Uint8Array.of(0xff))).toBeUndefined();
    expect(textOf(Uint8Array.of(0x61, 0xc3))).toBeUndefined();
    expect(textOf(Uint8Array.of(0xed, 0xa0, 0x80))).toBeUndefined();
    expect(textOf(Uint8Array.of(0xef, 0xbb, 0xbf, 0x61))).toBe(`${at(0xfeff)}a`);
    expect(lossy(Uint8Array.of(0x61, 0xff))).toBe(`a${at(0xfffd)}`);
    expect(lossy(Uint8Array.of(0xef, 0xbb, 0xbf, 0x61))).toBe(`${at(0xfeff)}a`);
    expect(lossy(Uint8Array.of(0x61, 0xc3))).toBe(`a${at(0xfffd)}`);
    // The decoders keep nothing of one call for the next.
    expect(lossy(Uint8Array.of(0xa9))).toBe(at(0xfffd));
    expect(textOf(Uint8Array.of(0xa9))).toBeUndefined();
    expect(textOf(Uint8Array.of(0x61))).toBe('a');
});

test('the bytes that are UTF-8 are counted to the first piece that is none', () => {
    const cases: readonly (readonly [readonly number[], number])[] = [
        [[], 0],
        [[0x61, 0x62, 0x63], 3],
        [[0xc3, 0xa9, 0xef, 0xbf, 0xbd], 5],
        [[0xef, 0xbf, 0x61], 0],
        [[0x61, 0xef, 0xbf], 1],
        [[0xc3, 0xa9, 0xc3, 0xc3, 0xa9], 2],
        [[0x61, 0x62, 0xff, 0xc3, 0xa9], 2],
        [[0xf0, 0x9f, 0x98], 0],
        [[0xed, 0xa0, 0x80], 0],
    ];
    for (const [bytes, valid] of cases) {
        expect(validUpTo(Uint8Array.from(bytes)), String(bytes)).toBe(valid);
    }
});

test('runs of bytes are joined in their order', () => {
    expect(joined([])).toEqual(new Uint8Array());
    expect(joined([utf8('ab'), new Uint8Array(), utf8('c')])).toEqual(utf8('abc'));
    const part = Uint8Array.of(1, 2, 3, 4).subarray(1, 3);
    expect(joined([part, part])).toEqual(Uint8Array.of(2, 3, 2, 3));
    const one = utf8('a');
    expect(joined([one])).not.toBe(one);
});

test('bytes are the same where each is, and as many', () => {
    expect(same(utf8('ab'), utf8('ab'))).toBe(true);
    expect(same(utf8('ab'), utf8('ac'))).toBe(false);
    expect(same(utf8('ab'), utf8('a'))).toBe(false);
    expect(same(utf8('a'), utf8('ab'))).toBe(false);
    expect(same(new Uint8Array(), new Uint8Array())).toBe(true);
});

test('bytes are ordered by the first that differs, and a shorter before a longer it begins', () => {
    expect(bytewise(utf8('ab'), utf8('ac'))).toBeLessThan(0);
    expect(bytewise(utf8('ac'), utf8('ab'))).toBeGreaterThan(0);
    expect(bytewise(utf8('ab'), utf8('ab'))).toBe(0);
    expect(bytewise(utf8('a'), utf8('ab'))).toBeLessThan(0);
    expect(bytewise(utf8('ab'), utf8('a'))).toBeGreaterThan(0);
    expect(bytewise(Uint8Array.of(0), new Uint8Array())).toBeGreaterThan(0);
    expect(bytewise(new Uint8Array(), new Uint8Array())).toBe(0);
    expect(bytewise(Uint8Array.of(0x7f), Uint8Array.of(0x80))).toBeLessThan(0);
});

test('texts are ordered by their bytes of UTF-8, a character past U+FFFF after U+FFFF', () => {
    const texts = ['\u{10000}', '\uffff', '\ue000', '\ud7ff', 'z', 'za', 'é', '', 'a'];
    const ordered = ['', 'a', 'z', 'za', 'é', '\ud7ff', '\ue000', '\uffff', '\u{10000}'];
    expect(texts.sort(byBytes)).toEqual(ordered);
    for (const [at, one] of ordered.entries()) {
        for (const [where, other] of ordered.entries()) {
            expect(Math.sign(byBytes(one, other)), `${one} ${other}`).toBe(Math.sign(at - where));
            expect(Math.sign(byBytes(one, other))).toBe(
                Math.sign(bytewise(utf8(one), utf8(other))),
            );
        }
    }
    expect(byBytes('a', 'a')).toBe(0);
    expect(byBytes('\ud800\udc00', '\ue000')).toBeGreaterThan(0);
    expect(byBytes('\udbff\udfff', '\ud800\udc00')).toBeGreaterThan(0);
});

test('texts are ordered by their units of UTF-16, a character past U+FFFF before U+E000', () => {
    const texts = ['\u{10000}', '\uffff', '\ue000', '\ud7ff', 'z', 'za', 'é', '', 'a'];
    const ordered = ['', 'a', 'z', 'za', 'é', '\ud7ff', '\u{10000}', '\ue000', '\uffff'];
    expect(texts.sort(byUnits)).toEqual(ordered);
    for (const [at, one] of ordered.entries()) {
        for (const [where, other] of ordered.entries()) {
            expect(byUnits(one, other), `${one} ${other}`).toBe(Math.sign(at - where));
        }
    }
});

test('each alphabet holds every character of Base64 at the place of its value', () => {
    for (const [value, character] of Array.from(BASE64_ALPHABET).entries()) {
        expect(base64(Uint8Array.of(value << 2), false).charAt(0)).toBe(character);
        expect(fromLenientBase64(`${character}A`)).toEqual(Uint8Array.of(value << 2));
    }
    expect(new Set(BASE64_ALPHABET).size).toBe(64);
    expect(BASE64URL_ALPHABET).toBe(BASE64_ALPHABET.replace('+', '-').replace('/', '_'));
});

test('Base64 is written as every encoder writes it, and read back only as it is written', () => {
    for (const [text, encoded] of [
        ['', ''],
        ['f', 'Zg=='],
        ['fo', 'Zm8='],
        ['foo', 'Zm9v'],
        ['foob', 'Zm9vYg=='],
        ['fooba', 'Zm9vYmE='],
        [`${at(0xff)}${at(0xfe)}?>`, 'w7/Dvj8+'],
    ] as const) {
        expect(base64(utf8(text))).toBe(encoded);
        expect(base64(utf8(text), false)).toBe(encoded.replaceAll('=', ''));
        expect(fromBase64(encoded)).toEqual(utf8(text));
        expect(fromLenientBase64(encoded)).toEqual(utf8(text));
    }
    expect(base64(Uint8Array.of(0xfb, 0xff, 0xbf))).toBe('+/+/');
    expect(base64(Uint8Array.of(0, 0, 0, 255, 255))).toBe('AAAA//8=');
    for (const wrong of [
        'Zg',
        'Zh==',
        'Zg=',
        'Z===',
        'Zm9v Zg==',
        ' Zg=',
        'Zg==Zg==',
        '====',
        'Zm-v',
        'Zm_v',
        'Zm9=',
    ]) {
        expect(fromBase64(wrong), wrong).toBeUndefined();
    }
});

test('Base64 is read leniently where a secret may be hidden in it', () => {
    expect(fromLenientBase64('Zh')).toEqual(utf8('f'));
    expect(fromLenientBase64('Zg==')).toEqual(utf8('f'));
    expect(fromLenientBase64('Zg=')).toEqual(utf8('f'));
    expect(fromLenientBase64('Z')).toEqual(new Uint8Array());
    expect(fromLenientBase64('Zm9vY')).toEqual(utf8('foo'));
    expect(fromLenientBase64('Z!g')).toEqual(utf8('f'));
    expect(fromLenientBase64('')).toEqual(new Uint8Array());
    expect(fromLenientBase64('Zm9vYg')).toEqual(utf8('foob'));
    // What is no Base64 counts for nothing, where it stands and how long the text is.
    expect(fromLenientBase64('Zm 9v')).toEqual(utf8('foo'));
    expect(fromLenientBase64('Z=m9v')).toEqual(utf8('foo'));
});

test('lower case is that of ASCII alone', () => {
    expect(lower('AZ az@[`{')).toBe('az az@[`{');
    expect(lower(`${at(0x212a)}EY ${at(0xc9)}`)).toBe(`${at(0x212a)}ey ${at(0xc9)}`);
    expect(lower('')).toBe('');
    expect(upper('AZ az@[`{')).toBe('AZ AZ@[`{');
    expect(upper(`${at(0x131)}k ${at(0xe9)}`)).toBe(`${at(0x131)}K ${at(0xe9)}`);
    expect(upper('')).toBe('');
    expect(sameAscii('X-Key', 'x-KEY')).toBe(true);
    expect(sameAscii(`${at(0x212a)}ey`, 'key')).toBe(false);
    expect(sameAscii('key', 'keys')).toBe(false);
});

test('a text is quoted as Rust quotes a string with `{:?}`', () => {
    expect(debugQuoted('')).toBe('""');
    expect(debugQuoted(`mt940 ${at(0xe9)}${at(0x1f600)}`)).toBe(
        `"mt940 ${at(0xe9)}${at(0x1f600)}"`,
    );
    expect(debugQuoted('a"\\\t\n\r\0\x01\x7f')).toBe(String.raw`"a\"\\\t\n\r\0\u{1}\u{7f}"`);
    // What shows as nothing or moves the text: a combining mark, spaces other than U+0020, a
    // zero-width space, a private character, a separator of lines and a byte order mark.
    expect(
        debugQuoted(
            `${at(0x301)}x${at(0x301)} ${at(0xa0)}${at(0x200b)}${at(0xe000)}${at(0x2028)}${at(0xfeff)}`,
        ),
    ).toBe(String.raw`"\u{301}x\u{301} \u{a0}\u{200b}\u{e000}\u{2028}\u{feff}"`);
    expect(debugQuoted(`${at(0x85)}${at(0x10ffff)}`)).toBe(String.raw`"\u{85}\u{10ffff}"`);
    // Half a character is what a lossy reading of its bytes makes of it.
    expect(debugQuoted('\ud800a\udc00')).toBe(`"${at(0xfffd)}a${at(0xfffd)}"`);
});

test('the digest is SHA-256 across the edges of a block', () => {
    const digest = (bytes: Uint8Array) => hex(sha256(bytes));
    expect(digest(utf8(''))).toBe(
        'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    );
    expect(digest(utf8('abc'))).toBe(
        'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
    );
    expect(digest(utf8('abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq'))).toBe(
        '248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1',
    );
    expect(digest(utf8('a'.repeat(55)))).toBe(
        '9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318',
    );
    expect(digest(utf8('a'.repeat(64)))).toBe(
        'ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb',
    );
    expect(digest(new Uint8Array(1_000_000).fill(0x61))).toBe(
        'cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0',
    );
    expect(sha256(utf8('abc'))).toHaveLength(32);
});

test('JSON is read as serde_json reads it', () => {
    expect(jsonTree('{"a":[1,{}],"a":"b","__proto__":null}')).toEqual([
        { a: 'b', ['__proto__']: null },
    ]);
    expect(jsonTree(' null ')).toEqual([null]);
    expect(jsonTree(utf8('"\\ud83d\\ude00"'))).toEqual([at(0x1f600)]);
    // Half a character escaped, in a string or a name, and a number past the largest, are refused.
    for (const refused of [
        '"\\ud800"',
        '{"\\udc00":1}',
        '"\\ude00\\ud83d"',
        '1e400',
        '[-1e309]',
        `1${'0'.repeat(400)}`,
    ]) {
        expect(jsonTree(refused), refused).toBeUndefined();
    }
    // Half a character the text holds as itself is read as its UTF-8 reads it, as U+FFFD.
    expect(jsonTree('"\ud800a"')).toEqual(['\ufffda']);
    expect(jsonTree(Uint8Array.of(0x22, 0xff, 0x22))).toBeUndefined();
    expect([jsonTree(''), jsonTree('{'), jsonTree('\ufeff1')]).toEqual([
        undefined,
        undefined,
        undefined,
    ]);
    // As deep as is read, and a level deeper; a bracket in a string is no level.
    const nested = (depth: number) => `${'['.repeat(depth)}"[{\\"\\\\"${']'.repeat(depth)}`;
    expect(JSON_DEPTH).toBe(127);
    expect(jsonTree(nested(127))).toBeDefined();
    expect(jsonTree(nested(128))).toBeUndefined();
    expect(jsonTree(`{"a":${'{"a":'.repeat(126)}1${'}'.repeat(126)}}`)).toBeDefined();
    expect(jsonTree(`{"a":${'{"a":'.repeat(127)}1${'}'.repeat(127)}}`)).toBeUndefined();
    expect([jsonObject('{"a":1}'), jsonObject('[]'), jsonObject('null'), jsonObject('1x')]).toEqual(
        [{ a: 1 }, undefined, undefined, undefined],
    );
});

test('a digest taken as its bytes come is that of them all, and may be asked for at any point', () => {
    const bytes = Uint8Array.from({ length: 300 }, (_, at) => (at * 7) % 256);
    for (const cuts of [
        [],
        [0],
        [1],
        [63],
        [64],
        [65],
        [3, 70, 71, 200],
        [55, 56, 120, 128, 129],
    ]) {
        const hash = new Sha256();
        let from = 0;
        for (const cut of [...cuts, bytes.length]) {
            hash.update(bytes.subarray(from, cut));
            expect(hex(hash.digest()), String(cut)).toBe(hex(sha256(bytes.subarray(0, cut))));
            from = cut;
        }
        // Asking leaves it as it was.
        expect(hex(hash.digest())).toBe(hex(sha256(bytes)));
    }
    // A view into a larger buffer is read from where it starts.
    const inside = new Uint8Array(200).fill(0x61).subarray(5, 133);
    expect(hex(new Sha256().update(inside).digest())).toBe(
        hex(sha256(new Uint8Array(128).fill(0x61))),
    );
});

test('a number is written in hexadecimal with capitals, as wide as it is asked at least', () => {
    expect(upperHex(0x0a, 2)).toBe('0A');
    expect(upperHex(0xff, 4)).toBe('00FF');
    expect(upperHex(0xabc, 2)).toBe('ABC');
    expect(upperHex(0, 1)).toBe('0');
});

test('bytes are written in lower-case hexadecimal, two digits to a byte', () => {
    expect(hex(Uint8Array.of(0, 0x0f, 0xa0, 0xff))).toBe('000fa0ff');
    expect(hex(new Uint8Array())).toBe('');
});

test('hexadecimal is read back in either case, two digits to a byte, as base16ct reads it', () => {
    expect(fromHex('000fa0ff')).toEqual(Uint8Array.of(0, 0x0f, 0xa0, 0xff));
    expect(fromHex('09AFaf')).toEqual(Uint8Array.of(0x09, 0xaf, 0xaf));
    expect(fromHex('aB0f')).toEqual(Uint8Array.of(0xab, 0x0f));
    expect(fromHex('')).toEqual(new Uint8Array());
});

test('hexadecimal with an odd digit or any other character is no bytes', () => {
    for (const text of [
        'abc',
        '0',
        'gg',
        '0g',
        'g0',
        '0x00',
        ' 00',
        '00 ',
        '00\n',
        '0-0',
        '０a',
        'zz',
    ]) {
        expect(fromHex(text), text).toBeUndefined();
    }
});

test('lower hexadecimal is its sixteen digits alone', () => {
    expect(isLowerHex('0123456789abcdef')).toBe(true);
    expect(isLowerHex('')).toBe(true);
    for (const text of ['A', 'g', '-', '0x1', ' 1', '1 ', '1\n', 'é', '٣']) {
        expect(isLowerHex(text), text).toBe(false);
    }
});

test('a bound is a count: a whole number, and not negative', () => {
    expect(counts()).toEqual([]);
    expect(counts(0, 1, Number.MAX_SAFE_INTEGER)).toEqual([0, 1, Number.MAX_SAFE_INTEGER]);
    for (const [bound, written] of [
        [-1, '-1'],
        [0.5, '0.5'],
        [Number.NaN, 'NaN'],
        [Number.POSITIVE_INFINITY, 'Infinity'],
        [Number.MAX_SAFE_INTEGER + 1, '9007199254740992'],
    ] as const) {
        expect(() => {
            counts(1, bound);
        }).toThrow(new RangeError(`a limit is a count, not ${written}`));
    }
});

test('a count is a whole number, and not negative, refused in the words of what it counts', () => {
    expect(counted(0, 'the pages')).toBe(0);
    expect(counted(Number.MAX_SAFE_INTEGER, 'the pages')).toBe(Number.MAX_SAFE_INTEGER);
    for (const [value, written] of [
        [-1, '-1'],
        [0.5, '0.5'],
        [Number.NaN, 'NaN'],
        [Number.MAX_SAFE_INTEGER + 1, '9007199254740992'],
    ] as const) {
        expect(() => counted(value, 'the pages')).toThrow(
            new RangeError(`the pages is a count, not ${written}`),
        );
    }
});

test('numbers are 0 until set, each read at its place, and none past the end', () => {
    const numbers = new Numbers(3);
    expect([numbers.length, numbers.at(0), numbers.at(2)]).toEqual([3, 0, 0]);
    numbers.set(1, 2.5);
    expect(numbers.at(1)).toBe(2.5);
    expect(() => numbers.at(3)).toThrow(RangeError);
});

test('a digit is one of ASCII alone, and nothing past the text is one', () => {
    expect([0x2f, 0x30, 0x39, 0x3a, 0xff10, undefined].map(isDigit)).toEqual([
        false,
        true,
        true,
        false,
        false,
        false,
    ]);
});

test('a whole number within bounds is one from the least to the most, both held', () => {
    expect([1, 2, 3].map((value) => wholeWithin(value, 1, 3))).toEqual([true, true, true]);
    expect([0, 4, 1.5, Number.NaN].map((value) => wholeWithin(value, 1, 3))).toEqual([
        false,
        false,
        false,
        false,
    ]);
});

test("the bounds of Rust's 64-bit integers are those of 64 bits", () => {
    expect(MOST_U64).toBe(18_446_744_073_709_551_615n);
    expect(BigInt.asUintN(64, MOST_U64 + 1n)).toBe(0n);
    expect(LEAST_I64).toBe(-9_223_372_036_854_775_808n);
    expect(MOST_I64).toBe(9_223_372_036_854_775_807n);
    expect(BigInt.asIntN(64, MOST_I64 + 1n)).toBe(LEAST_I64);
});

test('the less of two counts is the less, whichever is given first, as far apart as 128 bits reach', () => {
    expect([least(3n, 5n), least(5n, 3n), least(4n, 4n)]).toEqual([3n, 3n, 4n]);
    expect([least(0n, MOST_U64), least(MOST_U64, 0n)]).toEqual([0n, 0n]);
    expect([least(MOST_U64, MOST_U64 - 1n), least(LEAST_I64, MOST_I64)]).toEqual([
        MOST_U64 - 1n,
        LEAST_I64,
    ]);
    const far = 2n ** 127n - 1n;
    expect([least(-far, far), least(far, -far), least(-5n, 3n)]).toEqual([-far, -far, -5n]);
});

test('a word of 32 or 64 bits turns as a bigint of as many bits does', () => {
    const turned = (value: bigint, bits: bigint, by: bigint): bigint =>
        BigInt.asUintN(Number(bits), (value << by) | (value >> (bits - by)));
    const word = 0x8123_4567n;
    for (let by = 0; by < 32; by++) {
        expect(BigInt(turned32(Number(word), by)), `${by}`).toBe(turned(word, 32n, BigInt(by)));
    }
    const wide = 0x8123_4567_89ab_cdefn;
    for (let by = 0; by < 64; by++) {
        const [high, low] = turned64(Number(wide >> 32n), Number(wide & 0xffff_ffffn), by);
        expect((BigInt(high) << 32n) | BigInt(low), `${by}`).toBe(turned(wide, 64n, BigInt(by)));
    }
    // A half a bitwise operator left signed is read as its 32 bits.
    expect(turned32(-1, 7)).toBe(0xffff_ffff);
    expect(turned64(-1, -2, 4)).toEqual([0xffff_ffff, 0xffff_ffef]);
    expect(turned64(-1, -2, 0)).toEqual([0xffff_ffff, 0xffff_fffe]);
});

test('a whole number is the high and the low half of a 64-bit word', () => {
    expect(halves(0)).toEqual([0, 0]);
    expect(halves(0xffff_ffff)).toEqual([0, 0xffff_ffff]);
    expect(halves(0x1_0000_0000)).toEqual([1, 0]);
    expect(halves(Number.MAX_SAFE_INTEGER)).toEqual([0x1f_ffff, 0xffff_ffff]);
});

test('limits default to the reader’s own, and each setter answers new limits of its class', () => {
    class Reader extends Limits {
        constructor(bytes = 1024, depth = 16) {
            super(bytes, depth);
        }
    }
    const limits = new Reader();
    expect([limits.mostBytes(), limits.mostDepth()]).toEqual([1024, 16]);
    const set = limits.bytes(3).depth(4);
    expect(set).toBeInstanceOf(Reader);
    expect([set.mostBytes(), set.mostDepth()]).toEqual([3, 4]);
    expect([set.depth(5).mostBytes(), set.depth(5).mostDepth()]).toEqual([3, 5]);
    expect([limits.mostBytes(), limits.mostDepth()]).toEqual([1024, 16]);
    expect(() => limits.bytes(-1)).toThrow(new RangeError('a limit is a count, not -1'));
    expect(() => limits.depth(0.5)).toThrow(new RangeError('a limit is a count, not 0.5'));
});

test('a strict decoder keeps a mark in front, refuses what is no text, and is nothing where there is none', () => {
    const utf16 = decoderOf('utf-16le');
    expect(utf16?.decode(Uint8Array.of(0xff, 0xfe, 0x61, 0))).toBe('\ufeffa');
    expect(() => utf16?.decode(Uint8Array.of(0, 0xd8))).toThrow(TypeError);
    expect(decoderOf('utf-16le')).toBe(utf16);
    expect(decoderOf('no-such-encoding')).toBeUndefined();
    expect(decoderOf('no-such-encoding')).toBeUndefined();
});

test('a control is a character of C0, DEL or C1, as Rust says', () => {
    const controls = [0x00, 0x09, 0x0a, 0x0d, 0x1f, 0x7f, 0x80, 0x85, 0x9f];
    const others = [0x20, 0x41, 0x7e, 0xa0, 0xad, 0x200b, 0x2028, 0xfeff, 0x1f600];
    expect(controls.map(isControl)).toEqual(controls.map(() => true));
    expect(others.map(isControl)).toEqual(others.map(() => false));
    for (let code = 0; code <= 0x2000; code++) {
        expect(isControl(code), code.toString(16)).toBe(/\p{Cc}/u.test(String.fromCodePoint(code)));
    }
});

test('a text holds a control where one of its characters is one', () => {
    expect(['', 'plain', 'é😀\u00A0', '\u2028'].map(holdsControl)).toEqual([
        false,
        false,
        false,
        false,
    ]);
    expect(['\u0000', 'a\tb', 'end\u007F', '😀\u0085'].map(holdsControl)).toEqual([
        true,
        true,
        true,
        true,
    ]);
});

test('a count may be held to a most, which its refusal names', () => {
    expect(counted(4_294_967_295, 'a burst', 4_294_967_295)).toBe(4_294_967_295);
    expect(counted(0, 'a burst', 4_294_967_295)).toBe(0);
    for (const [value, written] of [
        [4_294_967_296, '4294967296'],
        [-1, '-1'],
        [1.5, '1.5'],
    ] as const) {
        expect(() => counted(value, 'a burst', 4_294_967_295)).toThrow(
            new RangeError(`a burst is a count from 0 to 4294967295, not ${written}`),
        );
    }
    expect(counted(Number.MAX_SAFE_INTEGER, 'the pages')).toBe(Number.MAX_SAFE_INTEGER);
});

test('a count is written with the word for one where it is one, and for many where it is not', () => {
    expect(numbered(1, 'byte', 'bytes')).toBe('1 byte');
    expect(numbered(0, 'byte', 'bytes')).toBe('0 bytes');
    expect(numbered(2, 'entry', 'entries')).toBe('2 entries');
    expect(numbered(4096, 'line', 'lines')).toBe('4096 lines');
});
