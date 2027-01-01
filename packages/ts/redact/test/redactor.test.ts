import { inspect } from 'node:util';

import { expect, test, vi } from 'vitest';

import { Secret } from '@nightworksio/lunarlight-secret';

import { thrown } from '../../tools/thrown.ts';
import {
    MOST_DEPTH,
    MOST_VALUES,
    type Options,
    type Report,
    Redactor,
    RuleError,
    TooMany,
    shapes,
} from '../src/index.ts';
import { held } from '../src/json.ts';
import { Own } from '../src/own.ts';
import { READINGS, Rules } from '../src/rules.ts';
import { Spared } from '../src/spared.ts';
import { chunks, joined, known, streamed, utf8, whole } from './texts.ts';

/** Rules that spare nothing. */
const unspared = new Spared(undefined, []);

const standard = new Redactor();

function cleaned(redactor: Redactor, value: unknown): unknown {
    const once = redactor.value(value);
    expect(redactor.value(once), 'redacting twice is redacting once').toEqual(once);
    return once;
}

function redacted(options: Options, text: string): [string, Record<string, number>] {
    const report: Report = new Map();
    const only = { marker: '[X]', keys: {}, shapes: [], ...options };
    return [new Redactor(only).text(text, report), Object.fromEntries(report)];
}

test('text with nothing to remove is the text itself, also where it is no Unicode', () => {
    expect(standard.text('an ordinary line')).toBe('an ordinary line');
    expect(standard.text('﻿half \ud83d')).toBe('﻿half \ud83d');
    expect(standard.text('﻿password=hunter2')).toBe('﻿password=[REDACTED]');
});

test('a known value is a Secret, as in every language, or its value and name written out', () => {
    const redactor = new Redactor({ known: [Secret.named('DB', 'hunter2')], namedKnown: true });
    expect(redactor.text('login failed for hunter2')).toBe('login failed for [REDACTED:DB]');

    const named = { marker: '[X]', namedKnown: true };
    const secrets = new Redactor({
        ...named,
        known: [Secret.named('DB', 'hunter2'), Secret.of('opensesame')],
    });
    const written = new Redactor({
        ...named,
        known: [{ value: 'hunter2', name: 'DB' }, { value: 'opensesame' }],
    });
    for (const redactor of [secrets, written, secrets.handing([])]) {
        const report: Report = new Map();
        expect(redactor.text('an ordinary line', report)).toBe('an ordinary line');
        expect(redactor.text('db hunter2, door opensesame', report)).toBe(
            'db [REDACTED:DB], door [X]',
        );
        expect(Object.fromEntries(report)).toEqual({ 'known:DB': 1, known: 1 });
        expect(redactor.value({ said: 'hunter2' })).toEqual({ said: '[REDACTED:DB]' });
    }
    // A blank Secret is a credential never set, and is left out as a blank value is.
    const blank = new Redactor({ known: [Secret.of(' '), { value: '' }] });
    expect(blank.text('an ordinary line')).toBe('an ordinary line');
    expect(new Redactor({ known: null as never }).text('an ordinary line')).toBe(
        'an ordinary line',
    );
});

test('a known value of any other shape is refused, and nothing of it is said', () => {
    const expected =
        'a known value is a Secret or a { value, name?, replacement? } whose value is a text or a Secret';
    const cases: [unknown, string][] = [
        [Secret.of('hunter2'), `the known values are a list, and this is an object; ${expected}`],
        ['hunter2', `the known values are a list, and this is a string; ${expected}`],
        [{ value: 'hunter2' }, `the known values are a list, and this is an object; ${expected}`],
        [['hunter2'], `known value 0 is a string; ${expected}`],
        [[Secret.of('x'), 42], `known value 1 is a number; ${expected}`],
        [[null], `known value 0 is null; ${expected}`],
        [[undefined], `known value 0 is missing; ${expected}`],
        [[['hunter2']], `known value 0 is a list; ${expected}`],
        [[{}], `known value 0 is an object whose value is missing; ${expected}`],
        [[{ name: 'DB' }], `known value 0 is an object whose value is missing; ${expected}`],
        [[{ secret: 'hunter2' }], `known value 0 is an object whose value is missing; ${expected}`],
        [[{ value: 7 }], `known value 0 is an object whose value is a number; ${expected}`],
        [[{ value: ['hunter2'] }], `known value 0 is an object whose value is a list; ${expected}`],
        [[{ value: null }], `known value 0 is an object whose value is null; ${expected}`],
        [
            [{ value: 'hunter2', name: 7 }],
            'known value 0 is an object whose name is a number; a name is a text, or nothing',
        ],
        [
            [{ value: 'hunter2', name: null }],
            'known value 0 is an object whose name is null; a name is a text, or nothing',
        ],
        [
            [new Secret(7 as never)],
            `known value 0 is a Secret whose value is a number; ${expected}`,
        ],
        [
            [new Secret('hunter2', 7 as never)],
            'known value 0 is a Secret whose name is a number; a name is a text, or nothing',
        ],
    ];
    for (const [known, message] of cases) {
        const refused = thrown(() => new Redactor({ known: known as never }));
        expect(refused, message).toBeInstanceOf(RuleError);
        expect(refused).toMatchObject({ name: 'RuleError', kind: 'known', message });
        expect(inspect(refused)).not.toContain('hunter2');
    }
});

test('a value handed and the key markers are drawn with are a Secret, or a text', () => {
    const text = 'token=7f3a9c password=hunter2';
    const plain = new Redactor({ handed: ['7f3a9c'], markerKey: 'k'.repeat(32) });
    const secrets = new Redactor({
        handed: [Secret.named('LINK', '7f3a9c')],
        markerKey: Secret.of('k'.repeat(32)),
    });
    const left = plain.text(text);
    expect(left).toMatch(/^token=7f3a9c password=\[REDACTED:~[0-9a-f]{8}\]$/);
    expect(secrets.text(text)).toBe(left);
    expect(new Redactor().handing([Secret.of('7f3a9c')]).text(text)).toBe(
        'token=7f3a9c password=[REDACTED]',
    );
    expect(secrets.handing([]).text(text)).toMatch(/^token=\[REDACTED:~/);
    // A key too short is too short however it is held.
    expect(thrown(() => new Redactor({ markerKey: Secret.of('k') }))).toMatchObject({
        kind: 'marker_key',
        message: 'the key markers are drawn with is shorter than 32 bytes',
    });
    expect(new Redactor({ handed: null as never, markerKey: null as never }).text(text)).toBe(
        'token=[REDACTED] password=[REDACTED]',
    );
});

test('a value handed or a key of any other shape is refused, and nothing of it is said', () => {
    const handed = 'a value handed is a Secret or a text';
    const key = 'the key markers are drawn with is a Secret or a text';
    const cases: [Options, string, string][] = [
        [
            { handed: 'hunter2' },
            'known',
            `the values handed are a list, and this is a string; ${handed}`,
        ],
        [
            { handed: Secret.of('hunter2') },
            'known',
            `the values handed are a list, and this is an object; ${handed}`,
        ],
        [{ handed: ['a', 7] }, 'known', `value handed 1 is a number; ${handed}`],
        [{ handed: [null] }, 'known', `value handed 0 is null; ${handed}`],
        [{ handed: [{ value: 'hunter2' }] }, 'known', `value handed 0 is an object; ${handed}`],
        [{ handed: [['hunter2']] }, 'known', `value handed 0 is a list; ${handed}`],
        [
            { handed: [new Secret(7 as never)] },
            'known',
            `value handed 0 is a Secret whose value is a number; ${handed}`,
        ],
        [{ markerKey: 7 }, 'marker_key', `the key markers are drawn with is a number; ${key}`],
        [
            { markerKey: ['hunter2'] },
            'marker_key',
            `the key markers are drawn with is a list; ${key}`,
        ],
        [
            { markerKey: { value: 'hunter2' } },
            'marker_key',
            `the key markers are drawn with is an object; ${key}`,
        ],
        [
            { markerKey: new Secret(undefined as never) },
            'marker_key',
            `the key markers are drawn with is a Secret whose value is missing; ${key}`,
        ],
    ] as never;
    for (const [options, kind, message] of cases) {
        const refused = thrown(() => new Redactor(options));
        expect(refused, message).toBeInstanceOf(RuleError);
        expect(refused).toMatchObject({ name: 'RuleError', kind, message });
        expect(inspect(refused)).not.toContain('hunter2');
    }
    expect(thrown(() => standard.handing(['hunter2', 7] as never))).toMatchObject({
        kind: 'known',
        message: `value handed 1 is a number; ${handed}`,
    });
});

test('everything that ships is on unless it is replaced', () => {
    const text = joined('Authorization: Bearer ab<>c, db://u:p@h');
    expect(standard.text(text)).toBe('Authorization: [REDACTED] db://[REDACTED]@h');
    expect(new Redactor({ keys: undefined, shapes: undefined, known: undefined }).text(text)).toBe(
        'Authorization: [REDACTED] db://[REDACTED]@h',
    );
    const only = new Redactor({
        marker: '<gone>',
        keys: { named: ['pin'] },
        shapes: [{ name: 'ours', pattern: 'db' }],
        known: known('Bearer'),
    });
    expect(only.text(text)).toBe('Authorization: <gone> abc, <gone>://u:p@h');
    expect(cleaned(only, { pin: 1, token: 2 })).toEqual({ pin: '<gone>', token: 2 });
});

test('what is under a key goes whole', () => {
    const given = {
        headers: [{ Authorization: ['one', 'two'], Accept: 'text/html' }],
        password: null,
        token: { nested: 1 },
        count: 42,
        done: true,
        filename: 'NL00.csv',
    };
    expect(cleaned(standard, given)).toEqual({
        headers: [{ Authorization: '[REDACTED]', Accept: 'text/html' }],
        password: '[REDACTED]',
        token: '[REDACTED]',
        count: 42,
        done: true,
        filename: '[REDACTED]',
    });
    expect(given.token).toEqual({ nested: 1 });
});

test('a field named by a credential is renamed, and one that comes out the same keeps no value', () => {
    const redactor = new Redactor({ known: known('hunter2', 'token', 'one1') });
    expect(cleaned(redactor, { 'by hunter2': { a: 'hunter2' }, token: 'x' })).toEqual({
        'by [REDACTED]': { a: '[REDACTED]' },
        '[REDACTED]': '[REDACTED]',
    });
    expect(cleaned(redactor, { one1: 1, hunter2: 2, three: 3 })).toEqual({
        '[REDACTED]': '[REDACTED]',
        three: 3,
    });
});

test('a key that a marker makes is a key', () => {
    const redactor = new Redactor({ known: known('hunter2'), marker: 'password' });
    expect(cleaned(redactor, { hunter2: 1 })).toEqual({ password: 'password' });
    // What is under it goes whole, and is not read: a toJSON within it is not asked.
    let asked = 0;
    const within = {
        toJSON: () => {
            asked++;
            return 'x';
        },
    };
    expect(cleaned(redactor, { hunter2: { within } })).toEqual({ password: 'password' });
    expect(asked).toBe(0);
});

test('a name that every object has is a name like any other', () => {
    const value: unknown = JSON.parse('{"__proto__":{"token":"x"},"constructor":"y"}');
    expect(JSON.stringify(cleaned(standard, value))).toBe(
        '{"__proto__":{"token":"[REDACTED]"},"constructor":"y"}',
    );
});

test('what becomes JSON is redacted as what it becomes', () => {
    const url = new URL('https://u:p@h.example/');
    const shared = { password: 'x' };
    const value = {
        url,
        when: new Date(0),
        bytes: utf8('hunter2'),
        nothing: undefined,
        large: 10n,
        shared,
        again: [shared],
    };
    expect(standard.value(value)).toEqual({
        url: 'https://[REDACTED]@h.example/',
        when: '1970-01-01T00:00:00.000Z',
        bytes: '[REDACTED]',
        nothing: undefined,
        large: 10n,
        shared: { password: '[REDACTED]' },
        again: [{ password: '[REDACTED]' }],
    });
    expect(standard.value({ toJSON: 'hunter2' })).toEqual({ toJSON: 'hunter2' });
    // As `JSON.stringify` does, `toJSON` is told the name it is under.
    const named = { toJSON: (key: string) => `password=${key}` };
    expect(standard.value({ a: named, b: [named, { password: named }] })).toEqual({
        a: 'password=[REDACTED]',
        b: ['password=[REDACTED]', { password: '[REDACTED]' }],
    });
    expect(standard.value([{ toJSON: (key: string) => `${key}!` }, named])).toEqual([
        '0!',
        'password=[REDACTED]',
    ]);
    expect(standard.value({ toJSON: (key: string) => `${key}!` })).toBe('!');
});

test('what leads back to itself is removed, and a toJSON is asked once', () => {
    const round: Record<string, unknown> = { a: 1 };
    round['self'] = [round];
    expect(standard.value(round)).toEqual({ a: 1, self: ['[REDACTED]'] });
    const itself = { toJSON: () => itself };
    expect(standard.value({ itself, list: [itself] })).toEqual({
        itself: '[REDACTED]',
        list: ['[REDACTED]'],
    });
    // `JSON.stringify` writes what a toJSON answers as it is, and asks no toJSON in it.
    const endless = { toJSON: () => ({ ...endless }) };
    expect(standard.value(endless)).toEqual({ toJSON: endless.toJSON });
    const bytes = { toJSON: () => utf8('a') };
    const round2: Record<string, unknown> = {};
    round2['told'] = { toJSON: () => round2 };
    expect(standard.value({ bytes, round2 })).toEqual({
        bytes: '[REDACTED]',
        round2: { told: '[REDACTED]' },
    });
});

test('a value is read 256 deep, and what is deeper is the marker, counted as overlong', () => {
    expect([MOST_DEPTH, MOST_VALUES]).toEqual([256, 1_000_000]);
    const nested = (depth: number, inner: unknown = []) =>
        Array.from({ length: depth }).reduce<unknown>((value) => [value], inner);
    const report: Report = new Map();
    expect(standard.value(nested(256), report)).toEqual(nested(256, '[REDACTED]'));
    expect(Object.fromEntries(report)).toEqual({ overlong: 1 });
    expect(standard.value(nested(255))).toEqual(nested(255));
    expect(standard.value(nested(100_000))).toEqual(nested(256, '[REDACTED]'));
    // A toJSON is no level of its own.
    const told = Array.from({ length: 255 }).reduce<unknown>(
        (value) => ({ toJSON: () => [value] }),
        { toJSON: () => 'password=a' },
    );
    expect(standard.value(told)).toEqual(nested(255, 'password=[REDACTED]'));
    // Under a key, what is too deep goes by the key.
    const keyed: Report = new Map();
    expect(standard.value(nested(255, { token: [1], other: [1] }), keyed)).toEqual(
        nested(255, { token: '[REDACTED]', other: '[REDACTED]' }),
    );
    expect(Object.fromEntries(keyed)).toEqual({ 'key:token': 1, overlong: 1 });
    // An object is a level as a list is.
    const objects = (depth: number, inner: unknown = {}) =>
        Array.from({ length: depth }).reduce<unknown>((value) => ({ a: value }), inner);
    expect(standard.value(objects(256))).toEqual(objects(256, '[REDACTED]'));
    expect(standard.value(objects(255))).toEqual(objects(255));
    expect(standard.value(objects(100_000))).toEqual(objects(256, '[REDACTED]'));
    // What is too deep is not read, however much of it there is.
    const many = Array.from({ length: 1_000_000 }, () => 7);
    expect(standard.value(nested(256, many))).toEqual(nested(256, '[REDACTED]'));
});

test('what JSON cannot write is judged under a key by what stands in for it', () => {
    const call = () => 1;
    expect(
        standard.value({
            up_pass: Number.POSITIVE_INFINITY,
            down_pass: Number.NEGATIVE_INFINITY,
            nan_pass: Number.NaN,
            zero_pass: 0n,
            run_pass: 12n,
            low_pass: -12n,
            none_pass: undefined,
            call_pass: call,
            null_pass: null,
        }),
    ).toEqual({
        up_pass: Number.POSITIVE_INFINITY,
        down_pass: '[REDACTED]',
        nan_pass: '[REDACTED]',
        zero_pass: 0n,
        run_pass: 12n,
        low_pass: '[REDACTED]',
        none_pass: '[REDACTED]',
        call_pass: '[REDACTED]',
        null_pass: null,
    });
});

test('the engine of its own judges a number under a key by its value, and a list as no result', () => {
    // A redactor hands an engine a number as 1 or -1, and what is under a key whole as the marker,
    // but an engine reads any JSON as the module does.
    expect(
        new Own({}).value(
            {
                big_pass: 1e21,
                small_pass: 1e-7,
                low_pass: -1,
                list_pass: ['passed'],
                run_pass: [12],
            },
            new Map(),
        ),
    ).toEqual({
        big_pass: 1e21,
        small_pass: 1e-7,
        low_pass: '[REDACTED]',
        list_pass: '[REDACTED]',
        run_pass: '[REDACTED]',
    });
});

test('a name and a text are each asked about once a value, however often they are in it', () => {
    const keyed = vi.spyOn(Own.prototype, 'keyed');
    const text = vi.spyOn(Own.prototype, 'text');
    try {
        const item = { list: [1], text: 'the same text' };
        expect(standard.value([item, item, { ...item }])).toEqual([item, item, item]);
        expect(keyed.mock.calls.filter(([name]) => name === 'list')).toHaveLength(1);
        expect(text.mock.calls.filter(([given]) => given === 'the same text')).toHaveLength(1);
    } finally {
        keyed.mockRestore();
        text.mockRestore();
    }
});

// Before the test below: where the reading does not count, it reads all two to the power of forty
// values of that test's value, and this one fails first, by what it reads alone.
test('a value is counted as it is read, before an engine is handed it', () => {
    const none = () => false;
    const numbers = (times: number) => Array.from({ length: times }, () => 7);
    expect(held(numbers(MOST_VALUES - 1), none).as).toBe('list');
    expect(() => held(numbers(MOST_VALUES), none)).toThrow(TooMany);
    // Each object holds the next twice: two to the power of 21 values, less one.
    let doubled: unknown = 7;
    for (let level = 0; level < 20; level++) {
        doubled = { one: doubled, two: doubled };
    }
    expect(() => held(doubled, none)).toThrow(TooMany);
});

test('the engine of its own refuses a value of more than a million values as well', () => {
    const own = new Own({});
    expect(
        own.value(
            Array.from({ length: 999_999 }, () => 7),
            new Map(),
        ),
    ).toHaveLength(999_999);
    expect(() =>
        own.value(
            Array.from({ length: 1_000_000 }, () => 7),
            new Map(),
        ),
    ).toThrow(TooMany);
});

test('a value of more than a million values is refused, each place an object is in counted', () => {
    const report: Report = new Map([['key:token', 1]]);
    const numbers = (times: number) => Array.from({ length: times }, () => 7);
    expect(standard.value(numbers(999_999))).toHaveLength(999_999);
    expect(thrown(() => standard.value(numbers(1_000_000), report))).toMatchObject({
        name: 'TooMany',
        kind: 'too_many',
        message: 'the value holds more than 1000000 values, which is more than is read',
    });
    // Each object holds the next twice: written out, it is two to the power of forty values.
    let doubled: unknown = 'password=a';
    for (let level = 0; level < 40; level++) {
        doubled = { one: doubled, two: doubled };
    }
    expect(thrown(() => standard.value({ token: 'b', doubled }, report))).toBeInstanceOf(TooMany);
    expect(Object.fromEntries(report), 'a value refused reports nothing').toEqual({
        'key:token': 1,
    });
    // What a key removes is not read, however much of it there is.
    const removed = { token: numbers(2_000_000), said: numbers(999_998) };
    expect(standard.value(removed, report)).toEqual({
        token: '[REDACTED]',
        said: numbers(999_998),
    });
    expect(Object.fromEntries(report)).toEqual({ 'key:token': 2 });
    expect(thrown(() => standard.value({ ...removed, more: 1 }))).toBeInstanceOf(TooMany);
    // Two names that JSON writes the same are one field, the last, and the first is not read.
    expect(standard.value({ 'a\ud800': numbers(999_999), 'a\udc00': 1 })).toEqual({
        'a\ud800': '[REDACTED]',
        'a\udc00': 1,
    });
});

test('a report names the rules, and a second pass reports nothing', () => {
    const redactor = new Redactor({ known: [{ name: 'DB', value: 'hunter2' }] });
    const report: Report = new Map();
    const value = redactor.value({ 'api-key': 'x', said: ['hunter2', 'db://u:p@h'] }, report);
    expect(Object.fromEntries(report)).toEqual({
        'key:api_key': 1,
        'known:DB': 1,
        'shape:login': 1,
    });
    const again: Report = new Map();
    redactor.value(value, again);
    expect(again.size).toBe(0);
    redactor.text('hunter2 hunter2', report);
    expect(report.get('known:DB')).toBe(3);
});

test('half a character is not left behind', () => {
    const shape = { name: 'byte', pattern: String.raw`\xC3` };
    expect(redacted({ shapes: [shape] }, 'één')[0]).toBe('[X]�[X]�n');
});

test('rules that cannot be kept are refused by name', () => {
    // Each is quoted as the Rust crate's `{:?}` quotes it, half a character as U+FFFD.
    const advice =
        'use one line of text, 3 bytes or more, that does not end the way it or another marker begins, such as [REDACTED]';
    for (const [marker, quoted] of [
        ['', '""'],
        [' \u0085', String.raw`" \u{85}"`],
        ['*', '"*"'],
        ['ab', '"ab"'],
        ['\u00e9', '"\u00e9"'],
        ['***', '"***"'],
        ['a\nb', String.raw`"a\nb"`],
        ['a\rb', String.raw`"a\rb"`],
        ['xyx', '"xyx"'],
        ['abcab', '"abcab"'],
        ['\uD800', '"\uFFFD"'],
        ['a\uDC00', '"a\uFFFD"'],
        ['/\u00e9\u0001\u2028\u007f/', `"/\u00e9${String.raw`\u{1}\u{2028}\u{7f}`}/"`],
    ] as const) {
        const make = () => new Redactor({ marker, shapes: [] });
        expect(make).toThrow(RuleError);
        expect(make).toThrow(
            expect.objectContaining({
                kind: 'marker',
                name: 'RuleError',
                message: `${quoted} cannot stand in place of a credential; ${advice}`,
            }),
        );
    }
    // Beside a marker that names a value, or one that is drawn from it, none that another begins
    // within; one that is a part of another is no other.
    const known = [{ value: 'hunter2', name: 'DB' }];
    const markerKey = 'k'.repeat(32);
    for (const marker of ['xy[', 'x[RED', 'x[REDACTED:DB]', 'x[REDACTED:DB]y']) {
        expect(() => new Redactor({ marker, known, namedKnown: true }), marker).toThrow(RuleError);
        expect(new Redactor({ marker, known }).text('hunter2')).toBe(marker);
    }
    for (const marker of ['x[RED', 'x[REDACTED:~', 'x[REDACTED:~1']) {
        expect(() => new Redactor({ marker, known, markerKey }), marker).toThrow(RuleError);
        expect(new Redactor({ marker, known }).text('hunter2')).toBe(marker);
    }
    for (const marker of ['[REDACTED]', '[REDACTED:DB]', 'DB]', '[RE', 'x[REDACTED:A]']) {
        const redactor = new Redactor({ marker, known, namedKnown: true });
        expect(redactor.text('hunter2')).toBe('[REDACTED:DB]');
    }
    for (const marker of ['(set, not shown)', '<*>', 'aab', '﻿', '\u{1F512}', '\u00e9!']) {
        expect(new Redactor({ marker, shapes: [] }).text('password=x')).toBe(`password=${marker}`);
    }
    for (const shape of [{ pattern: '(' }, { pattern: 'a', proof: '(' }]) {
        expect(() => new Redactor({ shapes: [{ name: 'ours', ...shape }] })).toThrow(
            expect.objectContaining({
                kind: 'pattern',
                message: 'the pattern of the shape ours cannot be read: unclosed group at 1',
            }),
        );
    }
});

test('nothing here shows a known value', () => {
    const redactor = new Redactor({ known: [{ name: 'DB', value: 'hunter2' }] });
    const stream = redactor.stream();
    stream.push(utf8('on hunter2'));
    for (const held of [redactor, stream] as unknown[]) {
        for (const shown of [
            inspect(held, { showHidden: true, depth: 9 }),
            JSON.stringify(held),
            String(held),
        ]) {
            expect(shown).not.toContain('hunter2');
            expect(shown).not.toContain('104, 117, 110');
        }
    }
});

test('a value below its key ends at the first line that is not further in', () => {
    expect(redacted({ keys: { named: ['password'] } }, 'password: |\n  a\nb\n  c\n')).toEqual([
        'password: |\n  [X]\nb\n  c\n',
        { 'key:password': 1 },
    ]);
});

test('neither a marker nor a blank line ends a value below its key', () => {
    const redactor = new Redactor({ keys: { named: ['password'] } });
    for (const [text, expected, count] of [
        [
            'password: |\n  a [REDACTED] c\n  b',
            'password: |\n  [REDACTED] [REDACTED] [REDACTED]\n  [REDACTED]',
            3,
        ],
        [
            'password: |\n  [REDACTED]\n  a[REDACTED]\n  b\nnext: 1',
            'password: |\n  [REDACTED]\n  [REDACTED][REDACTED]\n  [REDACTED]\nnext: 1',
            2,
        ],
        // A line no further in than the key ends it, one that begins with a marker too.
        [
            'x: [REDACTED]\n password: |\n  a\n [REDACTED] b\n  c',
            'x: [REDACTED]\n password: |\n  [REDACTED]\n [REDACTED] b\n  c',
            1,
        ],
        ['password: |\n  a\n   \n  b', 'password: |\n  [REDACTED]\n   \n  [REDACTED]', 2],
    ] as const) {
        expect(whole(redactor, text), text).toEqual([expected, { 'key:password': count }]);
        expect(redactor.text(expected), text).toBe(expected);
    }
});

test('a marker is not the end of a line', () => {
    for (const [text, expected] of [
        ['password: password: password: b \t', 'password: password: password: [REDACTED] \t'],
        ['Authorization: a Authorization: b c', 'Authorization: a Authorization: [REDACTED]'],
        ['password: the [REDACTED]', 'password: the [REDACTED]'],
    ] as const) {
        expect(standard.text(text)).toBe(expected);
    }
});

test('a text is read a few times at most', () => {
    const shape = [{ name: 'end', pattern: 'x$' }];
    const redactor = new Redactor({ keys: {}, shapes: shape });
    expect(redactor.text('ok\nxxx [REDACTED] y')).toBe('ok\nxxx [REDACTED] y');
    expect(redactor.text('ok\naxx\nok')).toBe('ok\na[REDACTED][REDACTED]\nok');
    expect(redactor.text(`ok\na${'x'.repeat(99)}\n[REDACTED] ok`)).toBe(
        'ok\n[REDACTED]\n[REDACTED] ok',
    );
});

test('values that overlap become one marker and values that touch two', () => {
    const values = known('abcd', 'cdef', 'gh', '', ' \u0085\n');
    expect(redacted({ known: values }, '-abcdef-')[0]).toBe('-[X]-');
    expect(redacted({ known: values }, '-abcdefgh- \n')[0]).toBe('-[X][X]- \n');
});

test('one marker counts for the rule that starts first and then the first rule', () => {
    const shape = (name: string) => ({ name, pattern: 'T[a-z]+' });
    const options = { known: known('mid', 'Tab'), shapes: [shape('one'), shape('two')] };
    expect(redacted(options, 'a Tabcmidxyz b mid Txyz')).toEqual([
        'a [X] b [X] [X]',
        { known: 2, 'shape:one': 1 },
    ]);
});

test('a marker is a wall', () => {
    const options = { known: known('X', 'a[', ']b'), shapes: [{ name: 'run', pattern: 'r.+' }] };
    for (const text of ['[X]', 'a[X]b', '[X][X]']) {
        expect(redacted(options, text)).toEqual([text, {}]);
    }
    expect(redacted(options, 'r12[X]34 r5')[0]).toBe('[X][X]34 [X]');
    expect(redacted(options, '[X] X a[ [X]')[0]).toBe('[X] [X] [X] [X]');
});

test('a known value that holds a marker whole goes with it', () => {
    const options = { known: known('pa[X]ss', '[X]', '[X]x', 'a[X', 'y[X][X]'), shapes: [] };
    const [text, report] = redacted(options, 'pa[X]ss [X]x [X] a[X] y[X][X]');
    expect([text, report]).toEqual(['[X] [X] [X] a[X] [X]', { known: 3 }]);
    // What it writes is a marker alone, which no reading finds a value in.
    expect(redacted(options, text)).toEqual([text, {}]);
    // Where it holds one from its first byte, its marker is drawn from all of it.
    const markerKey = 'k'.repeat(32);
    const drawn = new Redactor({ marker: '[X]', known: known('[X]ss'), markerKey, shapes: [] });
    const plain = new Redactor({ marker: '<R>', known: known('[X]ss'), markerKey, shapes: [] });
    expect(drawn.text('[X]ss')).toMatch(/^\[REDACTED:~[0-9a-f]{8}\]$/);
    expect(drawn.text('[X]ss')).toBe(plain.text('[X]ss'));
});

test('a shape is read within a line, and removes its first group', () => {
    const any = { name: 'any', pattern: 'a[^b]*b' };
    expect(redacted({ shapes: [any] }, 'a1b\na2\nb\r\na3b')[0]).toBe('[X]\na2\nb\r\n[X]');
    const pin = { name: 'pin', pattern: 'pin=([0-9]+)|secret' };
    expect(redacted({ shapes: [pin] }, 'pin=12 pin= secret pin=345')[0]).toBe(
        'pin=[X] pin= [X] pin=[X]',
    );
    expect(redacted({ shapes: [{ name: 'none', pattern: 'x*' }] }, 'abxxc')[0]).toBe('ab[X]c');
    const proven = { name: 'id', pattern: 'id [0-9a-z]+', proof: '[0-9]' };
    expect(redacted({ shapes: [proven] }, 'id card id a1 id')[0]).toBe('id card [X] id');
});

test('a copy of the shape of a private key takes all of the key', () => {
    const text = joined('-----BEGIN PRIV<>ATE KEY-----\nQUJD\nend.');
    const copies = shapes.map((shape) => ({ ...shape, name: 'ours' }));
    expect(redacted({ shapes: copies }, text)).toEqual(['[X]end.', { 'shape:ours': 1 }]);
});

test('an end with no beginning runs back over the body above it', () => {
    const full = 'QUJD'.repeat(16);
    const begin = joined('-----BEGIN PRIV<>ATE KEY-----');
    const end = joined('-----END PRIV<>ATE KEY-----');
    const options = { shapes };
    for (const [text, expected] of [
        [`x\n${full}\n${full}\nQUI=\n${end}';\ny`, "x\n[X]';\ny"],
        [`${full}\r\n${full}\r\n${end}\r\ny`, '[X]\r\ny'],
        [`1 w ${full}\n1 w QUI=\n1 w ${end}`, '1 w [X]'],
        [`${full}\n${end}`, '[X]'],
        [`${full}\nx ${end}`, '[X]'],
        // The lines of a key that began are its own; the one that is not may be of another.
        [`${begin}\n${full}\n1 ${full}\n1 ${end}`, '[X]1 [X]'],
        [`${full}\n${begin}QUJD${end}`, `${full}\n[X]`],
        [`QUI=\n${full}\nQUI=\n${end}`, 'QUI=\n[X]'],
        [`a b\n${full}\n${full}\n${end}`, 'a b\n[X]'],
        [`${`${full}\n`.repeat(130)}${end}`, `${full}\n${full}\n[X]`],
        [`QUI=\n${end}`, `QUI=\n${end}`],
        [`${full}\n\n${end}`, `${full}\n\n${end}`],
    ] as const) {
        expect(redacted(options, text)[0], text).toBe(expected);
    }
    expect(redacted(options, `${full}\n${end}`)[1]).toEqual({ 'shape:private_key': 1 });
    expect(redacted({}, `${full}\n${end}`)[0]).toBe(`${full}\n${end}`);
});

test('a flag that takes a password is read for the key `password`, wherever it is listed', () => {
    const first = new Redactor({ keys: { named: ['password'] }, shapes: [] });
    const report: Report = new Map();
    expect(first.text('mysql -pabc', report)).toBe('mysql -p[REDACTED]');
    expect(Object.fromEntries(report)).toEqual({ 'key:password': 1 });
});

test('a report lists its rules in the order of their names, whichever fired first', () => {
    const redactor = new Redactor({
        known: [{ name: 'ZED', value: 'hunter2' }, { value: 'other' }],
    });
    const report: Report = new Map();
    redactor.text('token=a hunter2 other', report);
    expect(Array.from(report)).toEqual([
        ['key:token', 1],
        ['known', 1],
        ['known:ZED', 1],
    ]);
    // A report that was handed over with rules in it is put in order with them.
    const kept: Report = new Map([
        ['shape:jwt', 2],
        ['known:ZED', 1],
    ]);
    redactor.value({ password: 'a', said: 'other' }, kept);
    expect(Array.from(kept)).toEqual([
        ['key:password', 1],
        ['known', 1],
        ['known:ZED', 1],
        ['shape:jwt', 2],
    ]);
    const stream = redactor.stream();
    stream.push(utf8('token=a hunter2\n'));
    expect(Array.from(stream.report.keys())).toEqual(['key:token', 'known:ZED']);
    stream.push(utf8('api_key=b\n'));
    expect(Array.from(stream.report.keys())).toEqual(['key:api_key', 'key:token', 'known:ZED']);
    stream.push(utf8('other'));
    stream.finish();
    expect(Array.from(stream.report.keys())).toEqual([
        'key:api_key',
        'key:token',
        'known',
        'known:ZED',
    ]);
});

test('the names of a report are ordered by their bytes, and not as strings compare', () => {
    // U+FF5E is three bytes that start with 0xEF, and U+1F511 four that start with 0xF0: as strings
    // compare, by the units of UTF-16, the second would come first.
    const [wave, key] = ['～', '\u{1f511}'];
    const names = [`${key}b`, `${wave}a`, `${key}a`, 'z', 'zz', 'é'];
    const redactor = new Redactor({ keys: { named: names }, shapes: [] });
    const report: Report = new Map();
    redactor.value(Object.fromEntries(names.map((name) => [name, 'x'])), report);
    expect(Array.from(report.keys())).toEqual(
        ['z', 'zz', 'é', `${wave}a`, `${key}a`, `${key}b`].map((name) => `key:${name}`),
    );
});

test('an object that is reached twice is redacted, and counted, each time', () => {
    const shared = { password: 'x', note: 'token=a' };
    const report: Report = new Map();
    const value = standard.value({ one: shared, two: [shared, shared], password: shared }, report);
    const redacted = { password: '[REDACTED]', note: 'token=[REDACTED]' };
    expect(value).toEqual({ one: redacted, two: [redacted, redacted], password: '[REDACTED]' });
    expect(Object.fromEntries(report)).toEqual({ 'key:password': 4, 'key:token': 3 });
    const { one, two } = value as { one: object; two: object[] };
    expect(two[0]).not.toBe(one);
    expect(two[1]).not.toBe(two[0]);
});

test('what is under a key is judged by what its toJSON answers, which is always asked', () => {
    const asked: string[] = [];
    const answering = (answer: unknown) => ({
        toJSON: (key: string) => {
            asked.push(key);
            return answer;
        },
    });
    const report: Report = new Map();
    const value = standard.value(
        {
            test_pass: answering('passed'),
            run_pass: answering(3),
            low_pass: answering(-3),
            pwd: answering('/srv/app'),
            db_pass: answering('passed'),
            password: answering({ a: 1 }),
            token: answering(undefined),
        },
        report,
    );
    expect(value).toEqual({
        test_pass: 'passed',
        run_pass: 3,
        low_pass: '[REDACTED]',
        pwd: '/srv/app',
        db_pass: '[REDACTED]',
        password: '[REDACTED]',
        token: '[REDACTED]',
    });
    expect(asked).toEqual([
        'test_pass',
        'run_pass',
        'low_pass',
        'pwd',
        'db_pass',
        'password',
        'token',
    ]);
    expect(Object.fromEntries(report)).toEqual({
        'key:_pass': 2,
        'key:password': 1,
        'key:token': 1,
    });
});

test('a marker of its own stands for what cannot be read', () => {
    const redactor = new Redactor({ marker: '[X]' });
    const round: unknown[] = [];
    round.push(round);
    expect(redactor.value({ bytes: utf8('a'), round, password: 1n })).toEqual({
        bytes: '[X]',
        round: ['[X]'],
        password: '[X]',
    });
});

test('a named known value is written by its name where the rules name them', () => {
    const values = [
        { value: 'hunter2', name: 'SMTP_PASSWORD' },
        { value: 'swordfish', name: 'a name' },
        { value: 'opensesame' },
    ];
    const text = 'hunter2 swordfish opensesame';
    expect(redacted({ known: values, namedKnown: true }, text)).toEqual([
        '[REDACTED:SMTP_PASSWORD] [X] [X]',
        { known: 1, 'known:SMTP_PASSWORD': 1, 'known:a name': 1 },
    ]);
    expect(redacted({ known: values }, text)[0]).toBe('[X] [X] [X]');
    const long = { value: 'hunter2', name: 'N'.repeat(65) };
    expect(redacted({ known: [long], namedKnown: true }, 'hunter2')[0]).toBe('[X]');
    const wide = { value: 'hunter2', name: 'caf\u00e9' };
    expect(redacted({ known: [wide], namedKnown: true }, 'hunter2')[0]).toBe('[X]');
    const empty = { value: 'hunter2', name: '' };
    expect(redacted({ known: [empty], namedKnown: true }, 'hunter2')[0]).toBe('[X]');
});

test('a name of one sign is shown', () => {
    const known = [{ value: 'hunter2', name: 'K' }];
    expect(redacted({ known, namedKnown: true }, 'hunter2')).toEqual([
        '[REDACTED:K]',
        { 'known:K': 1 },
    ]);
});

test('a marker of its own that shares text with a named one is one wall with it, in whatever order they were found', () => {
    // `DB]` ends where the named marker does and is found first, as the shorter of the two.
    const ending = {
        known: [{ value: 'hunter2', name: 'DB' }, { value: 'ACTED' }],
        namedKnown: true,
        marker: 'DB]',
    };
    expect(redacted(ending, '[REDACTED:DB] ACTED')).toEqual(['[REDACTED:DB] DB]', { known: 1 }]);
    // `B]x` starts within the named marker and ends past it, and the wall ends where it does.
    const past = {
        known: [{ value: 'hunter2', name: 'DB' }, { value: 'x' }],
        namedKnown: true,
        marker: 'B]x',
    };
    expect(redacted(past, '[REDACTED:DB]x x')).toEqual(['[REDACTED:DB]x B]x', { known: 1 }]);
    // `ACTED` ends within the named marker, and is found before it, which starts first.
    const within = {
        known: [{ value: 'hunter2', name: 'DB' }, { value: 'RED' }],
        namedKnown: true,
        marker: 'ACTED',
    };
    expect(redacted(within, '[REDACTED:DB] RED')).toEqual(['[REDACTED:DB] ACTED', { known: 1 }]);
});

test('a named marker already there is a wall, and one of a marker of its own is one wall with it', () => {
    const options = { known: [{ value: 'hunter2', name: 'DB' }], namedKnown: true, marker: 'DB]' };
    const text = 'a hunter2 [REDACTED:DB] DB] [REDACTED:OTHER]';
    const once = '[REDACTED:DB]';
    expect(redacted(options, text)).toEqual([
        `a ${once} ${once} DB] [REDACTED:OTHER]`,
        { 'known:DB': 1 },
    ]);
});

test('a line left after the last reading is written as the marker', () => {
    const rules = new Rules('[X]', [{ value: 'hunter2', name: 'DB' }], [], [], true, unspared);
    const written = rules.redacted(utf8('hunter2 and more'), READINGS, new Map());
    expect(written).toEqual(utf8('[X]'));
});

test('a scalar after a quoted key keeps the JSON JSON', () => {
    const redactor = new Redactor({
        keys: { sets: ['credentials'], named: ['pin'] },
        known: [{ value: '4321', name: 'PIN' }],
        namedKnown: true,
    });
    for (const [text, expected] of [
        ['{"pin": 1234, "x": 1}', '{"pin": "[REDACTED]", "x": 1}'],
        ['{"pin":1234}', '{"pin":"[REDACTED]"}'],
        ['{ "pin" :\t-1.5e+3 }', '{ "pin" :\t"[REDACTED]" }'],
        ['"pin": 0', '"pin": "[REDACTED]"'],
        [String.raw`{\"pin\":12}`, String.raw`{\"pin\":\"[REDACTED]\"}`],
        ["{'pin': 12}", "{'pin': '[REDACTED]'}"],
        ['{"pin": 4321}', '{"pin": "[REDACTED:PIN]"}'],
        ['{"pin": 012}', '{"pin": [REDACTED]}'],
        ['[pin] => 12', '[pin] => [REDACTED]'],
        ['{"id_token": true, "password": null}', '{"id_token": true, "password": null}'],
        ['{"password": false}', '{"password": false}'],
        ['{"password": "1234"}', '{"password": "[REDACTED]"}'],
        ['password: 1234', 'password: [REDACTED]'],
        ['password=1234', 'password=[REDACTED]'],
    ] as const) {
        const once = redactor.text(text);
        expect(once, text).toBe(expected);
        expect(redactor.text(once), text).toBe(once);
    }
    for (const [value, text, expected] of [
        [':1234', '{"pin":1234}', '{"pin"[REDACTED]}'],
        ['1234}', '{"pin":1234}', '{"pin":[REDACTED]'],
        ['x', '{"pin":1,"pin":22}', '{"pin":"[REDACTED]","pin":"[REDACTED]"}'],
    ] as const) {
        const around = new Redactor({ keys: { named: ['pin'] }, known: [{ value }] });
        expect(around.text(text), text).toBe(expected);
    }
    // Read again, the marker within its quotes is a wall that cuts it.
    const again = new Redactor({
        keys: { named: ['pin'] },
        shapes: [{ name: 'end', pattern: 'x$' }],
    });
    expect(again.text('{"pin":12} axx')).toBe('{"pin":"[REDACTED]"} a[REDACTED][REDACTED]');
    const taken = (text: string) => again.taken(text).map((secret) => secret.expose());
    expect(taken('{"pin":12} axx')).toEqual(['12', 'x', 'x']);
});

/** A redactor of a plain value and of `known`, each replaced by the text beside it. */
const replacing = (...known: readonly [string, string, string][]) =>
    new Redactor({
        known: [
            { name: 'PLAIN', value: 'abcd' },
            ...known.map(([replacement, name, value]) => ({ replacement, name, value })),
        ],
    });

test('a known value is replaced by a text of its own', () => {
    const redactor = replacing(
        ['<gone>', 'A', 'hunter2'],
        ['<gone>', 'B', 'cdef'],
        ['<host>', 'C', 'fghi'],
        ['<host>', 'D', 'x\ny'],
    );
    for (const [text, expected] of [
        ['a hunter2 b', 'a <gone> b'],
        ['a hunter%32 b', 'a <gone> b'],
        ['abcd fghi cdef', '[REDACTED] <host> <gone>'],
        ['x\ny', '<host>'],
        // What a key takes beside one changes nothing.
        ['password=hunter2x', 'password=<gone>'],
        // Values that are written otherwise overlap: the marker.
        ['abcdef', '[REDACTED]'],
        ['cdefghi', '[REDACTED]'],
        ['password=<gone> <host>', 'password=<gone> <host>'],
    ] as const) {
        expect(redactor.text(text)).toBe(expected);
        expect(redactor.text(expected)).toBe(expected);
        for (let size = 1; size <= text.length; size++) {
            const [out] = streamed(redactor.stream(), chunks(utf8(text), size));
            expect(out, `${text} by ${size}`).toBe(expected);
        }
    }
    expect(whole(redactor, 'hunter2')[1]).toEqual({ 'known:A': 1 });
    const value = { password: '<gone>', note: 'hunter2' };
    expect(redactor.value(value)).toEqual({ password: '<gone>', note: '<gone>' });
});

test('a value with a text of its own is written so whatever else is asked', () => {
    const secret = new Secret('hunter2', 'A');
    const redactor = new Redactor({
        namedKnown: true,
        markerKey: 'k'.repeat(32),
        known: [secret, { value: secret, replacement: '<gone>' }],
    });
    expect(whole(redactor, 'hunter2')).toEqual(['<gone>', { 'known:A': 1 }]);
    // The marker itself is a text like any other, and says nothing of its own.
    const same = replacing(['[REDACTED]', 'A', 'hunter2']);
    expect(same.text('hunter2 abcd')).toBe('[REDACTED] [REDACTED]');
});

test('a text that cannot replace a value is refused and not told', () => {
    for (const text of [
        ...['', '  ', 'ab', '***', 'a\nb', 'xyx'],
        // As the marker begins or ends, or as another replacement does.
        ...['x[RED', ']abc', '[REDACTED', '[REDACTED]x', '<gone>x', 'x<gone>', 'x<go', 'ne>x'],
        // One that holds a known value, its own, another's, or one escaped.
        ...['<hunter2>', '<second>', '<abcd>', '<hunter%32>'],
    ]) {
        const error = thrown(() => replacing(['<gone>', 'A', 'hunter2'], [text, 'B', 'second']));
        expect(error, text).toBeInstanceOf(RuleError);
        expect((error as RuleError).kind, text).toBe('replacement');
        expect(String(error)).not.toContain('hunter');
    }
    const wrong = thrown(() => new Redactor({ known: [{ value: 'a', replacement: 1 } as never] }));
    expect(String(wrong)).toContain('whose replacement is a number');
});

test('a known value too short is shown and told of', () => {
    const redactor = (shortestKnown?: number) =>
        new Redactor({
            shortestKnown,
            known: [
                { name: 'OWN', value: '\u{1F600}\u{1F600}', replacement: '<gone>' },
                { name: 'ONE', value: 'a' },
                new Secret('bc'),
                { name: 'BLANK', value: ' ' },
                { name: 'LONG', value: 'def' },
            ],
        });
    expect(redactor().leftOut).toEqual([]);
    expect(redactor(2).leftOut).toEqual(['ONE']);
    expect(redactor(2).text('a \u{1F600}\u{1F600}')).toBe('a <gone>');
    expect(redactor(3).leftOut).toEqual(['ONE', undefined, 'OWN']);
    expect(redactor(3).handing([]).leftOut).toHaveLength(3);
    expect(redactor(3).text('a bc def')).toBe('a bc [REDACTED]');
    for (const wrong of [0, -1, 1.5, Number.NaN]) {
        expect(() => redactor(wrong), String(wrong)).toThrow(RangeError);
    }
});
