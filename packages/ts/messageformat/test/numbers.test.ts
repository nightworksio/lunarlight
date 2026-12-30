// The options of the functions of numbers that the vectors do not ask: each answered as the Rust
// crate answers it.
import { expect, test } from 'vitest';

import { Formatter, Message } from '../src/index.ts';

const FORMATTER = new Formatter('en');

/** What `message` is written as, and the kinds of its errors. */
function formatted(message: string): [string, string[]] {
    const done = FORMATTER.format(Message.parse(message), {});
    return [done.toString(), done.errors().map(({ kind }) => kind)];
}

test('each increment is one there is', () => {
    const increments = ['20', '200', '500', '1000', '2000', '2500', '5000'];
    expect(
        increments.map((increment) =>
            formatted(`{1234.5678 :number roundingIncrement=${increment}}`),
        ),
    ).toEqual([
        ['1,234.56', []],
        ['1,234.6', []],
        ['1,234.5', []],
        ['1,235', []],
        ['1,234', []],
        ['1,235', []],
        ['1,235', []],
    ]);
});

test('each way of grouping is one there is', () => {
    const groupings = ['auto', 'always', 'min2', 'never'];
    expect(
        groupings.map((grouping) => formatted(`{1234 :number useGrouping=${grouping}}`)),
    ).toEqual([
        ['1,234', []],
        ['1,234', []],
        ['1234', []],
        ['1234', []],
    ]);
    expect(formatted('{1234 :number useGrouping=bad}')).toEqual(['1,234', ['bad_option']]);
});

test('an option that cannot be read is not given on', () => {
    expect(formatted('.local $x = {1 :number roundingMode=bad} {{{$x :number}}}')).toEqual([
        '1',
        ['bad_option'],
    ]);
    const twice =
        '.local $s = {|plural|} .local $y = {1 :number select=$s} .local $z = {$y :number}';
    expect(formatted(`${twice} {{{$z}}}`)).toEqual(['1', ['bad_option']]);
});

test('an integer is rounded with no digits after its point, and does not know of them', () => {
    expect(formatted('{7 :integer roundingIncrement=5}')).toEqual(['5', []]);
    expect(formatted('{1 :integer minimumSignificantDigits=3}')).toEqual(['1', []]);
    const given = '.local $x = {2 :integer maximumFractionDigits=0}';
    expect(formatted(`${given} {{{$x :number roundingIncrement=5}}}`)).toEqual(['2', []]);
});

test('a percent does not know of digits before its point', () => {
    expect(formatted('{0.05 :percent minimumIntegerDigits=3}')).toEqual(['5%', []]);
});

test('more precision takes the position further down, and less the one further up', () => {
    const cases = [
        ['maximumSignificantDigits=4 minimumSignificantDigits=4', '1.500', '1.5'],
        ['minimumFractionDigits=2 maximumSignificantDigits=4', '1.50', '1.5'],
        [
            'minimumFractionDigits=2 maximumFractionDigits=2 maximumSignificantDigits=4',
            '1.5',
            '1.50',
        ],
    ];
    for (const [options, more, less] of cases) {
        expect([
            formatted(`{1.5 :number ${String(options)} roundingPriority=morePrecision}`)[0],
            formatted(`{1.5 :number ${String(options)} roundingPriority=lessPrecision}`)[0],
        ]).toEqual([more, less]);
    }
});

test('an exact number chooses by itself alone, and another by its category too', () => {
    const match = '.match $n one {{one}} two {{two}} * {{other}}';
    expect(formatted(`.local $n = {1 :number select=exact} ${match}`)).toEqual(['other', []]);
    expect(formatted(`.local $n = {1 :number} ${match}`)).toEqual(['one', []]);
    expect(formatted(`.local $n = {2 :number select=ordinal} ${match}`)).toEqual(['two', []]);
});

test('a zero with an exponent is a number, and one past the bounds of ICU4X is none', () => {
    expect(formatted('{0e1 :number} {10e32767 :number}')).toEqual([
        '0 ⁨{|10e32767|}⁩',
        ['bad_operand'],
    ]);
});
