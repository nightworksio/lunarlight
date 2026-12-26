import { expect, test } from 'vitest';

import { bodyEnd, bodyIn, firstEnd, keepsKey, keysIn, lineOf, passed } from '../src/block.ts';
import { joined, utf8 } from './texts.ts';

const read = (line: string, before?: number) => lineOf(utf8(joined(line)), { before });
const within = (before?: number) => ({ is: 'within', open: { before } });
const outside = { is: 'outside' };
const full = 'QUJD'.repeat(10);

test('a line of a key is one word of its body', () => {
    for (const line of [
        ...['QUJD+/==', '    QUJD', '', ' \t', "'QUJD\\n',", '"QUJD";'],
        ...['Proc-Type: 4,ENCRYPTED', 'web | Version: 1'],
    ]) {
        expect(read(line, 0), line).toEqual(within(0));
    }
    for (const line of ['two words', 'ended.', 'Conversion: 1', '-----BEGIN X-----', 'a b c']) {
        expect(read(line, 0), line).toEqual(outside);
    }
});

test('a log puts the same words before each line', () => {
    for (const line of ['12:00 web QUJD', '12:00 web', 'QUJD']) {
        expect(read(line, 2), line).toEqual(within(2));
    }
    for (const line of ['12:00 web the key', '12:00 web ended.', 'a 12:00 web QUJD']) {
        expect(read(line, 2), line).toEqual(outside);
    }
    expect(read('ended.', 1)).toEqual(outside);
});

test('a key ends where it says', () => {
    expect(read('x -----END PRIV<>ATE KEY----- y', 0)).toEqual({ is: 'last', end: 27 });
    expect(read('-----BEGIN PRIV<>ATE KEY----------END PGP PRIV<>ATE KEY BLOCK-----')).toEqual({
        is: 'last',
        end: 62,
    });
    expect(read('-----END CERTIFICATE-----', 0)).toEqual(outside);
});

test('a key is open where its line ends before it does', () => {
    const found = (line: string) => keysIn(utf8(joined(line)));
    const begin = '-----BEGIN PRIV<>ATE KEY-----';
    const end = '-----END PRIV<>ATE KEY-----';
    const open = { before: 2 };
    expect(found(`12:00 web ${begin}`)).toEqual({ found: [[10, 37]], open });
    expect(found(`12:00 web ${begin} x`)).toEqual({ found: [[10, 38]], open: undefined });
    expect(found(`${begin}QUJD${end} x`)).toEqual({ found: [[0, 56]], open: undefined });
    expect(found(`${end}${begin}QUJD${begin}${end}${begin}`)).toEqual({
        found: [
            [25, 108],
            [108, 135],
        ],
        open: { before: 9 },
    });
    expect(found(`${begin}${begin}`).found).toEqual([
        [0, 27],
        [27, 54],
    ]);
    expect(found(end)).toEqual({ found: [], open: undefined });
});

test('a line of a key tells what stands before the others', () => {
    for (const [line, learned] of [
        [`12:00 web ${full}`, 2],
        [full, 0],
        ['12:00 web Proc-Type: 4,ENCRYPTED', 2],
        ['QUJD', undefined],
        ['', undefined],
        [full.slice(1), undefined],
    ] as const) {
        expect(read(line), line).toEqual(within(learned));
    }
    expect(read('12:00 web QUJD')).toEqual(outside);
    expect(read(`${full}.`)).toEqual(outside);
    expect(read('12:00 web')).toEqual(outside);
});

test('a line that is not read says which edge was last', () => {
    const begin = '-----BEGIN RSA PRIV<>ATE KEY-----';
    const end = '-----END RSA PRIV<>ATE KEY-----';
    const open = { before: 3 };
    const after = (text: string, open?: { before: number }) =>
        passed(utf8(joined(text)), false, open);
    expect(after(`x ${begin} y`)).toEqual({ before: undefined });
    expect(after(`${begin}${end}`, open)).toBeUndefined();
    expect(after(`${end}${begin}`, open)).toEqual({ before: undefined });
    expect(after('-----BEGIN CERTIFICATE-----')).toBeUndefined();
    expect(after('xyz', open)).toEqual(open);
    expect(after('MIIEvQIB<>ADANBgkq')).toEqual({ before: undefined });
});

test('an edge at the start of what is kept of a line is passed over', () => {
    const begin = '-----BEGIN RSA PRIV<>ATE KEY-----';
    const end = '-----END RSA PRIV<>ATE KEY-----';
    const open = { before: 3 };
    const cut = (text: string, open?: { before: number }) => passed(utf8(joined(text)), true, open);
    // A word the line began before the cut is no body that begins.
    expect(cut('MIIEvQIB<>ADANBgkq')).toBeUndefined();
    expect(cut('AMIIEvQIB<>ADANBgkq')).toBeUndefined();
    expect(cut(' MIIEvQIB<>ADANBgkq')).toEqual({ before: undefined });
    // What the edge at the cut says was said when it was read whole.
    expect(cut(begin)).toBeUndefined();
    expect(cut(end, open)).toEqual(open);
    expect(cut(`${end}${begin}`)).toEqual({ before: undefined });
    expect(cut(`${begin}${end}`, open)).toBeUndefined();
});

test('a body begins with no line before it as only a private key does', () => {
    for (const seamed of [
        ...['MIIEvQIB<>ADANBgkq', 'MIIBVAIB<>ADANBgkq', 'MIICXgIB<>ADCCAjcG', 'MIIEowIB<>AAKCAQEA'],
        ...['MIIBOgIB<>AAJBAL', 'MIGHAgEA<>MBMGByqG', 'MIHuAgEA<>MBAGByqG', 'MC4CAQAw<>BQYDK2Vw'],
        ...['MHcCAQEE<>IP9USn', 'MIGkAgEB<>BDCkTI', 'MIHcAgEB<>BEIBjH', 'MF8CAQEE<>GMPMH6'],
        'b3BlbnNz<>aC1rZXktdjEAAAAA',
    ]) {
        const start = joined(seamed);
        expect(keysIn(utf8(start)), start).toEqual({
            found: [[0, start.length]],
            open: { before: 0 },
        });
        const quoted = `key = "${start}";`;
        expect(keysIn(utf8(quoted)), quoted).toEqual({
            found: [[7, 7 + start.length]],
            open: undefined,
        });
    }
    // Certificates, requests, public keys and keys that are sealed, and a start within a word.
    for (const other of [
        ...['MIIC+TCCAeGgAwIBAgIU', 'MIIDrTCCA1oCAQAwDDEK', 'MIIBIjANBgkqhkiG9w0B'],
        ...['MCowBQYDK2VwAyEA', 'MIIFNTBfBgkqhkiG9w0B', 'xMIIEvQIBADANBgkq'],
    ]) {
        expect(keysIn(utf8(other)), other).toEqual({ found: [], open: undefined });
    }
});

test('a header goes on to a backslash or to the next edge', () => {
    // A header in a line is read before a word of the body, and its value goes on past up to four
    // dashes, the last of them before a backslash or at the end of the line as well, to a
    // backslash or to the end of the line, and stops at the five dashes an edge begins with.
    const begin = joined('-----BEGIN RSA PRIV<>ATE KEY-----');
    const values = [
        String.raw`Proc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,00FF\nQUJD`,
        'Comment: a--',
        'Comment: a----b',
        String.raw`Comment: a-\nQUJD`,
    ];
    for (const value of values) {
        const line = String.raw`${begin}\n${value}`;
        expect(keysIn(utf8(line)), value).toEqual({
            found: [[0, line.length]],
            open: { before: 0 },
        });
    }
    const next = String.raw`${begin}\nComment: a ${begin} b`;
    const second = next.length - begin.length - 2;
    expect(keysIn(utf8(next))).toEqual({
        found: [
            [0, second],
            [second, second + begin.length + 1],
        ],
        open: undefined,
    });
});

test('a body after a beginning is of the key that began', () => {
    const one = joined('-----BEGIN PRIV<>ATE KEY-----MIIEvQIB<>ADANBgkq');
    expect(keysIn(utf8(one)).found).toEqual([[0, one.length]]);
    const two = joined(
        '-----BEGIN PRIV<>ATE KEY-----MIIEvQIB<>ADAN-----END PRIV<>ATE KEY----- MIIEvQIB<>ADAN',
    );
    expect(keysIn(utf8(two)).found).toEqual([
        [0, 64],
        [65, 77],
    ]);
});

test('an end that is first in its line is told', () => {
    expect(firstEnd(utf8(joined("'-----END PRIV<>ATE KEY-----';")))).toEqual([1, 26]);
    const closed = joined('-----BEGIN PRIV<>ATE KEY-----QUJD-----END PRIV<>ATE KEY-----');
    expect(firstEnd(utf8(closed))).toBeUndefined();
    expect(firstEnd(utf8('QUJD'))).toBeUndefined();
});

test('a line of a body says where its word is', () => {
    expect(bodyIn(utf8('12:00 web QUJD '), 2)).toEqual([10, 14]);
    expect(bodyIn(utf8('\tQUJD'), 2)).toEqual([1, 5]);
    expect(bodyIn(utf8('12:00 QUJD'), 2)).toBeUndefined();
    expect(bodyIn(utf8('ended.'), 0)).toBeUndefined();
    expect(bodyIn(utf8(''), 0)).toBeUndefined();
});

test('the end of a word that may be of a body is told, however it is written', () => {
    for (const [line, expected] of [
        ['any words at all QUJD', [17, 21]],
        ['x-QUJD ', [2, 6]],
        ['aQU=\tn', [5, 6]],
        // The quote before it is of it, and what a string puts after it.
        ['x"QUJD\\n\\r",', [1, 12]],
        ["x'QUJD\\\\n';", [1, 11]],
        ['QUJD\\nQUJD', [5, 10]],
        ['QUJD\\t', [5, 6]],
    ] as const) {
        expect(bodyEnd(utf8(line)), line).toEqual(expected);
    }
    for (const line of ['any words at all.', '', ' ', "('QUJD')", '\\n', 'a \\n', 'a "",']) {
        expect(bodyEnd(utf8(line)), line).toBeUndefined();
    }
});

test('a line keeps the key that begins in it and does not end', () => {
    const begin = joined('-----BEGIN PRIV<>ATE KEY-----QUJD');
    expect(keepsKey(utf8(begin))).toBe(true);
    expect(keepsKey(utf8(`${begin}.`))).toBe(false);
    expect(keepsKey(utf8('QUJD'))).toBe(false);
});
