import { expect, test } from 'vitest';

import { Decimal } from '../src/number.ts';

function number(text: string): Decimal {
    const read = Decimal.read(text);
    if (read === undefined) {
        throw new Error(`${text} is no number`);
    }
    return read;
}

/** Whether `one` and `other` are one number, written one way: the same sign, digits and value. */
function written(one: Decimal, other: Decimal): boolean {
    return (
        one.compare(other) === 0 &&
        one.precision() === other.precision() &&
        one.isNegative() === other.isNegative()
    );
}

test('a number is written one way however it was spelled', () => {
    for (const [one, other] of [
        ['1', '1.0'],
        ['1', '1e0'],
        ['100', '1e2'],
        ['100', '1.00E+2'],
        ['0.5', '5e-1'],
        ['0', '-0'],
        ['0', '0.000e7'],
        ['-12.5', '-1250e-2'],
        ['007', '7'],
    ] as const) {
        expect(written(number(one), number(other)), `${one} ${other}`).toBe(true);
    }
    expect(number('-0').isNegative()).toBe(false);
    expect(number('-1').isNegative()).toBe(true);
    expect(number('0.0').isZero()).toBe(true);
    expect(number('0.1').isZero()).toBe(false);
});

test('a text without a digit is no number', () => {
    for (const text of ['', '-', '.', 'e5', '-.e1']) {
        expect(Decimal.read(text), text).toBeUndefined();
    }
    expect(Decimal.read('.5')).toBeDefined();
    expect(Decimal.written('1.50').compare(Decimal.written('1.5'))).toBe(0);
    expect(() => Decimal.written('-')).toThrow(RangeError);
});

test('a whole number is one whatever its spelling', () => {
    for (const whole of ['0', '1', '1.0', '1e3', '12.50e1', '-3', '1e400', '0.0']) {
        expect(number(whole).isInteger(), whole).toBe(true);
    }
    for (const fraction of ['0.5', '1.01', '1e-1', '12.5', '-0.25']) {
        expect(number(fraction).isInteger(), fraction).toBe(false);
    }
});

test('numbers compare as numbers', () => {
    const ascending = [
        '-1e400',
        '-2',
        '-1.5',
        '-1',
        '-0.5',
        '0',
        '1e-400',
        '0.1',
        '0.125',
        '1',
        '1.0001',
        '2',
        '10',
        '1e400',
    ];
    for (const [at, low] of ascending.entries()) {
        for (const [other, high] of ascending.entries()) {
            expect(Math.sign(number(low).compare(number(high))), `${low} ${high}`).toBe(
                Math.sign(at - other),
            );
        }
    }
    expect(number('2.0').compare(number('2'))).toBe(0);
    expect(number('-0').compare(number('0'))).toBe(0);
});

test('an exponent past the furthest is held there', () => {
    expect(written(number('1e99999999999999999999'), number('1e1000000000000000'))).toBe(true);
    expect(written(number('1e-99999999999999999999'), number('1e-1000000000000000'))).toBe(true);
    expect(number('1e1000000000000000').compare(number('1e999999999999999'))).toBeGreaterThan(0);
});

test('a count is a whole number that is not negative', () => {
    expect(number('0').count()).toBe(0);
    expect(number('2.0').count()).toBe(2);
    expect(number('1e3').count()).toBe(1000);
    expect(number('1e19').count()).toBe(1e19);
    expect(number('18446744073709551616').count()).toBeGreaterThan(Number.MAX_SAFE_INTEGER);
    expect(number('1e30').count()).toBe(Number.MAX_VALUE);
    expect(number('-1').count()).toBeUndefined();
    expect(number('1.5').count()).toBeUndefined();
    expect(number('-0').count()).toBe(0);
});

test('a multiple is divided exactly', () => {
    for (const [value, divisor] of [
        ['10', '2'],
        ['4.5', '1.5'],
        ['0.0075', '0.0001'],
        ['0.3', '0.1'],
        ['12391239123', '1e-8'],
        ['0', '7'],
        ['1e400', '5'],
        ['-6', '3'],
        ['1e18', '1e17'],
        ['123456789e9', '123456789'],
        // Ten to an odd power: each bit of the power counts, the lowest too.
        ['1e3', '8'],
    ] as const) {
        expect(number(value).isMultipleOf(number(divisor)), `${value} ${divisor}`).toBe(true);
    }
    for (const [value, divisor] of [
        ['7', '2'],
        ['35', '1.5'],
        ['0.00751', '0.0001'],
        ['1e308', '0.123456789'],
        ['0.5', '1'],
        ['1e-400', '1'],
        ['1e400', '3'],
        ['11', '10'],
    ] as const) {
        expect(number(value).isMultipleOf(number(divisor)), `${value} ${divisor}`).toBe(false);
    }
    expect(number('7').isMultipleOf(Decimal.zero())).toBe(false);
    expect(number('0.0001').precision()).toBe(1);
    expect(number('123.456').precision()).toBe(6);
});

test('a number costs its significant digits, and zero one', () => {
    expect(number('123.456').cost()).toBe(6);
    expect(number('1000').cost()).toBe(1);
    expect(number('-0.05').cost()).toBe(1);
    expect(number('0').cost()).toBe(1);
    expect(number('0.000').cost()).toBe(1);
});

test('what follows a number is not read as an exponent but after an e', () => {
    expect(number('5x3').compare(number('5'))).toBe(0);
    expect(number('5e3').compare(number('5000'))).toBe(0);
    expect(() => Decimal.written('-')).toThrow(new RangeError('"-" writes no number'));
});

test('a multiple is found whatever the exponents of the two numbers', () => {
    for (const [value, divisor, multiple] of [
        ['0', '10', true],
        ['1', '0.5', true],
        ['1', '0.3', false],
        ['100', '8', false],
        ['1000', '8', true],
        ['30', '6', true],
        ['20', '6', false],
    ] as const) {
        expect(number(value).isMultipleOf(number(divisor)), `${value} ${divisor}`).toBe(multiple);
    }
});

test('numbers with the same lead compare by their digits', () => {
    expect(number('12').compare(number('13'))).toBe(-1);
    expect(number('13').compare(number('12'))).toBe(1);
    expect(number('12').compare(number('12.0'))).toBe(0);
});
