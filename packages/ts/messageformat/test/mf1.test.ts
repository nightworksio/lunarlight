// The corners of reading MF1 that the vectors do not ask: what each refusal says, and the
// characters a word and the space around it are made of, as the Rust crate reads them.
import { expect, test } from 'vitest';

import {
    type Call,
    Formatter,
    type Functions,
    Message,
    MessageError,
    Unreadable,
} from '../src/index.ts';

/** `ok`, or what each error of `text`, read as MF1, says. */
function read(text: string): string | string[] {
    try {
        Message.parse(text, 'mf1');
    } catch (error) {
        if (error instanceof Unreadable) {
            return error.errors.map((each) => (each as MessageError).message);
        }
        throw error;
    }
    return 'ok';
}

test('each refusal says what should be there', () => {
    const refused: [string, string][] = [
        ['{a+b}', 'line 1: , or } should be here'],
        ['{a-b}', 'line 1: , or } should be here'],
        ['{a.b}', 'line 1: , or } should be here'],
        ['{a b}', 'line 1: , or } should be here'],
        ['{}', 'line 1: the name of an argument should be here'],
        ['{a,}', 'line 1: a type should be here'],
        ['{a, plural {}', 'line 1: , and the cases should be here'],
        ['{a, plural, offset:x other{}}', 'line 1: a number under 100 should be here'],
        ['{a, plural, offset:100 other{}}', 'line 1: a number under 100 should be here'],
        ['{a, plural, =x {}}', 'line 1: a number should be here'],
        ['{a, plural, one}', 'line 1: a message in { and } should be here'],
        ['{a, plural, other {x}', 'line 1: a case, or } should be here'],
        ['{a, plural, other {x', 'line 1: } should be here'],
        ['{a, number', 'line 1: , or } should be here'],
        ['{a, number, x', 'line 1: , or } should be here'],
    ];
    expect(refused.map(([text]) => [text, read(text)])).toEqual(
        refused.map(([text, said]) => [text, [said]]),
    );
});

test('a word has space around it, and marks of direction are space', () => {
    expect(['{ a}', '{‎a}', '{‏a}', '{a, plural, offset: 1 other{#}}'].map(read)).toEqual([
        'ok',
        'ok',
        'ok',
        'ok',
    ]);
});

test('an offset is under 100, with as many zeros before it as are written', () => {
    expect(
        ['{a, plural, offset:0099 other{}}', '{a, plural, offset:10 other{}}'].map(read),
    ).toEqual(['ok', 'ok']);
});

test('each type and style is the function of MF2 that formats it', () => {
    const styles = [
        ['number', ''],
        ['number', 'integer'],
        ['number', 'percent'],
        ['date', ''],
        ['date', 'medium'],
        ['date', 'short'],
        ['date', 'long'],
        ['date', 'full'],
        ['time', ''],
        ['time', 'medium'],
        ['time', 'short'],
    ];
    const kinds = styles.map(([kind, style]) => {
        const text =
            style === '' ? `{a, ${String(kind)}}` : `{a, ${String(kind)}, ${String(style)}}`;
        return Message.parse(text, 'mf1').arguments()[0]?.kinds;
    });
    expect(kinds).toEqual(styles.map(([kind]) => [kind === 'number' ? 'number' : 'date_time']));
    const formatter = new Formatter('en');
    const errors = ['{a, date, short}', '{a, time}'].map((text) =>
        formatter
            .format(Message.parse(text, 'mf1'), { a: 1 })
            .errors()
            .map(({ kind }) => kind),
    );
    // A number is no date.
    expect(errors).toEqual([['bad_operand'], ['bad_operand']]);
});

test('another style is an option of ICU’s function, braces and quotes in it included', () => {
    const asked: [string, Call][] = [];
    const named = (name: string) => (call: Call) => {
        asked.push([name, call]);
        return 'v';
    };
    const functions: Functions = {
        'icu:number': named('icu:number'),
        'icu:spellout': named('icu:spellout'),
    };
    const formatter = new Formatter('en', { functions });
    const message = Message.parse("{a, number, {x}} {a, spellout, '{'x}", 'mf1');
    expect(formatter.format(message, { a: 1 }).toString()).toBe('v v');
    expect(asked.map(([name, call]) => [name, call.options])).toEqual([
        ['icu:number', { style: { value: '{x}', options: {} } }],
        ['icu:spellout', { style: { value: "'{'x", options: {} } }],
    ]);
});

test('a brace that closes nothing is text, but within a case', () => {
    const formatter = new Formatter('en');
    expect(formatter.format(Message.parse('a}b', 'mf1'), {}).toString()).toBe('a}b');
    expect(read('{a, select, other {a}b}}')).toEqual([
        'line 1: a message in { and } should be here',
    ]);
});

test('a message is its parts, with no text between two arguments', () => {
    const formatter = new Formatter('en', { isolate: false });
    const parts = formatter.format(Message.parse('{a}{b} c', 'mf1'), { a: 'x', b: 'y' }).parts();
    expect(parts).toEqual([{ value: 'x' }, { value: 'y' }, ' c']);
});
