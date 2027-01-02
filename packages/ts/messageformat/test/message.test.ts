// What the vectors do not ask of a message: its API, its refusals, and the corners of reading it.
import { Place } from '@nightworksio/lunarlight-lines';
import { TagError } from '@nightworksio/lunarlight-locale';
import { codes } from '@nightworksio/lunarlight-problem';
import { wellFormed } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import { item } from '../src/chars.ts';
import { LOCALES } from '../src/data.ts';
import { mistaken } from '../src/mf2.ts';
import {
    type ErrorKind,
    Formatter,
    Message,
    MessageError,
    type Syntax,
    Unreadable,
} from '../src/index.ts';

const CODES = codes('https://acme.example/errors', {
    BAD_MESSAGE: { code: 'ACME-1', status: 422, title: 'A message is wrong', docs: 'Correct it.' },
});

function unreadable(text: string, syntax: Syntax = 'mf2'): Unreadable {
    try {
        Message.parse(text, syntax);
    } catch (error) {
        if (error instanceof Unreadable) {
            return error;
        }
        throw error;
    }
    throw new Error('the message was read');
}

test('the plural rules are the Rust crate’s byte for byte', () => {
    expect(LOCALES).toBe(source('crates/lunarlight-messageformat/data/locales.txt'));
});

test('a message knows its syntax', () => {
    expect(Message.parse('Hello {$name}').syntax).toBe('mf2');
    expect(Message.parse('Hello {name}', 'mf1').syntax).toBe('mf1');
});

test('another syntax is refused', () => {
    expect(() => Message.parse('Hello', 'mf3' as Syntax)).toThrow(
        new RangeError('mf3 is no syntax; it is mf1 or mf2'),
    );
});

test('an unreadable message has every error, and its kind is the first one’s', () => {
    const error = unreadable('{$a :x} {{');
    expect(error.errors.length).toBeGreaterThan(0);
    expect(error.kind).toBe(error.errors[0]?.kind);
    expect(error.message).toBe((error.errors[0] as MessageError).message);
    expect(error.name).toBe('Unreadable');
    for (const each of error.errors) {
        expect(each).toBeInstanceOf(MessageError);
    }
});

test('half a character is read as U+FFFD, which is what a string of Rust holds', () => {
    const formatted = new Formatter('en', { isolate: false }).format(Message.parse('a\ud800b'));
    expect(formatted.toString()).toBe('a�b');
});

test('a message too long is unreadable', () => {
    const error = unreadable('a'.repeat(Message.MOST_BYTES + 1));
    expect(error.errors.map(({ kind, start, end }) => [kind, start, end])).toEqual([
        ['too_long', 0, Message.MOST_BYTES + 1],
    ]);
    expect(error.message).toBe('line 1: the message is too long');
});

test('the arguments are by name in order', () => {
    expect(Message.parse('{$b :number} {$a} {$b}').arguments()).toEqual([
        { name: 'a', kinds: [], start: 13, end: 17 },
        { name: 'b', kinds: ['number'], start: 0, end: 12 },
    ]);
    expect(
        Message.parse('{$\u{10000}} {$}')
            .arguments()
            .map(({ name }) => name),
    ).toEqual(['', '\u{10000}']);
});

test('a variable of an option is an argument', () => {
    expect(Message.parse('{:a:b k=$v}').arguments()).toEqual([
        { name: 'v', kinds: [], start: 6, end: 10 },
    ]);
});

test('a message is checked for a locale', () => {
    const message = Message.parse('.input {$n :number}\n.match $n\none {{one}}\n* {{other}}');
    expect(message.check('en')).toEqual([]);
    const findings = message.check('ar');
    expect(findings.length).toBeGreaterThan(0);
    for (const finding of findings) {
        expect(Object.keys(finding).sort()).toEqual(['end', 'kind', 'meant', 'name', 'start']);
        expect(finding.kind).toBe('missing_category');
    }
    const slip = Message.parse('.input {$n :number}\n.match $n\nonw {{one}}\n* {{other}}').check(
        'en',
    );
    expect(slip.map(({ kind, name, meant }) => [kind, name, meant])).toEqual([
        ['bad_variant_key', 'onw', 'one'],
        ['missing_category', 'one', undefined],
    ]);
    expect(() => message.check('')).toThrow(TagError);
});

test('a translation is compared to its source', () => {
    const translation = Message.parse('Hallo {$naam}');
    expect(translation.compare(Message.parse('Hello {$name}'))).toEqual([
        { kind: 'missing_argument', name: 'name', start: 6, end: 13 },
        { kind: 'unknown_argument', name: 'naam', start: 6, end: 13 },
    ]);
    expect(Message.parse('Hello {$name}').compare(Message.parse('Hello {name}', 'mf1'))).toEqual(
        [],
    );
});

test('MF1 styles are what they ask', () => {
    const message = Message.parse(
        "{a, number, integer } {b, number, percent} {c, date, short} {d, date, long} {e, date, full} {f, time} {g, time, short} {h, spellout, {x}} {i, number, '{'0}",
        'mf1',
    );
    expect(Object.fromEntries(message.arguments().map(({ name, kinds }) => [name, kinds]))).toEqual(
        {
            a: ['number'],
            b: ['number'],
            c: ['date_time'],
            d: ['date_time'],
            e: ['date_time'],
            f: ['date_time'],
            g: ['date_time'],
            h: ['number'],
            i: ['number'],
        },
    );
    const formatter = new Formatter('nl', { isolate: false });
    const styles = ['{d, date, short}', '{d, date, full}', '{d, time}', '{d, time, short}'];
    expect(
        styles.map((style) =>
            formatter.format(Message.parse(style, 'mf1'), { d: '2026-01-02T15:04:06' }).toString(),
        ),
    ).toEqual(['02-01-2026', 'vrijdag 2 januari 2026', '15:04:06', '15:04']);
    const formatted = new Formatter('en').format(Message.parse('{d, date}', 'mf1'), { d: 0 });
    expect(formatted.errors().map(({ kind, start, end }) => [kind, start, end])).toEqual([
        ['bad_operand', 0, 9],
    ]);
    expect(Formatter.localizes()).toBe(true);
});

test('MF1 text is quoted by apostrophes', () => {
    const formatter = new Formatter('en');
    expect(formatter.format(Message.parse("'{a''b}' it's", 'mf1')).toString()).toBe("{a'b} it's");
    expect(formatter.format(Message.parse("'{x} ", 'mf1')).toString()).toBe('{x} ');
});

test('MF1 messages are read within 32 of each other', () => {
    const nested = (depth: number): string =>
        `${'{a, select, other {'.repeat(depth)}x${'}}'.repeat(depth)}`;
    const formatter = new Formatter('en');
    expect(
        formatter.format(Message.parse(nested(Message.MOST_DEPTH), 'mf1'), { a: 'b' }).toString(),
    ).toBe('x');
    expect(unreadable(nested(Message.MOST_DEPTH + 1), 'mf1').kind).toBe('too_deep');
});

test('MF1 refuses choice, and an offset of 100 or more', () => {
    expect(unreadable('{n, choice, 0#none}', 'mf1').errors[0]).toMatchObject({
        kind: 'syntax_error',
        start: 4,
        end: 10,
        message: 'line 1: plural or select, which replaced choice, should be here',
    });
    expect(unreadable('{n, plural, offset:100 other {x}}', 'mf1').kind).toBe('syntax_error');
    expect(unreadable('{n, plural, offset: other {x}}', 'mf1').kind).toBe('syntax_error');
    expect(unreadable('{n, plural, =x {x} other {y}}', 'mf1').kind).toBe('syntax_error');
    expect(Message.parse('{n, plural, offset:007 other {#}}', 'mf1').arguments()).toHaveLength(1);
});

test('MF2 refuses an .input of no variable', () => {
    expect(unreadable('.input {|x|} {{y}}').errors[0]).toMatchObject({
        kind: 'syntax_error',
        start: 7,
        end: 12,
    });
});

test('each error explains itself as a problem', () => {
    const said = (error: MessageError): readonly [string, string, string] => {
        const problem = error.explain(CODES.BAD_MESSAGE);
        expect(problem.what).toBe('Something is wrong with the message.');
        expect(problem.detail).toBe(error.message);
        return [error.kind, problem.means, problem.todo];
    };
    const written = 'Its text is there, but a part of it may be missing or another than was meant.';
    const checked = [written, 'Check the values the message is given, and what it does with them.'];
    const more = ['There is more in it than a message may have.', 'Make several messages of it.'];
    const nothing = ['Nothing is written of it.', 'Correct the message there.'];
    const kinds: Record<ErrorKind, readonly string[]> = {
        too_long: more,
        too_deep: more,
        syntax_error: nothing,
        variant_key_mismatch: nothing,
        missing_fallback_variant: nothing,
        missing_selector_annotation: nothing,
        duplicate_declaration: nothing,
        duplicate_option_name: nothing,
        duplicate_variant: nothing,
        unresolved_variable: [written, 'Give the message a value for it.'],
        unknown_function: checked,
        bad_selector: checked,
        bad_operand: checked,
        bad_option: checked,
        bad_variant_key: checked,
        unsupported_operation: checked,
        too_many_calls: more,
    };
    for (const [kind, means] of Object.entries(kinds)) {
        expect(said(new MessageError(kind as ErrorKind, new Place(0, 1), 1, 'name'))).toEqual([
            kind,
            ...means,
        ]);
    }
    expect(new MessageError('syntax_error', new Place(3, 1), 4, 'name').toString()).toBe(
        'line 1: a name should be here',
    );
    const error = unreadable('{');
    expect(error.explain(CODES.BAD_MESSAGE).what).toBe('Something is wrong with the message.');
});

test('text is measured as Rust does', () => {
    expect(wellFormed('a\udc00')).toBe('a�');
    expect([item('ab', 1, 'z'), item('ab', 2, 'z'), item('ab', -1, 'z')]).toEqual(['b', 'z', 'z']);
});

test('what is thrown while reading and is no mistake is thrown on', () => {
    const thrown = new TypeError('no mistake');
    expect(() => mistaken(thrown)).toThrow(thrown);
});
