// What a text set with the quoting `yaml_1_1` is written as: in quotes wherever a reader of YAML 1.1
// would take it for one of its types.
import { describe, expect, test } from 'vitest';

import { Options, read } from '../src/index.ts';
import { typed } from '../src/yaml11.ts';
import { put, set } from './edits.ts';

const quoting = new Options({ quoting: 'yaml_1_1' });

describe('a text a reader of YAML 1.1', () => {
    test.each([
        'y',
        'Y',
        'yes',
        'Yes',
        'YES',
        'n',
        'N',
        'no',
        'No',
        'NO',
        'on',
        'On',
        'ON',
        'off',
        'Off',
        'OFF',
        '<<',
        '=',
        'nO',
        'yEs',
        'tRUE',
        'fALSE',
    ])('reads as a word of a type: %j', (text) => {
        expect(typed(text)).toBe(true);
    });

    test.each(['yes.', 'ye\u017F', 'nope', '<', '==', 'o', 'none', 'Norway'])(
        'is no word of its types: %j',
        (text) => {
            expect(typed(text)).toBe(false);
        },
    );

    test.each([
        '0b101',
        '-0b1_0',
        '0b_',
        '0x_1F',
        '+0xff',
        '-0x1f',
        '1_000',
        '0_7',
        '08_9',
        '1_',
        '1,000',
        '1,000.5',
        '0',
        '-685_230',
        '190:20:30',
        '1:30',
        '-1:5',
        '01:30',
        '0:0',
        '1_0:59',
        '190:20:30.15',
        '1:30.',
        '1:30._5',
        '1_000.5',
        '-1_0.',
        '+.5_0',
        '.',
        '..',
        '1.2.3',
        '6.8523015e+5',
        '1_0.e3',
        '685.230_15e+03',
        '1.5E-3',
    ])('reads as a number: %j', (text) => {
        expect(typed(text)).toBe(true);
    });

    test.each([
        '',
        '-',
        '+',
        '0b',
        '0x',
        '0b2',
        '0xg',
        '0o17',
        '--1',
        '_1',
        '_',
        '1a',
        '1_000kg',
        '1:60',
        '1:',
        ':30',
        '1:300',
        '1::30',
        '1:30:',
        '1:3a',
        '1:30.5e3',
        '_:30',
        '1:30.a',
        '_1.5',
        '1.5x',
        '1.5e',
        '1.5e+',
        '1.5e3.0',
        '1.5e+-3',
        '1.5e1_0',
        'a.b',
        '1-2',
        '1.0,5',
        ',5',
        'v1.2.3',
    ])('reads as no number: %j', (text) => {
        expect(typed(text)).toBe(false);
    });

    test.each([
        '2001-12-14',
        '2001-1-2',
        '2001-12-15T02:59:43.1Z',
        '2001-12-14t21:59:43.10-05:00',
        '2001-12-14 21:59:43.10 -5',
        '2001-12-15 2:59:43.10',
        '2001-12-15 \t2:59:43',
        '2001-12-15 2:59:43.',
        '2001-12-15 2:59:43\tZ',
        '2001-12-15 2:59:43+05:30',
        '2001-12-15 2:59:43+05:',
        '2001-12-15 2:59:43+0530',
    ])('reads as a date or a time: %j', (text) => {
        expect(typed(text)).toBe(true);
    });

    test.each([
        '2001-12',
        '201-12-14',
        '20011-12-14',
        '2001-123-14',
        '2001--14',
        '2001-12-',
        '2001-12-143',
        '2001-12-1a',
        '2001-a-14',
        '2001-12-14T',
        '2001-12-14T21',
        '2001-12-14T21:59',
        '2001-12-14T21:59:4',
        '2001-12-14T21:59:é',
        '2001-12-14T21:59:4a',
        '2001-12-14T21:5:43',
        '2001-12-14T:59:43',
        '2001-12-14T211:59:43',
        '2001-12-14x21:59:43',
        '2001-12-14T21:59:43z',
        '2001-12-14T21:59:43 UTC',
        '2001-12-14T21:59:43,1',
        '2001-12-14T21:59:43+',
        '2001-12-14T21:59:43+05300',
        '2001-12-14T21:59:43+053:30',
        '2001-12-14T21:59:43+:30',
        '2001-12-14T21:59:43+05:3',
        '2001-12-14T21:59:43+05:30Z',
    ])('reads as no date: %j', (text) => {
        expect(typed(text)).toBe(false);
    });
});

describe('a text set for readers of YAML 1.1 too', () => {
    test('is quoted where they would read a type', () => {
        expect(set('a: b\n', ['a'], 'no', quoting)).toBe("a: 'no'\n");
        expect(set('a: b\n', ['a'], 'no')).toBe('a: no\n');
        expect(set('a: b\n', ['a'], 'nope', quoting)).toBe('a: nope\n');
        expect(set('a: "b"\n', ['a'], 'no', quoting)).toBe('a: "no"\n');
        expect(set('a: b\n', ['a'], '12', quoting)).toBe("a: '12'\n");
        expect(set('a: b\n', ['a'], false, quoting)).toBe('a: false\n');
    });

    test('is quoted where it stands plainly already, and left in its quotes', () => {
        expect(set('a: no # x\n', ['a'], 'no', quoting)).toBe("a: 'no' # x\n");
        for (const text of ["a: 'no'\n", 'a: "no"\n', 'a: |-\n  no\n', 'a: >-\n  no\n']) {
            expect(set(text, ['a'], 'no', quoting)).toBe(text);
        }
        expect(set('a: b\n', ['a'], 'b', quoting)).toBe('a: b\n');
    });

    test('is quoted as a key too', () => {
        const written = put('a: b\n', ['on', 'y'], 'off', quoting);
        expect(written).toBe("a: b\n'on':\n  'y': 'off'\n");
        expect(put('a: b\n', ['on'], 1n)).toBe('a: b\non: 1\n');
        expect(read(written).root().get('on')?.get('y')?.asString()).toBe('off');
    });
});
