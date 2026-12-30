import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { DecodeError, Decoding, type Encoding, Place, split, windows1252 } from '../src/index.ts';

/** A document of two units, as a translation tool exports one. */
const EXPORTED = '<tmx>\r\n<tu>één</tu>\r\n<tu>👩</tu>\r\n</tmx>';

/** The bytes the hex pairs or the numbers of `parts` are, one after another. */
function bytes(...parts: (string | readonly number[])[]): Uint8Array {
    return Uint8Array.from(
        parts.flatMap((part) =>
            typeof part === 'string' ? Array.from(utf8(part)) : Array.from(part),
        ),
    );
}

/** `text` as UTF-16 in the byte order of `encoding`, with no mark. */
function units(text: string, encoding: Encoding): number[] {
    const all: number[] = [];
    for (let at = 0; at < text.length; at++) {
        const unit = text.charCodeAt(at);
        all.push(
            ...(encoding === 'utf-16be' ? [unit >> 8, unit & 0xff] : [unit & 0xff, unit >> 8]),
        );
    }
    return all;
}

function decoded(decoding: Decoding, read: Uint8Array): [string, Encoding, boolean] {
    const text = decoding.decode(read);
    return [text.text(), text.encoding(), text.marked()];
}

function refused(decoding: Decoding, read: Uint8Array): unknown[] {
    try {
        decoding.decode(read);
    } catch (error) {
        expect(error).toBeInstanceOf(DecodeError);
        const { kind, at, line } = error as DecodeError;
        return at === undefined ? [kind] : [kind, at, line];
    }
    throw new Error('the bytes were read');
}

test('utf-8 is read as utf-8 without its byte order mark', () => {
    const plain = new Decoding(64);
    expect(decoded(plain, bytes('Café Plein'))).toEqual(['Café Plein', 'utf-8', false]);
    expect(decoded(plain, bytes([0xef, 0xbb, 0xbf], 'Datum'))).toEqual(['Datum', 'utf-8', true]);
    // One mark is the file's; a second is a character of its text.
    expect(decoded(plain, bytes([0xef, 0xbb, 0xbf, 0xef, 0xbb, 0xbf], 'a'))[0]).toBe('﻿a');
    expect(decoded(plain, bytes())).toEqual(['', 'utf-8', false]);
    // A mark cut short is no mark.
    expect(refused(plain, bytes([0xef, 0xbb]))).toEqual(['not_utf8', 0, 1]);
});

test('bytes that are not utf-8 are refused where they stop being it', () => {
    const plain = new Decoding(64);
    expect(refused(plain, bytes([0xc3, 0x28]))).toEqual(['not_utf8', 0, 1]);
    expect(refused(plain, bytes('a\nb', [0xff]))).toEqual(['not_utf8', 3, 2]);
    // A character cut short at the end, and one in more bytes than it takes.
    expect(refused(plain, bytes('ab', [0xe2, 0x82]))).toEqual(['not_utf8', 2, 1]);
    expect(refused(plain, bytes([0xc0, 0xaf]))).toEqual(['not_utf8', 0, 1]);
    // The mark is counted in the byte, and is not on a line of its own.
    expect(refused(plain, bytes([0xef, 0xbb, 0xbf], '\r\n', [0xff]))).toEqual(['not_utf8', 5, 2]);
    // The line is counted by the decoding's line ends.
    expect(refused(plain, bytes('a\rb', [0xff]))).toEqual(['not_utf8', 3, 2]);
    expect(refused(plain.ends('newline'), bytes('a\rb', [0xff]))).toEqual(['not_utf8', 3, 1]);
    // Without UTF-16 asked for, its mark is two bytes that are not UTF-8.
    expect(refused(plain, bytes([0xff, 0xfe, 0x61, 0]))).toEqual(['not_utf8', 0, 1]);
});

test('a file that is not utf-8 is read as windows-1252', () => {
    const exports = new Decoding(64).windows1252();
    expect(decoded(exports, bytes('Caf', [0xe9], ' Plein'))).toEqual([
        'Café Plein',
        'windows-1252',
        false,
    ]);
    const quoted = bytes([0x80], ' 5,00 ', [0x96], ' ', [0x93], 'ok', [0x94], ' ', [0xff]);
    expect(decoded(exports, quoted)[0]).toBe('€ 5,00 – “ok” ÿ');
    expect(decoded(exports, bytes([0x81, 0x9f, 0x7f, 0xa0]))[0]).toBe('\u0081Ÿ\u007f ');
    // UTF-8 stays UTF-8, its mark left out.
    expect(decoded(exports, bytes([0xef, 0xbb, 0xbf], 'café'))).toEqual(['café', 'utf-8', true]);
    // Bytes that are not UTF-8 were not written as UTF-8, whatever they open with, and a mark of
    // UTF-16 is not read unless asked for.
    expect(decoded(exports, bytes([0xef, 0xbb, 0xbf, 0xe9]))).toEqual([
        'ï»¿é',
        'windows-1252',
        false,
    ]);
    expect(decoded(exports, bytes([0xff, 0xfe, 0x61, 0]))[0]).toBe('ÿþa\u0000');
});

test('a number that is no byte is no character of windows-1252, and is refused by name', () => {
    expect([windows1252(0), windows1252(255)]).toEqual(['\u0000', '\u00ff']);
    for (const none of [-1, 256, 1.5, Number.NaN]) {
        let refusal: unknown;
        try {
            windows1252(none);
        } catch (error) {
            refusal = error;
        }
        expect(refusal, String(none)).toBeInstanceOf(DecodeError);
        const { kind, place, message } = refusal as DecodeError;
        expect([kind, place, message], String(none)).toEqual([
            'not_a_byte',
            undefined,
            `${none} is no byte, a whole number from 0 to 255`,
        ]);
    }
});

test('every byte is a character of windows-1252 as WHATWG reads it', () => {
    const whatwg = new TextDecoder('windows-1252');
    for (let byte = 0; byte < 256; byte++) {
        expect(windows1252(byte), `${byte}`).toBe(whatwg.decode(Uint8Array.of(byte)));
    }
    for (const undefined_ of [0x81, 0x8d, 0x8f, 0x90, 0x9d]) {
        expect(windows1252(undefined_).charCodeAt(0)).toBe(undefined_);
    }
    const every = Uint8Array.from({ length: 256 }, (_, byte) => byte);
    expect(Array.from(new Decoding(256).windows1252().decode(every).text())).toHaveLength(256);
});

test('utf-16 is read in the byte order its mark says', () => {
    const marked = new Decoding(1024).utf16();
    for (const [encoding, mark] of [
        ['utf-16le', [0xff, 0xfe]],
        ['utf-16be', [0xfe, 0xff]],
    ] as const) {
        expect(decoded(marked, bytes(mark, units(EXPORTED, encoding)))).toEqual([
            EXPORTED,
            encoding,
            true,
        ]);
        // Without a mark, and with no first character named, it is no UTF-16: ASCII and zeros are
        // UTF-8, NUL included, and the rest is refused.
        expect(decoded(marked, bytes(units('<a/>', encoding)))[1]).toBe('utf-8');
        expect(refused(marked, bytes(units(EXPORTED, encoding)))[0]).toBe('not_utf8');
    }
    expect(decoded(marked, bytes([0xff, 0xfe]))).toEqual(['', 'utf-16le', true]);
    // A mark of UTF-8 is still UTF-8.
    expect(decoded(marked, bytes([0xef, 0xbb, 0xbf], 'a'))[1]).toBe('utf-8');
});

test('utf-16 without a mark is told by the first character of its format', () => {
    const xml = new Decoding(1024).startingWith('<');
    for (const encoding of ['utf-16le', 'utf-16be'] as const) {
        expect(decoded(xml, bytes(units(EXPORTED, encoding)))).toEqual([EXPORTED, encoding, false]);
        expect(decoded(xml, bytes(units(' <a/>', encoding)))[1]).toBe('utf-8');
    }
    // It reads a mark as well.
    expect(decoded(xml, bytes([0xfe, 0xff, 0, 0x61]))[0]).toBe('a');
    // A text that starts otherwise is UTF-8.
    expect(decoded(xml, bytes('<a/>'))).toEqual(['<a/>', 'utf-8', false]);
    // NUL is one byte and a zero in no UTF-16 that says anything, so it is not looked for.
    const nul = new Decoding(64).startingWith('\u0000');
    expect(decoded(nul, bytes([0, 0, 0x61, 0]))[1]).toBe('utf-8');
    expect(decoded(nul, bytes([0xff, 0xfe, 0x61, 0]))[1]).toBe('utf-16le');
});

test('a character that is not one byte of ascii is no first character', () => {
    for (const first of ['é', '<<', '', '👩']) {
        const told = new Decoding(64).startingWith(first);
        expect(refused(told, bytes([0xe9, 0, 0x61, 0]))).toEqual(['not_utf8', 0, 1]);
        expect(decoded(told, bytes([0xff, 0xfe, 0x61, 0]))[0]).toBe('a');
    }
    const ascii = new Decoding(64).startingWith('\u007f');
    expect(decoded(ascii, bytes([0x7f, 0, 0x61, 0]))[1]).toBe('utf-16le');
});

test('a surrogate pair is one character and half of one is refused', () => {
    const marked = new Decoding(64).utf16();
    expect(decoded(marked, bytes([0xff, 0xfe, 0x3d, 0xd8, 0x69, 0xdc]))[0]).toBe('👩');
    expect(decoded(marked, bytes([0xfe, 0xff, 0xd8, 0x3d, 0xdc, 0x69]))[0]).toBe('👩');
    // A high half followed by a character, a low half alone, a high half at the end, and two high
    // halves.
    const before = [0xff, 0xfe, 0x41, 0, 0x0a, 0, 0x3d, 0xd8, 0x41, 0];
    expect(refused(marked, bytes(before))).toEqual(['lone_surrogate', 6, 2]);
    expect(refused(marked, bytes([0xff, 0xfe, 0x69, 0xdc]))).toEqual(['lone_surrogate', 2, 1]);
    expect(refused(marked, bytes([0xff, 0xfe, 0x00, 0xd8]))).toEqual(['lone_surrogate', 2, 1]);
    const twice = [0xff, 0xfe, 0x3d, 0xd8, 0x3d, 0xd8, 0x69, 0xdc];
    expect(refused(marked, bytes(twice))).toEqual(['lone_surrogate', 2, 1]);
    // The halves are told apart from what is around them.
    expect(refused(marked, bytes([0xff, 0xfe, 0xff, 0xdb, 0x00, 0xe0]))).toEqual([
        'lone_surrogate',
        2,
        1,
    ]);
    expect(decoded(marked, bytes([0xff, 0xfe, 0xff, 0xdb, 0xff, 0xdf]))[0]).toBe('\u{10ffff}');
    expect(decoded(marked, bytes([0xff, 0xfe, 0xff, 0xd7, 0x00, 0xe0]))[0]).toBe('퟿');
    // After a pair, the byte counts the pair's four.
    const after = [0xff, 0xfe, 0x3d, 0xd8, 0x69, 0xdc, 0x69, 0xdc];
    expect(refused(marked, bytes(after))).toEqual(['lone_surrogate', 6, 1]);
});

test('utf-16 cut short by a byte is refused at that byte', () => {
    const marked = new Decoding(64).utf16();
    expect(refused(marked, bytes([0xff, 0xfe], '<', [0], '?'))).toEqual(['odd_length', 4, 1]);
    const cut = bytes([0xfe, 0xff, 0], 'a', [0], '\r', [0], '\nb');
    expect(refused(marked, cut)).toEqual(['odd_length', 8, 2]);
    // The first fault is named: a lone half before the odd byte.
    expect(refused(marked, bytes([0xff, 0xfe, 0, 0xd8], 'a'))).toEqual(['lone_surrogate', 2, 1]);
    const xml = new Decoding(64).startingWith('<');
    expect(refused(xml, bytes('<', [0], 'a'))).toEqual(['odd_length', 2, 1]);
});

test('the bound counts the bytes before they are decoded', () => {
    // One character from four bytes is refused under a bound of three.
    const narrow = new Decoding(3).utf16();
    expect(refused(narrow, bytes([0xff, 0xfe, 0x61, 0]))).toEqual(['too_large']);
    // Two bytes that decode into six are read under a bound of two.
    const exports = new Decoding(2).windows1252();
    expect(decoded(exports, bytes([0x80, 0x80]))[0]).toBe('€€');
    expect(refused(exports, bytes([0x80, 0x80, 0x80]))).toEqual(['too_large']);
    // The bound refuses before anything is read, so a fault past it is not what is named.
    expect(refused(new Decoding(1), bytes([0xff, 0xff]))).toEqual(['too_large']);
    expect(new Decoding(7).most()).toBe(7);
    expect(new Decoding(7).utf16().windows1252().ends('newline').most()).toBe(7);
    expect(decoded(new Decoding(0), bytes())[0]).toBe('');
});

test('each part of the text knows the bytes it was read from', () => {
    // UTF-8 after a mark: one byte for one.
    const plain = new Decoding(64).decode(bytes([0xef, 0xbb, 0xbf], 'aé\n'));
    expect(plain.sourceLength(0, 4)).toBe(4);
    expect(plain.sourceOffset(0)).toBe(3);
    expect(plain.sourceOffset(3)).toBe(6);
    // UTF-16: two bytes for a code unit, four for a pair.
    const sent = bytes([0xff, 0xfe], units('aé\n👩', 'utf-16le'));
    const wide = new Decoding(64).utf16().decode(sent);
    expect(wide.text()).toBe('aé\n👩');
    expect(wide.sourceLength(0, 1)).toBe(2);
    expect(wide.sourceLength(1, 3)).toBe(2);
    expect(wide.sourceLength(4, 8)).toBe(4);
    expect(wide.sourceOffset(8)).toBe(sent.length);
    // A character counts where it begins: inside `é` is where its bytes end, and a part that starts
    // inside it leaves it out.
    expect(wide.sourceOffset(2)).toBe(6);
    expect(wide.sourceLength(2, 4)).toBe(2);
    // Past the end is the end, and a part turned around is empty.
    expect(wide.sourceOffset(99)).toBe(sent.length);
    expect(wide.sourceLength(4, 99)).toBe(4);
    expect(wide.sourceLength(5, 99)).toBe(0);
    expect(wide.sourceLength(3, 1)).toBe(0);
    // Windows-1252: a byte for a character, however long it is in UTF-8.
    const old = new Decoding(64).windows1252().decode(bytes([0x80, 0xe9], 'a'));
    expect(old.text()).toBe('€éa');
    expect(old.sourceLength(0, 3)).toBe(1);
    expect(old.sourceOffset(6)).toBe(3);
});

test('each line is held to the bytes that were sent', () => {
    const decoded = new Decoding(64)
        .utf16()
        .decode(bytes([0xfe, 0xff], units('ab\r\ncd\n', 'utf-16be')));
    const sent = [...split(decoded.text())].map(({ whole }) => {
        const start = decoded.sourceOffset(whole[0]);
        return [start, start + decoded.sourceLength(...whole)];
    });
    expect(sent).toEqual([
        [2, 10],
        [10, 16],
        [16, 16],
    ]);
});

test('nothing shows the text', () => {
    const decoded = new Decoding(64).decode(bytes([0xef, 0xbb, 0xbf], 'secret'));
    expect(String(decoded)).toBe('Decoded { bytes: 6, encoding: utf-8, marked: true }');
    expect(JSON.stringify(decoded)).toBe('{}');
    expect(JSON.stringify(new Decoding(5).windows1252())).toBe('{}');
});

test('each refusal says why and where without the bytes', () => {
    const cases = [
        [
            () => new Decoding(1).decode(bytes('ab')),
            'too_large',
            'there is more than 1 byte, which is more than is read',
        ],
        [
            () => new Decoding(2).decode(bytes('abc')),
            'too_large',
            'there are more than 2 bytes, which is more than is read',
        ],
        [
            () => new Decoding(64).decode(bytes('a\n', [0xff])),
            'not_utf8',
            'line 2: byte 2 is not UTF-8',
        ],
        [
            () => new Decoding(64).utf16().decode(bytes([0xff, 0xfe, 0, 0xd8])),
            'lone_surrogate',
            'line 1: the UTF-16 code unit at byte 2 is half of a surrogate pair without its other half',
        ],
        [
            () => new Decoding(64).utf16().decode(bytes([0xff, 0xfe], 'a')),
            'odd_length',
            'line 1: byte 2 is the last, and half of a UTF-16 code unit',
        ],
    ] as const;
    for (const [decode, kind, message] of cases) {
        expect(decode).toThrow(message);
        try {
            decode();
        } catch (error) {
            expect((error as DecodeError).kind).toBe(kind);
            expect((error as DecodeError).name).toBe('DecodeError');
        }
    }
    try {
        new Decoding(64).decode(bytes('\n', [0xff]));
    } catch (error) {
        expect((error as DecodeError).place).toEqual(new Place(1, 2));
    }
    try {
        new Decoding(0).decode(bytes('a'));
    } catch (error) {
        expect((error as DecodeError).place).toBeUndefined();
        expect((error as DecodeError).line).toBeUndefined();
    }
});

test('the halves of a surrogate pair are told apart at their bounds', () => {
    const marked = new Decoding(64).utf16();
    const read = (...units: number[]) =>
        decoded(
            marked,
            bytes(
                [0xfe, 0xff],
                units.flatMap((unit) => [unit >> 8, unit & 0xff]),
            ),
        )[0];
    expect(read(0xd800, 0xdc00)).toBe('\u{10000}');
    expect(read(0xd83d, 0xdc00)).toBe('\u{1f400}');
    expect(read(0xdbff, 0xdfff)).toBe('\u{10ffff}');
    expect(refused(marked, bytes([0xfe, 0xff, 0xdf, 0xff]))).toEqual(['lone_surrogate', 2, 1]);
    // A high half before a byte that is half of a unit is no pair, in either byte order.
    expect(refused(marked, bytes([0xfe, 0xff, 0xd8, 0x3d, 0xdc]))).toEqual([
        'lone_surrogate',
        2,
        1,
    ]);
    expect(refused(marked, bytes([0xff, 0xfe, 0x3d, 0xd8, 0xdc]))).toEqual([
        'lone_surrogate',
        2,
        1,
    ]);
});

test('a lone nul is utf-8 where no first character is named', () => {
    expect(decoded(new Decoding(64).utf16(), bytes([0]))).toEqual(['\u0000', 'utf-8', false]);
    expect(decoded(new Decoding(64).utf16(), bytes([0, 0x3c]))[1]).toBe('utf-8');
    const beyond = new Decoding(64).startingWith('\u0080');
    expect(refused(beyond, bytes([0x80, 0, 0x61, 0]))).toEqual(['not_utf8', 0, 1]);
});

test('half of a mark of utf-16 is no mark', () => {
    const marked = new Decoding(64).utf16();
    expect(refused(marked, bytes([0xff, 0x41]))).toEqual(['not_utf8', 0, 1]);
    expect(refused(marked, bytes([0xfe, 0x41]))).toEqual(['not_utf8', 0, 1]);
    expect(refused(marked, bytes([0x41, 0xfe]))).toEqual(['not_utf8', 1, 1]);
    expect(refused(marked, bytes([0x41, 0xff]))).toEqual(['not_utf8', 1, 1]);
});

test('the first character tells utf-16 only beside a zero', () => {
    const told = new Decoding(64).startingWith('a');
    expect(decoded(told, bytes('ba'))).toEqual(['ba', 'utf-8', false]);
    expect(decoded(told, bytes('ab'))).toEqual(['ab', 'utf-8', false]);
    // Two characters are no first character, though the first of them is one byte of ascii.
    expect(decoded(new Decoding(64).startingWith('<<'), bytes('<', [0]))).toEqual([
        '<\u0000',
        'utf-8',
        false,
    ]);
});

test('only a high half of a surrogate pair leads one', () => {
    const marked = new Decoding(64).utf16();
    // A character before a low half, and a low half before another.
    expect(refused(marked, bytes([0xfe, 0xff, 0, 0x41, 0xdc, 0]))).toEqual([
        'lone_surrogate',
        4,
        1,
    ]);
    expect(refused(marked, bytes([0xfe, 0xff, 0xdc, 0, 0xdc, 0]))).toEqual([
        'lone_surrogate',
        2,
        1,
    ]);
});
