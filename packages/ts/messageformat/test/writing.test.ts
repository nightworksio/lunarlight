// What a formatter does that the vectors do not ask: the functions it has no data for, the marks
// that isolate a value, what the application's functions are given and may answer, and the
// findings of a check and a comparison in their order.
import { expect, test } from 'vitest';

import { type Call, Formatter, type Functions, Message, PluralForms } from '../src/index.ts';

const LRI = '\u2066';
const FSI = '\u2068';
const PDI = '\u2069';

/** The kinds of the errors of `message`, written by `formatter`. */
function kinds(formatter: Formatter, message: string, values = {}): string[] {
    return formatter
        .format(Message.parse(message), values)
        .errors()
        .map(({ kind }) => kind);
}

test('a date and a time are not written, for the data they need is not here', () => {
    const formatter = new Formatter('en');
    expect(
        ['{$a :date}', '{$a :time}', '{$a :datetime}'].map((message) =>
            kinds(formatter, message, { a: '2026-01-01' }),
        ),
    ).toEqual([['unsupported_operation'], ['unsupported_operation'], ['unsupported_operation']]);
});

test('a value read from left to right is isolated in a message that is not, or that says so', () => {
    const functions: Functions = { 'x:y': () => ({ value: 'v', text: 'v', direction: 'ltr' }) };
    const message = Message.parse('{$a :x:y}');
    expect(new Formatter('ar', { functions }).format(message, { a: '1' }).toString()).toBe(
        `${LRI}v${PDI}`,
    );
    expect(new Formatter('en', { functions }).format(message, { a: '1' }).toString()).toBe('v');
    const english = new Formatter('en');
    expect(
        ['{1 :number}', '{1 :number u:dir=auto}', '{1 :number u:dir=ltr}'].map((text) =>
            english.format(Message.parse(text), {}).toString(),
        ),
    ).toEqual(['1', `${FSI}1${PDI}`, `${LRI}1${PDI}`]);
});

test('a function is given its options in the order of their names, without u:id and u:dir', () => {
    const asked: Call[] = [];
    const answer = (call: Call): { value: string; text: string; options: object } => {
        asked.push(call);
        return { value: 'v', text: 'v', options: { b: { value: '1' }, a: { value: 2 } } };
    };
    const formatter = new Formatter('en', { functions: { 'x:a': answer, 'x:b': answer } });
    formatter.format(
        Message.parse('.local $p = {$n :x:a u:id=1 u:dir=ltr k=v j=w} {{{$p :x:b}}}'),
        { n: '1' },
    );
    expect(asked.map((call) => Object.keys(call.options))).toEqual([['j', 'k'], []]);
    expect(asked[0]?.options['k']).toEqual({ value: 'v', options: {} });
    const options = asked[1]?.operand?.options ?? {};
    expect(Object.keys(options)).toEqual(['a', 'b']);
    expect(options['a']?.value.toString()).toBe('2');
});

test('a name the formatter has no function of is unknown', () => {
    const formatter = new Formatter('en', { functions: { 'x:z': () => 'z' } });
    expect(kinds(formatter, '{$a :x:y}', { a: '1' })).toEqual(['unknown_function']);
});

test('a variant is chosen past a selector nothing can be chosen by', () => {
    const formatter = new Formatter('en', { isolate: false });
    const message = Message.parse('.input {$x :x:none}\n.match $x\na {{a}}\n* {{b}}');
    const formatted = formatter.format(message, { x: 'a' });
    expect([formatted.toString(), formatted.errors().map(({ kind }) => kind)]).toEqual([
        'b',
        ['unknown_function', 'bad_selector'],
    ]);
});

test('the markup a translation misses is named in the order of the names, at its first place', () => {
    const source = Message.parse('{#i}{/i}{#b}{/b}');
    expect(
        Message.parse('none')
            .compare(source)
            .map(({ kind, name }) => [kind, name]),
    ).toEqual([
        ['missing_markup', 'b'],
        ['missing_markup', 'i'],
    ]);
    const nested = Message.parse('<b>{x, select, a {<b>} other {}}', 'mf1');
    expect(
        Message.parse('{x, select, a {a} other {}}', 'mf1')
            .compare(nested)
            .map(({ kind, name, start, end }) => [kind, name, start, end]),
    ).toEqual([['missing_markup', 'b', 0, 3]]);
});

test('a number chosen by its ordinal is checked against the ordinal categories', () => {
    const message = Message.parse(
        '.input {$n :number minimumFractionDigits=0 select=ordinal}\n.match $n\none {{}}\ntwo {{}}\nfew {{}}\n* {{}}',
    );
    expect(message.check('en')).toEqual([]);
});

test('an argument declared as an input is the same argument after it', () => {
    expect(Message.parse('.input {$x :number} {{{$x :string}}}').arguments()).toEqual([
        { name: 'x', kinds: ['text', 'number'], start: 7, end: 19 },
    ]);
});

test('a message of the longest length is read, and one longer is too long', () => {
    expect(Message.parse('a'.repeat(65_536)).syntax).toBe('mf2');
    expect(() => Message.parse('a'.repeat(65_537))).toThrow('the message is too long (at byte 0)');
});

test('a count may be zero', () => {
    expect(PluralForms.count(0n)).toBe(0n);
});
