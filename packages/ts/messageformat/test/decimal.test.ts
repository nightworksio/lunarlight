// The digits a number is rounded to and written with, which are ICU4X's: the vectors ask few of
// the modes and increments.
import { describe, expect, test } from 'vitest';

import { Decimal, type Mode } from '../src/decimal.ts';

function read(text: string): Decimal {
    const number = Decimal.number(text);
    if (number === undefined) {
        throw new Error(`${text} is no number`);
    }
    return number;
}

const ROUNDING: readonly (readonly [string, string, number, Mode, number, string])[] = [
    ['half even, down to the even digit', '1.25', -1, 'halfEven', 1, '1.2'],
    ['half even, up to the even digit', '1.35', -1, 'halfEven', 1, '1.4'],
    ['half expand', '1.25', -1, 'halfExpand', 1, '1.3'],
    ['half trunc', '1.25', -1, 'halfTrunc', 1, '1.2'],
    ['half trunc above half', '1.251', -1, 'halfTrunc', 1, '1.3'],
    ['half trunc, half above an odd digit', '1.35', -1, 'halfTrunc', 1, '1.3'],
    ['half even above half', '1.26', -1, 'halfEven', 1, '1.3'],
    ['half even below half, after an odd digit', '1.31', -1, 'halfEven', 1, '1.3'],
    ['expand at the first digit', '1.5', 0, 'expand', 1, '2'],
    ['expand above the first digit to its ten', '7', 1, 'expand', 1, '10'],
    ['expand', '1.21', -1, 'expand', 1, '1.3'],
    ['trunc', '1.29', -1, 'trunc', 1, '1.2'],
    ['ceil below zero', '-1.21', -1, 'ceil', 1, '-1.2'],
    ['ceil', '1.21', -1, 'ceil', 1, '1.3'],
    ['floor below zero', '-1.21', -1, 'floor', 1, '-1.3'],
    ['floor', '1.29', -1, 'floor', 1, '1.2'],
    ['half ceil below zero', '-1.25', -1, 'halfCeil', 1, '-1.2'],
    ['half ceil', '1.25', -1, 'halfCeil', 1, '1.3'],
    ['half floor below zero', '-1.25', -1, 'halfFloor', 1, '-1.3'],
    ['half floor', '1.25', -1, 'halfFloor', 1, '1.2'],
    ['a carry through every digit', '9.99', -1, 'expand', 1, '10.0'],
    ['a carry into one digit', '1.99', -1, 'expand', 1, '2.0'],
    ['to the hundreds', '1234', 2, 'halfExpand', 1, '1200'],
    ['above the first digit, up', '0.007', -1, 'expand', 1, '0.1'],
    ['above the first digit, down', '0.007', -1, 'trunc', 1, '0.0'],
    ['zero', '0', -2, 'expand', 25, '0.00'],
    ['rounded already', '1.2', -1, 'expand', 1, '1.2'],
    ['by 2, below half', '1.23', -1, 'halfExpand', 2, '1.2'],
    ['by 2, half to the even multiple below', '1.3', -1, 'halfEven', 2, '1.2'],
    ['by 2, half to the even multiple above', '1.1', -1, 'halfEven', 2, '1.2'],
    ['by 2, above half', '1.31', -1, 'halfTrunc', 2, '1.4'],
    ['by 2, expand', '1.35', -1, 'expand', 2, '1.4'],
    ['by 2, expand with a carry', '1.95', -1, 'expand', 2, '2.0'],
    ['by 2, trunc', '1.35', -1, 'trunc', 2, '1.2'],
    ['by 2, rounded already', '1.4', -1, 'expand', 2, '1.4'],
    ['by 2, an odd last digit', '1.3', -1, 'expand', 2, '1.4'],
    ['by 2, above the first digit', '0.007', -1, 'expand', 2, '0.2'],
    ['by 5, below half', '1.23', -1, 'halfExpand', 5, '1.0'],
    ['by 5, half to the even multiple below', '1.25', -1, 'halfEven', 5, '1.0'],
    ['by 5, half to the even multiple above', '1.75', -1, 'halfEven', 5, '2.0'],
    ['by 5, above half', '1.4', -1, 'halfExpand', 5, '1.5'],
    ['by 5, below half past five', '1.61', -1, 'halfExpand', 5, '1.5'],
    ['by 5, rounded at five, expand', '1.5', -1, 'expand', 5, '1.5'],
    ['by 5, rounded far above', '1.4', -2, 'expand', 5, '1.40'],
    ['by 5, expand from five', '1.55', -1, 'expand', 5, '2.0'],
    ['by 5, trunc from five', '1.55', -1, 'trunc', 5, '1.5'],
    ['by 5, expand to five', '1.2', -1, 'expand', 5, '1.5'],
    ['by 5, expand to ten', '1.6', -1, 'expand', 5, '2.0'],
    ['by 5, trunc to five', '1.6', -1, 'trunc', 5, '1.5'],
    ['by 5, trunc to zero', '1.4', -1, 'trunc', 5, '1.0'],
    ['by 5, rounded already', '1.5', -1, 'trunc', 5, '1.5'],
    ['by 5, above the first digit', '0.007', -1, 'expand', 5, '0.5'],
    ['by 25, below half', '1.3', -2, 'halfExpand', 25, '1.25'],
    ['by 25, above half', '1.38', -2, 'halfExpand', 25, '1.50'],
    ['by 25, half, and above it a digit further', '1.126', -2, 'halfTrunc', 25, '1.25'],
    ['by 25, expand from 75 and more', '1.751', -2, 'expand', 25, '2.00'],
    ['by 25, expand one digit to a quarter', '7', 0, 'expand', 25, '25'],
    ['by 25, trunc a digit after the quarter', '1.37', -2, 'trunc', 25, '1.25'],
    ['by 25, trunc one digit at the first', '7', 0, 'trunc', 25, '0'],
    ['by 2, trunc above the first digit', '0.007', -1, 'trunc', 2, '0.0'],
    ['by 5, trunc above the first digit', '0.007', -1, 'trunc', 5, '0.0'],
    ['by 25, trunc above the first digit', '0.007', -2, 'trunc', 25, '0.00'],
    ['by 25, half to the even multiple above', '1.375', -2, 'halfEven', 25, '1.50'],
    ['by 25, half to the even multiple below', '1.125', -2, 'halfEven', 25, '1.00'],
    ['by 25, half at 87.5', '1.875', -2, 'halfEven', 25, '2.00'],
    ['by 25, half at 62.5', '1.625', -2, 'halfEven', 25, '1.50'],
    ['by 25, expand to 25', '1.1', -2, 'expand', 25, '1.25'],
    ['by 25, expand to 50', '1.3', -2, 'expand', 25, '1.50'],
    ['by 25, expand to 75', '1.6', -2, 'expand', 25, '1.75'],
    ['by 25, expand to 100', '1.8', -2, 'expand', 25, '2.00'],
    ['by 25, expand with a carry through every digit', '9.8', -2, 'expand', 25, '10.00'],
    ['by 25, expand from one digit', '0.07', -2, 'expand', 25, '0.25'],
    ['by 25, expand from above the first digit', '0.007', -2, 'expand', 25, '0.25'],
    ['by 25, trunc to zero', '1.2', -2, 'trunc', 25, '1.00'],
    ['by 25, trunc to 25', '1.3', -2, 'trunc', 25, '1.25'],
    ['by 25, trunc to 50', '1.6', -2, 'trunc', 25, '1.50'],
    ['by 25, trunc to 75', '1.8', -2, 'trunc', 25, '1.75'],
    ['by 25, trunc from one digit', '0.07', -2, 'trunc', 25, '0.00'],
    ['by 25, rounded at 25', '1.25', -2, 'expand', 25, '1.25'],
    ['by 25, rounded at 75', '1.75', -2, 'expand', 25, '1.75'],
    ['by 25, rounded at 50', '1.5', -2, 'expand', 25, '1.50'],
    ['by 25, rounded far above', '3', -2, 'expand', 25, '3.00'],
    ['by 25, not rounded at 50', '1.45', -2, 'expand', 25, '1.50'],
    ['by 25, not rounded at a multiple of ten', '1.4', -2, 'expand', 25, '1.50'],
];

describe('a number is rounded as ICU4X rounds it', () => {
    test.each(ROUNDING)('%s', (_, number, position, mode, increment, rounded) => {
        const decimal = read(number);
        decimal.round(position, mode, increment);
        expect(decimal.toString()).toBe(rounded);
    });
});

test('a number with too many digits is none', () => {
    expect(Decimal.number(`1${'0'.repeat(400)}`)).toBeUndefined();
    expect(Decimal.number(`1${'0'.repeat(399)}`)).toBeDefined();
    expect(Decimal.number(`0.${'0'.repeat(400)}1`)).toBeUndefined();
    expect(Decimal.number('1'.repeat(32769))).toBeUndefined();
    expect(Decimal.number(`0.${'1'.repeat(32769)}`)).toBeUndefined();
    expect(Decimal.number('1e40000')).toBeUndefined();
    expect(Decimal.number(`0.${'0'.repeat(399)}1`)?.toString()).toBe(`0.${'0'.repeat(399)}1`);
    expect(Decimal.number('01')).toBeUndefined();
    expect(Decimal.number('1e3')?.toString()).toBe('1000');
    expect(Decimal.number('12e-4')?.toString()).toBe('0.0012');
    expect(Decimal.number('1.5e+1')?.toString()).toBe('15');
    expect(Decimal.number('1E3')?.toString()).toBe('1000');
});

test('a number with an exponent keeps the zeros written after its digits, as ICU4X does', () => {
    expect(Decimal.number('1.50e1')?.toString()).toBe('15.0');
    expect(Decimal.number('0.150e1')?.toString()).toBe('1.5');
});

test('a zero is read without its exponent, as ICU4X reads it', () => {
    expect(['0e1', '0.00e5', '-0e1', '0e99999999999'].map((text) => read(text).toString())).toEqual(
        ['0', '0.00', '-0', '0'],
    );
});

test('a position past the 16 bits ICU4X holds it in is no number', () => {
    const zeros = (count: number) => '0'.repeat(count);
    expect(Decimal.number(`0.${zeros(32767)}1e32767`)?.toString()).toBe('0.1');
    expect(Decimal.number(`0.${zeros(32768)}1e32767`)).toBeUndefined();
    expect(Decimal.number(`0.${zeros(32767)}1e32768`)).toBeUndefined();
    expect(Decimal.number(`1.${zeros(32767)}e-1`)?.toString()).toBe('0.1');
    expect(Decimal.number(`1.${zeros(32768)}e-1`)).toBeUndefined();
    expect(Decimal.number('10e32767')).toBeUndefined();
    expect(Decimal.number('0.01e-32767')).toBeUndefined();
});

test('a whole number is read with no bound', () => {
    expect(['0', '-0', '7', '-5', '120'].map((text) => Decimal.integer(text).toString())).toEqual([
        '0',
        '-0',
        '7',
        '-5',
        '120',
    ]);
    // Its zeros at the end are no digits: 150 is half way between 100 and 200.
    const number = Decimal.integer('150');
    number.round(2, 'halfTrunc', 1);
    expect(number.toString()).toBe('100');
});

test('zero starts and ends at the ones', () => {
    expect([read('0').start(), read('0').end()]).toEqual([0, 0]);
    const moved = read('0.0');
    moved.multiplyPow10(2);
    expect([moved.start(), moved.end(), moved.toString()]).toEqual([0, 0, '000']);
    const truncated = read('0.12');
    truncated.round(-1, 'trunc', 2);
    expect([truncated.start(), truncated.toString()]).toEqual([0, '0.0']);
    const zero = read('0');
    zero.round(1, 'expand', 1);
    expect(zero.toString()).toBe('0');
});

test('the zeros a rounding leaves at the end are no digits', () => {
    const number = read('1.2');
    number.round(-2, 'trunc', 25);
    expect([number.toString(), number.shortest()]).toEqual(['1.00', '1']);
});

test('a float is written as Rust writes it', () => {
    expect(Decimal.float(Infinity)).toBeUndefined();
    expect(Decimal.float(NaN)).toBeUndefined();
    expect(Decimal.float(0)?.toString()).toBe('0');
    expect(Decimal.float(-0)?.toString()).toBe('-0');
    expect(Decimal.float(100)?.toString()).toBe('100');
    expect(Decimal.float(0.1)?.toString()).toBe('0.1');
    expect(Decimal.float(1.5)?.toString()).toBe('1.5');
    expect(Decimal.float(-1.5)?.toString()).toBe('-1.5');
    expect(Decimal.float(1e-4)?.toString()).toBe('0.0001');
    expect(Decimal.float(1e20)?.toString()).toBe('100000000000000000000');
    expect(Decimal.float(0.1 + 0.2)?.toString()).toBe('0.30000000000000004');
    expect(Decimal.float(Number.MAX_VALUE)?.toString()).toBe(`17976931348623157${'0'.repeat(292)}`);
    expect(Decimal.float(1e21)?.toString()).toBe(`1${'0'.repeat(21)}`);
    expect(Decimal.float(-1.5e-7)?.toString()).toBe('-0.00000015');
    expect(Decimal.float(-Infinity)).toBeUndefined();
});

test('a number is moved by powers of ten', () => {
    const number = read('1.5');
    number.multiplyPow10(2);
    expect(number.toString()).toBe('150');
    number.multiplyPow10(-3);
    expect(number.toString()).toBe('0.150');
    number.multiplyPow10(0);
    expect(number.toString()).toBe('0.150');
    const zero = read('0.0');
    zero.multiplyPow10(1);
    expect(zero.toString()).toBe('00');
});

test('zeros are written and left out', () => {
    const number = read('12.50');
    number.padStart(4);
    expect(number.toString()).toBe('0012.50');
    number.padStart(0);
    number.trimEnd();
    expect(number.toString()).toBe('0012.5');
    number.padEnd(-3);
    expect(number.toString()).toBe('0012.500');
    number.padEnd(1);
    number.trimEndIfInteger();
    expect(number.toString()).toBe('0012.500');
    const whole = read('12.00');
    whole.trimEndIfInteger();
    expect(whole.toString()).toBe('12');
    expect(read('12.5').rounded().toString()).toBe('13');
    expect(read('12.5').shortest()).toBe('12.5');
    expect(Decimal.integer('7').isZero()).toBe(false);
    expect(Decimal.integer('-0').isZero()).toBe(true);
});

test('the sign is shown as it is asked', () => {
    const shown = Object.fromEntries(
        (['auto', 'always', 'exceptZero', 'negative', 'never'] as const).map((display) => [
            display,
            ['-1', '1', '0', '-0'].map((text) => {
                const number = read(text);
                number.signDisplay(display);
                return number.toString();
            }),
        ]),
    );
    expect(shown).toEqual({
        auto: ['-1', '1', '0', '-0'],
        always: ['-1', '+1', '+0', '-0'],
        exceptZero: ['-1', '+1', '0', '0'],
        negative: ['-1', '1', '0', '0'],
        never: ['1', '1', '0', '0'],
    });
    // A sign shown again is shown as the number has it, whatever was shown before.
    const again = read('1');
    again.signDisplay('always');
    again.signDisplay('auto');
    expect(again.toString()).toBe('1');
});

test('a number is added to as a 128-bit integer', () => {
    const most = '170141183460469231731687303715884105727';
    expect(read('1.5').plus(2)?.toString()).toBe('3.5');
    expect(read('1.5').plus(-2)?.toString()).toBe('-0.5');
    expect(read('1.5').plus(0)?.toString()).toBe('1.5');
    expect(read('-1.5').plus(3)?.toString()).toBe('1.5');
    expect(read('-5').plus(5)?.toString()).toBe('0');
    expect(read(`0.${'0'.repeat(38)}1`).plus(1)).toBeUndefined();
    expect(read(`0.${'0'.repeat(37)}1`).plus(1)).toBeDefined();
    expect(read(`0.${'0'.repeat(38)}1`).plus(0)).toBeUndefined();
    expect(read(most).plus(0)?.toString()).toBe(most);
    expect(read(most).plus(1)).toBeUndefined();
    expect(read(`-${most}`).plus(-1)?.toString()).toBe(`-${BigInt(most) + 1n}`);
    expect(read(`-${most}`).plus(-2)).toBeUndefined();
    expect(read(`1${most}`).plus(-1)).toBeUndefined();
    expect(read(`1.${'0'.repeat(23)}`).plus(Number.MAX_SAFE_INTEGER)).toBeUndefined();
});
