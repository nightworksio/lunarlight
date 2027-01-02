// What the vectors do not ask of a formatter: the values JavaScript gives it, the application's
// functions, and its refusals.
import { TagError } from '@nightworksio/lunarlight-locale';
import { describe, expect, test } from 'vitest';

import {
    type Answer,
    type Call,
    Formatter,
    FunctionError,
    type FunctionErrorKind,
    type Functions,
    type Input,
    Message,
    type MessageFunction,
    MessageNumber,
    type Value,
} from '../src/index.ts';

const FSI = '\u2068';
const PDI = '\u2069';

function written(
    formatter: Formatter,
    message: string,
    values: Record<string, Value> = {},
): string {
    return formatter.format(Message.parse(message), values).toString();
}

function places(
    formatter: Formatter,
    message: string,
    values: Record<string, Value> = {},
): unknown {
    return formatter
        .format(Message.parse(message), values)
        .errors()
        .map(({ kind, start, end }) => [kind, start, end]);
}

test('a value is what JavaScript gives', () => {
    const formatter = new Formatter('en');
    expect(written(formatter, '{$a} {$b} {$c}', { a: 7, b: 1.5, c: 'text' })).toBe(
        `7 1.5 ${FSI}text${PDI}`,
    );
    const plain = new Formatter('en', { isolate: false });
    expect(
        written(plain, '{$a} {$b} {$c} {$d}', {
            a: MessageNumber.of('1.0'),
            b: -0,
            c: 'x',
            d: 12n,
        }),
    ).toBe('1 -0 x 12');
    expect(written(plain, '{$a :icu:list}', { a: ['a', 'b', 'c'] })).toBe('a, b, and c');
    expect(written(plain, '{$a} {$a :string}', { a: ['a', 'b'] })).toBe('a and b {$a}');
    expect(written(plain, '{$a :number}', { a: MessageNumber.of('1.50') })).toBe('1.5');
    expect(written(plain, '{$a}', { a: 10n ** 399n })).toBe(`1${',000'.repeat(133)}`);
    expect(() => written(plain, '{$a}', { a: 10n ** 400n })).toThrow(
        new RangeError(`1${'0'.repeat(400)} is not a number a message is given`),
    );
});

test('a name is in its one form', () => {
    const formatter = new Formatter('en', { isolate: false });
    expect(written(formatter, '{$é}', { é: 'both' })).toBe('both');
    expect(written(formatter, '{$a}')).toBe('{$a}');
    expect(formatter.format(Message.parse('{0}', 'mf1'), { 0: 'zero' }).toString()).toBe('zero');
});

test('isolation is asked, or the syntax’s', () => {
    const mf2 = Message.parse('{$a}');
    const mf1 = Message.parse('{a}', 'mf1');
    const isolated = `${FSI}x${PDI}`;
    expect(new Formatter('en').format(mf2, { a: 'x' }).toString()).toBe(isolated);
    expect(new Formatter('en').format(mf1, { a: 'x' }).toString()).toBe('x');
    expect(new Formatter('en', { isolate: false }).format(mf2, { a: 'x' }).toString()).toBe('x');
    expect(new Formatter('en', { isolate: true }).format(mf1, { a: 'x' }).toString()).toBe(
        isolated,
    );
});

test('a formatted message has its parts and errors', () => {
    const formatted = new Formatter('en').format(Message.parse('Hi {$name} {#b}{$gone}{/b}'), {
        name: 'Ana',
    });
    expect(formatted.toString()).toBe(`Hi ${FSI}Ana${PDI} ${FSI}{$gone}${PDI}`);
    expect(formatted.parts()).toEqual([
        'Hi ',
        { isolate: FSI },
        { value: 'Ana' },
        { isolate: PDI },
        ' ',
        { open: 'b' },
        { isolate: FSI },
        { fallback: '$gone' },
        { isolate: PDI },
        { close: 'b' },
    ]);
    expect(formatted.errors().map(({ kind, start, end }) => [kind, start, end])).toEqual([
        ['unresolved_variable', 15, 22],
    ]);
});

test('markup has its id and options, and no direction', () => {
    const formatter = new Formatter('en', { isolate: false });
    const formatted = formatter.format(Message.parse('{#a href=$u u:id=x u:dir=rtl}x{/a}{#br/}'), {
        u: 'https://example.com',
    });
    expect(formatted.parts()).toEqual([
        { open: 'a', id: 'x', options: { href: 'https://example.com' } },
        'x',
        { close: 'a' },
        { standalone: 'br' },
    ]);
    expect(formatted.errors().map(({ kind }) => kind)).toEqual(['bad_option']);
    // Its options are in the order of their names, as in every language.
    const [part] = formatter.format(Message.parse('{#a z=1 b=2 é=3 a=4/}')).parts();
    expect(JSON.stringify(part)).toBe(
        '{"standalone":"a","options":{"a":"4","b":"2","z":"1","é":"3"}}',
    );
});

test('a direction is asked of a value, or is the locale’s', () => {
    const formatter = new Formatter('ar');
    expect(formatter.format(Message.parse('{|x| :string u:dir=ltr u:id=v}')).parts()).toEqual([
        { isolate: '\u2066' },
        { direction: 'ltr', id: 'v', value: 'x' },
        { isolate: PDI },
    ]);
    expect(written(formatter, '{|x| :string u:dir=auto}')).toBe(`${FSI}x${PDI}`);
    expect(written(formatter, '{|x| :string u:dir=rtl}')).toBe(`\u2067x${PDI}`);
    expect(places(formatter, '{|x| :string u:dir=up}')).toEqual([['bad_option', 0, 22]]);
    expect(written(formatter, '{|x| :string u:dir=inherit}')).toBe(`${FSI}x${PDI}`);
    expect(written(formatter, '{$n}', { n: 5 })).toBe(`\u{2067}5${PDI}`);
    expect(written(new Formatter('en'), '{$n}', { n: 5 })).toBe('5');
    expect(written(new Formatter('ar-Latn'), '{$n}', { n: 5 })).toBe('5');
    expect(written(new Formatter('he-IL'), '{$n}', { n: 5 })).toBe(`\u{2067}5${PDI}`);
});

describe('a value a message takes not is refused', () => {
    test.each([
        [
            'a boolean',
            true,
            TypeError,
            'a value of a message is a number, a bigint, a string, a MessageNumber or a list of strings',
        ],
        [
            'nothing',
            undefined,
            TypeError,
            'a value of a message is a number, a bigint, a string, a MessageNumber or a list of strings',
        ],
        ['a list of other than strings', [1], TypeError, 'a list of strings was expected'],
        ['infinity', Infinity, RangeError, 'inf is not a number a message is given'],
        ['below infinity', -Infinity, RangeError, '-inf is not a number a message is given'],
        ['no number', NaN, RangeError, 'NaN is not a number a message is given'],
    ] as const)('%s', (_, value, kind, message) => {
        expect(() =>
            new Formatter('en').format(Message.parse('{$a}'), { a: value as unknown as Value }),
        ).toThrow(new kind(message));
    });
});

test('a locale that is no tag is refused', () => {
    expect(() => new Formatter('')).toThrow(TagError);
});

test('a function of the application’s is called by its name', () => {
    const asked: Call[] = [];
    const price = (call: Call): Answer => {
        asked.push(call);
        const value = call.operand?.value;
        expect(value).toBeInstanceOf(MessageNumber);
        return {
            value: MessageNumber.of(`${String(value)}0`),
            text: `EUR ${String(value)}`,
            options: { currency: { value: 'EUR' } },
            direction: 'ltr',
            errors: [],
        };
    };
    const formatter = new Formatter('nl', { isolate: false, functions: { 'shop:price': price } });
    const message = Message.parse(
        '.local $p = {$n :number}\n.local $q = {$p :shop:price}\n.match $q\npriced {{{$q} {$n :shop:none}}}\n* {{none}}',
    );
    const formatted = formatter.format(message, { n: 1.5, x: 'y' });
    expect(formatted.toString()).toBe('none');
    expect(formatted.errors().map(({ kind, start, end }) => [kind, start, end])).toEqual([
        ['bad_selector', 61, 63],
    ]);
    const [call] = asked;
    expect(asked).toHaveLength(1);
    expect(call?.locale).toBe('nl');
    expect(call?.options).toEqual({});
    expect(call?.variable).toEqual([]);
    expect(Object.keys(call?.operand ?? {})).toEqual(['value', 'options']);
    expect(call?.operand?.value.toString()).toBe('1.5');
    expect(call?.operand?.options).toEqual({});
    const unknown = formatter.format(Message.parse('{$n :shop:none}'), { n: 1 });
    expect(unknown.errors().map(({ kind }) => kind)).toEqual(['unknown_function']);
});

test('a function that selects is asked of with the keys of its variants', () => {
    const keys: (readonly string[])[] = [];
    const values: Input[] = [];
    const locales: string[] = [];
    const gender: MessageFunction = {
        format: (call) => ({ value: call.operand?.value ?? '', text: 'x', selects: true }),
        select(value, offered, locale) {
            values.push(value);
            keys.push(offered);
            locales.push(locale);
            return value.value === 'f'
                ? { matches: ['f', 'x'], bad: ['é'] }
                : { matches: ['x', 'f'] };
        },
    };
    const formatter = new Formatter('en', { isolate: false, functions: { 'shop:gender': gender } });
    const message =
        '.local $g = {$who :shop:gender}\n.match $g $g\nf é {{fé}}\nx * {{x}}\nf * {{f}}\n* * {{other}}';
    const chosen = formatter.format(Message.parse(message), { who: 'f' });
    expect(chosen.toString()).toBe('f');
    expect(chosen.errors().map(({ kind, start, end }) => [kind, start, end])).toEqual([
        ['bad_variant_key', 45, 57],
    ]);
    expect(keys).toEqual([['f', 'x'], ['é']]);
    expect(locales).toEqual(['en', 'en']);
    expect(values[0]).toEqual({ value: 'f', options: {} });
    expect(formatter.format(Message.parse(message), { who: 'm' }).toString()).toBe('x');
});

test('a function answers text alone for a value that selects nothing', () => {
    const functions: Functions = { 'shop:name': () => 'Ada' };
    const formatter = new Formatter('en', { isolate: false, functions });
    expect(written(formatter, '{x :shop:name}')).toBe('Ada');
    const chosen = '.local $n = {x :shop:name}\n.match $n\nAda {{a}}\n* {{other}}';
    expect(places(formatter, chosen)).toEqual([['bad_selector', 34, 36]]);
});

test('a function is given the options a variable set, each as an operand is', () => {
    const asked: Call[] = [];
    const functions: Functions = {
        'a:b': (call) => {
            asked.push(call);
            return { value: 'v', text: { error: 'bad_operand' }, options: { b: { value: 'x' } } };
        },
    };
    const formatter = new Formatter('en', { isolate: false, functions });
    const formatted = formatter.format(Message.parse('{:a:b k=$v j=|w| i=$n}'), {
        v: 'value',
        n: 2,
    });
    expect(formatted.toString()).toBe('{:a:b}');
    expect(formatted.errors().map(({ kind, start, end }) => [kind, start, end])).toEqual([
        ['bad_operand', 0, 22],
    ]);
    expect(asked[0]?.operand).toBeUndefined();
    const options = asked[0]?.options ?? {};
    expect(Object.keys(options)).toEqual(['i', 'j', 'k']);
    expect(options['i']?.value).toBeInstanceOf(MessageNumber);
    expect(options['j']).toEqual({ value: 'w', options: {} });
    expect(options['k']).toEqual({ value: 'value', options: {} });
    expect(asked[0]?.variable).toEqual(['i', 'k']);
});

test('an option whose variable is no text is the function’s to refuse', () => {
    const formatter = new Formatter('en', { isolate: false });
    expect(places(formatter, '{|1| :number minimumFractionDigits=$l}', { l: ['a'] })).toEqual([
        ['bad_option', 0, 38],
    ]);
    expect(written(formatter, '{|1| :number minimumFractionDigits=$d}', { d: 2 })).toBe('1.00');
    expect(places(formatter, '{|1| :number minimumFractionDigits=$gone}')).toEqual([
        ['unresolved_variable', 13, 40],
        ['bad_option', 13, 40],
    ]);
    expect(places(formatter, '{x :string u:id=$l}{#b k=$l /}', { l: ['a'] })).toEqual([
        ['bad_option', 0, 19],
        ['bad_option', 23, 27],
    ]);
});

test('a function that fails says why', () => {
    const fails = (): never => {
        throw new FunctionError('bad_option');
    };
    const formatter = new Formatter('en', { isolate: false, functions: { 'a:b': fails } });
    expect(places(formatter, '{x :a:b}')).toEqual([['bad_option', 0, 8]]);
    expect(new FunctionError('bad_operand').message).toBe('bad_operand');
    expect(new FunctionError('bad_operand').name).toBe('FunctionError');
    expect(() => new FunctionError('syntax_error' as FunctionErrorKind)).toThrow(
        new RangeError('syntax_error is no kind of error a function gives'),
    );
});

test('what a function resolves to is given to the next', () => {
    const operands: unknown[] = [];
    const functions: Functions = {
        'a:first': (call) => {
            operands.push(call.operand);
            return {
                value: ['l', 'm'],
                text: { error: 'bad_operand' },
                options: { k: { value: 1n, options: { deep: { value: 'x' } } } },
                selects: true,
                direction: 'rtl',
                errors: ['bad_option'],
            };
        },
        'a:second': (call) => {
            operands.push(call.operand);
            return { value: 2, text: 'two' };
        },
    };
    const formatter = new Formatter('en', { isolate: false, functions });
    const formatted = formatter.format(
        Message.parse('.local $a = {x :a:first}\n{{{$a :a:second}}}'),
    );
    expect(formatted.toString()).toBe('two');
    const second = operands[1] as Input;
    expect(second.value).toEqual(['l', 'm']);
    expect(Object.keys(second.options)).toEqual(['k']);
    expect(second.options['k']?.value.toString()).toBe('1');
    expect(second.options['k']?.options).toEqual({ deep: { value: 'x', options: {} } });
});

test('a direction that is null is none', () => {
    const functions: Functions = { 'a:b': () => ({ value: 'x', text: 'y', direction: null }) };
    const formatted = new Formatter('en', { isolate: false, functions }).format(
        Message.parse('{x :a:b}'),
    );
    expect(formatted.parts()).toEqual([{ value: 'y' }]);
});

describe('an answer that is none is thrown once the message is written', () => {
    test.each([
        ['a number', 1, TypeError, 'a function answers text or what it resolved to'],
        ['a list', [], TypeError, 'a function answers text or what it resolved to'],
        ['nothing', null, TypeError, 'a function answers text or what it resolved to'],
        ['no value', { text: 'x' }, TypeError, 'a function resolves to a value'],
        [
            'a value of null',
            { value: null, text: 'x' },
            TypeError,
            'a function resolves to a value',
        ],
        [
            'options that are no object',
            { value: 1, text: 'x', options: 'x' },
            TypeError,
            'the options are an object of values',
        ],
        [
            'an option that is text alone',
            { value: 1, text: 'x', options: { a: 'b' } },
            TypeError,
            'an option is a value and its options',
        ],
        [
            'an option of no value',
            { value: 1, text: 'x', options: { a: { options: {} } } },
            TypeError,
            'an option is a value and its options',
        ],
        [
            'an option of a value of null',
            { value: 1, text: 'x', options: { a: { value: null } } },
            TypeError,
            'an option is a value and its options',
        ],
        [
            'an option the value of which a message takes not',
            { value: 1, text: 'x', options: { a: { value: true } } },
            TypeError,
            'a value of a message is a number, a bigint, a string, a MessageNumber or a list of strings',
        ],
        [
            'no text',
            { value: 1 },
            TypeError,
            'a function resolves to a text or the error that stops it',
        ],
        [
            'a text that is no text',
            { value: 1, text: 1 },
            TypeError,
            'a function resolves to a text or the error that stops it',
        ],
        [
            'an error with more',
            { value: 1, text: { error: 'bad_option', more: 1 } },
            TypeError,
            'a function resolves to a text or the error that stops it',
        ],
        [
            'no kind of error that stops it',
            { value: 1, text: { error: 'wrong' } },
            RangeError,
            'wrong is no kind of error a function gives',
        ],
        [
            'a syntax error that stops it',
            { value: 1, text: { error: 'syntax_error' } },
            RangeError,
            'syntax_error is no kind of error a function gives',
        ],
        [
            'no direction',
            { value: 1, text: 'x', direction: 'up' },
            RangeError,
            'up is no direction; it is ltr or rtl',
        ],
        [
            'errors that are no list',
            { value: 1, text: 'x', errors: 'bad_option' },
            TypeError,
            'a list of strings was expected',
        ],
        [
            'errors that are no text',
            { value: 1, text: 'x', errors: [1] },
            TypeError,
            'a list of strings was expected',
        ],
        [
            'no kind of errors',
            { value: 1, text: 'x', errors: ['too_many_calls'] },
            RangeError,
            'too_many_calls is no kind of error a function gives',
        ],
        [
            'a value a message takes not',
            { value: true, text: 'x' },
            TypeError,
            'a value of a message is a number, a bigint, a string, a MessageNumber or a list of strings',
        ],
        [
            'the value last',
            { value: true, text: 'x', direction: 'up' },
            RangeError,
            'up is no direction; it is ltr or rtl',
        ],
        [
            'a direction that is no text',
            { value: 1, text: 'x', direction: 5 },
            TypeError,
            'a direction is ltr or rtl',
        ],
        [
            'selects that is no boolean',
            { value: 1, text: 'x', selects: 1 },
            TypeError,
            'whether a value selects is true or false',
        ],
        [
            'selects that is null',
            { value: 1, text: 'x', selects: null },
            TypeError,
            'whether a value selects is true or false',
        ],
        [
            'options that are null',
            { value: 1, text: 'x', options: null },
            TypeError,
            'the options are an object of values',
        ],
        [
            'errors that are null',
            { value: 1, text: 'x', errors: null },
            TypeError,
            'a list of strings was expected',
        ],
        [
            'a field of another name',
            { value: 1, text: 'x', colour: 'red' },
            TypeError,
            'colour is no field of what a function resolved to',
        ],
        [
            'an option with a field of another name',
            { value: 1, text: 'x', options: { a: { value: 1, colour: 'red' } } },
            TypeError,
            'colour is no field of an option',
        ],
    ] as const)('%s', (_, answer, kind, message) => {
        let calls = 0;
        const functions = {
            'a:b': () => {
                calls++;
                return answer;
            },
        } as unknown as Functions;
        expect(() =>
            new Formatter('en', { isolate: false, functions }).format(
                Message.parse('{x :a:b} {y :a:b}'),
            ),
        ).toThrow(new kind(message));
        expect(calls).toBe(1);
    });
});

describe('a selection that is none is thrown once the message is written', () => {
    const message = '.local $x = {x :a:b}\n.match $x\nx {{x}}\n* {{other}}';
    test.each([
        ['nothing', null, 'a function selects with the keys it matches and those it finds bad'],
        [
            'no matches',
            { bad: [] },
            'a function selects with the keys it matches and those it finds bad',
        ],
        ['matches that are no text', { matches: [1] }, 'a list of strings was expected'],
        ['bad keys that are no list', { matches: [], bad: 'x' }, 'a list of strings was expected'],
        ['bad keys that are null', { matches: [], bad: null }, 'a list of strings was expected'],
        [
            'a field of another name',
            { matches: [], colour: 1 },
            'colour is no field of a selection',
        ],
    ] as const)('%s', (_, answer, said) => {
        const selector = {
            format: () => ({ value: 'x', text: 'x', selects: true }),
            select: () => answer,
        } as unknown as MessageFunction;
        expect(() =>
            new Formatter('en', { functions: { 'a:b': selector } }).format(Message.parse(message)),
        ).toThrow(new TypeError(said));
    });

    test('a function that says it selects has a select', () => {
        const functions: Functions = { 'a:b': () => ({ value: 'x', text: 'x', selects: true }) };
        expect(() => new Formatter('en', { functions }).format(Message.parse(message))).toThrow(
            new TypeError('a function that selects is an object with format and select'),
        );
    });

    test('a selection that names no bad keys finds none', () => {
        const selector: MessageFunction = {
            format: () => ({ value: 'x', text: 'x', selects: true }),
            select: () => ({ matches: ['x'] }),
        };
        const formatter = new Formatter('en', { isolate: false, functions: { 'a:b': selector } });
        expect(written(formatter, message)).toBe('x');
        expect(places(formatter, message)).toEqual([]);
    });

    test('a selector that fails says why', () => {
        const selector: MessageFunction = {
            format: () => ({ value: 'x', text: 'x', selects: true }),
            select: () => {
                throw new FunctionError('bad_selector');
            },
        };
        const formatter = new Formatter('en', { isolate: false, functions: { 'a:b': selector } });
        expect(written(formatter, message)).toBe('other');
        expect(places(formatter, message)).toEqual([['bad_selector', 28, 30]]);
    });
});

test('a function is a function, or an object with format and select', () => {
    for (const function_ of [
        1,
        null,
        {},
        { format: () => 'x' },
        { format: 'x', select: () => ({ matches: [] }) },
    ]) {
        const functions = { 'a:b': function_ } as unknown as Functions;
        expect(() => new Formatter('en', { functions })).toThrow(
            new TypeError('a function is a function, or an object with format and select'),
        );
    }
    const functions: Functions = { 'a:\u00E5': () => 'å' };
    expect(written(new Formatter('en', { isolate: false, functions }), '{x :a:a\u030A}')).toBe('å');
});

test('what a function throws is thrown once the message is written', () => {
    const thrown = new Error('the price list is gone');
    let calls = 0;
    const functions: Functions = {
        'a:b': () => {
            calls++;
            throw thrown;
        },
    };
    expect(() =>
        new Formatter('en', { isolate: false, functions }).format(
            Message.parse('{x :a:b} {y :a:b}'),
        ),
    ).toThrow(thrown);
    expect(calls).toBe(1);
});

test('a value is used until the values are too long', () => {
    const long = 'a'.repeat(Formatter.MOST_BYTES);
    const formatted = new Formatter('en', { isolate: false }).format(
        Message.parse('{$a}{$a}{$a}'),
        {
            a: long,
        },
    );
    expect(formatted.toString()).toBe(`${long}${long}{$a}`);
    expect(formatted.errors().map(({ kind, start, end }) => [kind, start, end])).toEqual([
        ['too_long', 8, 12],
    ]);
});

test('a number is written as it is asked', () => {
    const formatter = new Formatter('en', { isolate: false });
    const cases: [string, Value, string][] = [
        ['{$n :number maximumSignificantDigits=2}', 1234, '1,200'],
        ['{$n :number minimumSignificantDigits=3}', 1, '1.00'],
        [
            '{$n :number minimumSignificantDigits=2 maximumFractionDigits=0 roundingPriority=morePrecision}',
            1.25,
            '1.25',
        ],
        [
            '{$n :number minimumSignificantDigits=2 maximumFractionDigits=0 roundingPriority=lessPrecision}',
            1.25,
            '1',
        ],
        ['{$n :number minimumSignificantDigits=2 roundingPriority=auto}', 1, '1.0'],
        [
            '{$n :number maximumSignificantDigits=2 maximumFractionDigits=1 roundingPriority=morePrecision}',
            1.25,
            '1.3',
        ],
        [
            '{$n :number maximumSignificantDigits=2 maximumFractionDigits=1 roundingPriority=lessPrecision}',
            1.25,
            '1.3',
        ],
        [
            '{$n :number roundingIncrement=25 maximumFractionDigits=2 roundingMode=floor}',
            1.3,
            '1.25',
        ],
        ['{$n :number roundingIncrement=5000 maximumFractionDigits=0}', 7400, '5,000'],
        ['{$n :number minimumFractionDigits=2 trailingZeroDisplay=stripIfInteger}', 3, '3'],
        ['{$n :number minimumFractionDigits=2 trailingZeroDisplay=auto}', 3, '3.00'],
        ['{$n :number minimumIntegerDigits=3 signDisplay=always useGrouping=min2}', 5, '+005'],
        ['{$n :integer}', 2.5, '3'],
        ['{$n :percent}', 0.25, '25%'],
        ['{$n :offset add=2}', 1, '3'],
        ['{$n :offset subtract=0}', 1, '1'],
    ];
    for (const [message, value, expected] of cases) {
        expect(written(formatter, message, { n: value }), message).toBe(expected);
    }
    expect(written(new Formatter('fr', { isolate: false }), '{$n :percent}', { n: 0.5 })).toBe(
        '50\u00a0%',
    );
    expect(places(formatter, '{$n :offset}', { n: 1 })).toEqual([['bad_option', 0, 12]]);
    expect(places(formatter, '{$n :offset add=1 subtract=1}', { n: 1 })).toEqual([
        ['bad_option', 0, 29],
    ]);
    expect(places(formatter, '{$n :offset add=x}', { n: 1 })).toEqual([['bad_option', 0, 18]]);
    expect(places(formatter, '{$n :offset subtract=x}', { n: 1 })).toEqual([['bad_option', 0, 23]]);
    expect(places(formatter, '{$n :number}', { n: 'x' })).toEqual([['bad_operand', 0, 12]]);
    expect(places(formatter, '{$n :number}', { n: ['x'] })).toEqual([['bad_operand', 0, 12]]);
    expect(places(formatter, '{:number}')).toEqual([['bad_operand', 0, 9]]);
    expect(places(formatter, '{$n :number roundingIncrement=3}', { n: 1 })).toEqual([
        ['bad_option', 0, 32],
    ]);
    expect(places(formatter, '{$n :number roundingMode=up}', { n: 1 })).toEqual([
        ['bad_option', 0, 28],
    ]);
    expect(places(formatter, '{$n :number minimumFractionDigits=100}', { n: 1 })).toEqual([
        ['bad_option', 0, 38],
    ]);
    expect(
        places(formatter, `{$n :offset add=1}`, { n: MessageNumber.of(`0.${'0'.repeat(38)}1`) }),
    ).toEqual([['unsupported_operation', 0, 18]]);
});

test('a string and a list are what the functions make of them', () => {
    const formatter = new Formatter('en', { isolate: false });
    expect(written(formatter, '{|x| :string}')).toBe('x');
    expect(written(formatter, '{$n :string}', { n: 1.5 })).toBe('1.5');
    expect(places(formatter, '{:string}')).toEqual([['bad_operand', 0, 9]]);
    expect(places(formatter, '{|x| :icu:list}')).toEqual([['bad_operand', 0, 15]]);
    expect(places(formatter, '{|x| :nothing}')).toEqual([['unknown_function', 0, 14]]);
    expect(written(formatter, '{|a\\|b\\\\| :nothing}')).toBe('{|a\\|b\\\\|}');
});

test('a selector chooses the best variant, by its first key and then its second', () => {
    const formatter = new Formatter('en', { isolate: false });
    const message =
        '.input {$a :string}\n.input {$b :string}\n.match $a $b\nx * {{x*}}\nx y {{xy}}\n* y {{*y}}\n* * {{**}}';
    expect(written(formatter, message, { a: 'x', b: 'y' })).toBe('xy');
    expect(written(formatter, message, { a: 'z', b: 'y' })).toBe('*y');
    expect(written(formatter, message, { a: 'x', b: 'z' })).toBe('x*');
    const unchosen = '.input {$a :string}\n.local $b = {$a}\n.match $b\nx {{x}}\n* {{*}}';
    expect(written(formatter, unchosen, { a: 'x' })).toBe('x');
});

test('a message calls the application’s functions as often as it may, and no more', () => {
    let called = 0;
    const functions: Functions = {
        'shop:f': () => {
            called += 1;
            return 'x';
        },
    };
    const calls = (count: number): string =>
        Array.from({ length: count }, (_, at) => `{${at} :shop:f}`).join('');
    const formatter = new Formatter('en', { isolate: false, functions });
    const most = Formatter.MOST_CALLS;
    expect(most).toBe(64);
    expect(written(formatter, calls(most))).toBe('x'.repeat(most));
    expect(called).toBe(most);
    const past = formatter.format(Message.parse(calls(most + 2)), {});
    expect(past.toString()).toBe(`${'x'.repeat(most)}{|64|}{|65|}`);
    expect(past.errors().map(({ kind }) => kind)).toEqual(['too_many_calls', 'too_many_calls']);
    expect(called).toBe(2 * most);
    // A name there is no function of is no call.
    const none = places(new Formatter('en', { isolate: false }), calls(most + 1));
    expect((none as string[][]).map(([kind]) => kind)).toEqual(
        Array.from({ length: most + 1 }, () => 'unknown_function'),
    );
});
