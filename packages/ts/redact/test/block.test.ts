import { expect, test } from 'vitest';

import { keysIn, lineOf, passed } from '../src/block.ts';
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
    const after = (text: string, open?: { before: number }) => passed(utf8(joined(text)), open);
    expect(after(`x ${begin} y`)).toEqual({ before: undefined });
    expect(after(`${begin}${end}`, open)).toBeUndefined();
    expect(after(`${end}${begin}`, open)).toEqual({ before: undefined });
    expect(after('-----BEGIN CERTIFICATE-----')).toBeUndefined();
    expect(after('xyz', open)).toEqual(open);
});
