// What a value written without quotes is spelt as, each word held to what the Rust crate answers.
import { describe, expect, test } from 'vitest';

import { type Spelt, spelt } from '../src/index.ts';

/** Holds each word to what it is spelt as. */
function held(words: readonly (readonly [string, Spelt | undefined])[]): void {
    for (const [word, expected] of words) {
        expect(spelt(word), word).toBe(expected);
    }
}

describe('a value written without quotes', () => {
    test('a boolean is true or false in small letters', () => {
        held([
            ['true', 'bool'],
            ['false', 'bool'],
            ['True', undefined],
            ['FALSE', undefined],
            ['tru', undefined],
        ]);
    });

    test('an integer has no leading zero, and an underscore only between digits', () => {
        held([
            ['0', 'integer'],
            ['+0', 'integer'],
            ['-0', 'integer'],
            ['42', 'integer'],
            ['-17', 'integer'],
            ['5_349_221', 'integer'],
            ['123456789012345678901234567890', 'integer'],
            ['0xDEAD_beef', 'integer'],
            ['0o755', 'integer'],
            ['0b1101', 'integer'],
            ['012', undefined],
            ['-012', undefined],
            ['00', undefined],
            ['1__0', undefined],
            ['_1', undefined],
            ['1_', undefined],
            ['0x', undefined],
            ['0x_1', undefined],
            ['-0x1', undefined],
            ['+0b1', undefined],
            ['0b2', undefined],
            ['0o8', undefined],
            ['0xG', undefined],
            ['0b12', undefined],
            ['12a', undefined],
            ['0X1F', undefined],
            ['++1', undefined],
            ['-', undefined],
            ['', undefined],
            ['eighty', undefined],
            ['١٢', undefined],
        ]);
    });

    test('a float has digits on both sides of its point', () => {
        held([
            ['3.1415', 'float'],
            ['-0.01', 'float'],
            ['0.0', 'float'],
            ['5e+22', 'float'],
            ['1E06', 'float'],
            ['-2E-2', 'float'],
            ['6.626e-34', 'float'],
            ['224_617.445_991_228', 'float'],
            ['0e0', 'float'],
            ['inf', 'float'],
            ['+inf', 'float'],
            ['-inf', 'float'],
            ['nan', 'float'],
            ['-nan', 'float'],
            ['Inf', undefined],
            ['infinity', undefined],
            ['NaN', undefined],
            ['+-inf', undefined],
            ['.7', undefined],
            ['7.', undefined],
            ['3.e+20', undefined],
            ['1.2.3', undefined],
            ['1_.5', undefined],
            ['1._5', undefined],
            ['1.5__0', undefined],
            ['1e', undefined],
            ['1e+', undefined],
            ['1e5e5', undefined],
            ['1e++5', undefined],
            ['1e5.5', undefined],
            ['03.14', undefined],
            ['01e5', undefined],
        ]);
    });

    test('a date is of the calendar and a time of the day', () => {
        held([
            ['1979-05-27T07:32:00Z', 'offset_date_time'],
            ['1979-05-27T00:32:00-07:00', 'offset_date_time'],
            ['1979-05-27T00:32:00.999999-07:00', 'offset_date_time'],
            ['1979-05-27 07:32:00Z', 'offset_date_time'],
            ['1979-05-27t07:32:00z', 'offset_date_time'],
            ['1979-05-27T07:32:00+23:59', 'offset_date_time'],
            ['1979-05-27T07:32Z', 'offset_date_time'],
            ['1990-12-31T23:59:60Z', 'offset_date_time'],
            ['1979-05-27T07:32:00', 'local_date_time'],
            ['1979-05-27T00:32:00.999999', 'local_date_time'],
            ['1979-05-27 07:32:00', 'local_date_time'],
            ['1979-05-27T07:32', 'local_date_time'],
            ['1979-05-27', 'local_date'],
            ['0000-01-01', 'local_date'],
            ['9999-12-31', 'local_date'],
            ['2024-02-29', 'local_date'],
            ['2000-02-29', 'local_date'],
            ['07:32:00', 'local_time'],
            ['00:32:00.999999', 'local_time'],
            ['07:32', 'local_time'],
            ['23:59:59', 'local_time'],
            ['00:00:00', 'local_time'],
            ['1979-02-29', undefined],
            ['1900-02-29', undefined],
            ['1979-04-31', undefined],
            ['1979-13-01', undefined],
            ['1979-00-10', undefined],
            ['1979-05-00', undefined],
            ['1979-05-32', undefined],
            ['1979-5-027', undefined],
            ['1979-05-7', undefined],
            ['79-05-27', undefined],
            ['1979-+5-27', undefined],
            ['1979/05/27', undefined],
            ['1979/05-27', undefined],
            ['1979-05/27', undefined],
            ['1979-05-27x', undefined],
            ['1979-05-27T', undefined],
            ['1979-05-27Tnoon', undefined],
            ['1979-05-27  07:32:00', undefined],
            ['1979-05-27_07:32:00', undefined],
            ['abcdefghij', undefined],
            ['24:00:00', undefined],
            ['24:00', undefined],
            ['07:60:00', undefined],
            ['07:32:61', undefined],
            ['7:32:00', undefined],
            ['07:3:00', undefined],
            ['07:32:000', undefined],
            ['07:32:00.', undefined],
            ['07:32.5', undefined],
            ['07:32:00.5x', undefined],
            ['07', undefined],
            ['07-32', undefined],
            ['07:32-00', undefined],
            ['ab:cd', undefined],
            ['07:32:00:00', undefined],
            ['07:32:00Z', undefined],
            ['07:32:00+01:00', undefined],
            ['1979-05-27T07:32:00-0700', undefined],
            ['1979-05-27T07:32:00-07', undefined],
            ['1979-05-27T07:32:00+24:00', undefined],
            ['1979-05-27T07:32:00+08:60', undefined],
            ['1979-05-27T07:32:00 08:00', undefined],
            ['1979-05-27T07:32:00ZZ', undefined],
            ['1979-05-27TZ', undefined],
            ['0７:32:00', undefined],
        ]);
    });
});
