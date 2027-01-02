// What the package hands a module, and how it reads the answers, with a module of its own making that
// answers through the module's interface: every vector, the values JavaScript holds and JSON does
// not, the refusals, and the choice of a module.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { afterEach, expect, test } from 'vitest';

import { Fault } from '@nightworksio/lunarlight-handoff';
import { Secret } from '@nightworksio/lunarlight-secret';

import { vectorsOf } from '../../tools/files.ts';
import { counted } from '../../tools/module.ts';
import { deep } from '../../tools/nesting.ts';
import { quick } from '../../tools/quick.ts';
import { thrown } from '../../tools/thrown.ts';
import { failures } from '../../tools/vectors.ts';
import {
    Alike,
    Gate,
    type Report,
    Redactor,
    RuleError,
    type Spelling,
    TooMany,
    holdsKey,
    reference,
    spelled,
    spellings,
    spellingsInEitherCase,
    useWasm,
    whyNot,
} from '../src/index.ts';
import { VERSION } from '../src/wasm.ts';
import { answer } from './answer.ts';
import { failed, fake } from './fake.ts';
import { TEXTS, VALUES, written } from './values.ts';

afterEach(async () => {
    await useWasm(undefined);
});

/** A redactor of the package's own and one through `module`, made from the same options. */
async function both(module: unknown = fake()): Promise<[Redactor, Redactor]> {
    await useWasm(undefined);
    const own = new Redactor();
    expect(await useWasm(module)).toBe(true);
    return [own, new Redactor()];
}

test('the version is the one of the package', () => {
    const manifest = JSON.parse(
        readFileSync(join(import.meta.dirname, '../package.json'), 'utf8'),
    ) as {
        version: string;
    };
    expect(VERSION).toBe(manifest.version);
});

test('every vector is answered through a module', async () => {
    expect(await useWasm(fake())).toBe(true);
    // Where every mutant runs the tests, instrumented, the vectors of size/ take minutes through a
    // module, past a test's time: each holds up to a million values. vectors.test.ts answers each of
    // them there in a test of its own.
    const vectors = vectorsOf('redact').filter(({ path }) =>
        quick(true, !path.startsWith('size/')),
    );
    expect(await failures(vectors, answer)).toEqual([]);
});

test.each(Object.entries(VALUES))('%s', async (_, value) => {
    const [own, wasm] = await both();
    const [ours, theirs] = [new Map(), new Map()] as [Report, Report];
    const answered = wasm.value(value(), theirs);
    const expected = own.value(value(), ours);
    expect(answered).toStrictEqual(expected);
    expect(written(answered)).toBe(written(expected));
    expect(Object.fromEntries(theirs)).toEqual(Object.fromEntries(ours));
});

test('a report is added to, through a module as without one', async () => {
    const [own, wasm] = await both();
    for (const redactor of [own, wasm]) {
        const report: Report = new Map([['key:password', 2]]);
        redactor.value({ password: 'a', b: 'password=c' }, report);
        expect(Object.fromEntries(report)).toEqual({ 'key:password': 4 });
    }
});

test('a value that holds too many values is refused through a module as without one', async () => {
    const [own, wasm] = await both();
    // What a key keeps is read by an engine and not before, so this is refused by the engine. Where
    // every mutant runs the tests, instrumented, a million objects take minutes, past a test's time:
    // the bound is asked of numbers there, which are read the fastest.
    const most = quick<unknown[]>(
        Array.from({ length: 500_000 }, () => ({ test_pass: 'passed' })),
        Array.from({ length: 1_000_000 }, () => 7),
    );
    for (const redactor of [own, wasm]) {
        const report: Report = new Map([['key:token', 1]]);
        expect(() => redactor.value(most, report)).toThrow(TooMany);
        expect(Object.fromEntries(report)).toEqual({ 'key:token': 1 });
        expect(redactor.value(most.slice(1), report)).toHaveLength(most.length - 1);
    }
});

test('text with half a character is what was given where nothing fired', async () => {
    const [own, wasm] = await both();
    for (const text of TEXTS) {
        const [ours, theirs] = [new Map(), new Map()] as [Report, Report];
        expect(wasm.text(text, theirs)).toBe(own.text(text, ours));
        expect(theirs).toEqual(ours);
    }
    expect(wasm.text('password=a')).toBe('password=[REDACTED]');
});

test('a stream reports what its module has removed so far', async () => {
    const [, wasm] = await both();
    const stream = wasm.stream({ longestLine: 8 });
    const encoder = new TextEncoder();
    expect(stream.push(encoder.encode('password=a\n'))).toEqual(encoder.encode('[REDACTED]\n'));
    expect(Object.fromEntries(stream.report)).toEqual({ overlong: 1 });
    expect(stream.push(encoder.encode('token=b'))).toEqual(new Uint8Array());
    expect(stream.finish()).toEqual(encoder.encode('token=[REDACTED]'));
    expect(Object.fromEntries(stream.report)).toEqual({ overlong: 1, 'key:token': 1 });
});

test('only the rules the package reads are handed over', async () => {
    let given = '';
    let lent: unknown[] = [];
    const module = fake();
    const watched = {
        ...module,
        Redactor: class extends module.Redactor {
            constructor(rules: string, values: string[], names: (string | undefined)[]) {
                super(rules, values, names);
                given = rules;
                lent = [values, names];
            }
        },
    };
    await useWasm(watched);
    const options = {
        marker: '[X]',
        keys: { sets: ['settings'], named: ['a'], holding: ['b'], ending: ['c'], more: 1 },
        shapes: [{ name: 'd', pattern: 'e', proof: 'f', checksum: 'iban', more: 1 }],
        known: [{ value: 'g', name: 'h', more: 1 }],
        references: { named: ['secret'], more: 1 },
        handed: ['i'],
        markerKey: 'j'.repeat(32),
        more: 1,
    } as const;
    new Redactor(options);
    expect(JSON.parse(given)).toEqual({
        marker: '[X]',
        keys: { sets: ['settings'], named: ['a'], holding: ['b'], ending: ['c'] },
        shapes: [{ name: 'd', pattern: 'e', proof: 'f', checksum: 'iban' }],
        known: [0],
        references: { named: ['secret'] },
        handed: [1],
        marker_key: 2,
    });
    // A value the rules know or hand is handed beside them, which name it by its place.
    expect(lent).toEqual([
        ['g', 'i', 'j'.repeat(32)],
        ['h', undefined, undefined],
    ]);
    new Redactor();
    expect(given).toBe('{}');
    expect(lent).toEqual([[], []]);
    // A Secret is handed as its value and its name, as a value written out is.
    new Redactor({
        known: [Secret.named('DB', 'k'), Secret.of('l'), { value: 'm' }],
        handed: [Secret.named('LINK', 'n'), 'o'],
        markerKey: Secret.of('p'.repeat(32)),
    });
    expect(JSON.parse(given)).toEqual({ known: [0, 1, 2], handed: [3, 4], marker_key: 5 });
    expect(lent).toEqual([
        ['k', 'l', 'm', 'n', 'o', 'p'.repeat(32)],
        ['DB', undefined, undefined, undefined, undefined, undefined],
    ]);
    // One with a text of its own is named beside that, and one too short is told of and not handed.
    const redactor = new Redactor({
        shortestKnown: 2,
        known: [
            { value: Secret.named('DB', 'kk'), replacement: '<gone>' },
            { value: 'l', name: 'SHORT' },
            { value: 'mm' },
        ],
    });
    expect(JSON.parse(given)).toEqual({ known: [0], replaced: [{ text: '<gone>', known: [1] }] });
    expect(lent).toEqual([
        ['mm', 'kk'],
        [undefined, 'DB'],
    ]);
    expect(redactor.leftOut).toEqual(['SHORT']);
});

test('a secret of no shape the package reads is refused before a module is asked', async () => {
    let made = 0;
    const module = fake();
    await useWasm({
        ...module,
        Redactor: class extends module.Redactor {
            constructor(rules: string, values: string[], names: (string | undefined)[]) {
                super(rules, values, names);
                made += 1;
            }
        },
    });
    for (const known of [Secret.of('hunter2'), ['hunter2'], [{ name: 'DB' }], [{ value: 7 }]]) {
        expect(thrown(() => new Redactor({ known: known as never }))).toMatchObject({
            name: 'RuleError',
            kind: 'known',
        });
    }
    for (const handed of ['hunter2', [7], [{ value: 'hunter2' }]]) {
        expect(thrown(() => new Redactor({ handed: handed as never }))).toMatchObject({
            name: 'RuleError',
            kind: 'known',
        });
    }
    for (const markerKey of [7, { value: 'hunter2' }, new Secret(7 as never)]) {
        expect(thrown(() => new Redactor({ markerKey: markerKey as never }))).toMatchObject({
            name: 'RuleError',
            kind: 'marker_key',
        });
    }
    expect(made).toBe(0);
});

test('what a module refuses is refused as the package refuses it', async () => {
    await useWasm(fake());
    const refused = (options: object) => {
        try {
            new Redactor(options);
        } catch (error) {
            return error;
        }
        throw new Error('nothing was refused');
    };
    for (const [options, kind] of [
        [{ marker: '' }, 'marker'],
        [{ markerKey: 'short' }, 'marker_key'],
        [{ shapes: [{ name: 'a', pattern: '(?i)a' }] }, 'pattern'],
    ] as const) {
        const error = refused(options);
        expect(error).toBeInstanceOf(RuleError);
        expect(error).toMatchObject({ kind, name: 'RuleError' });
    }
    const typed = refused({ marker: 1 });
    expect(typed).toBeInstanceOf(TypeError);
    expect((typed as TypeError).message).toBe('the request cannot be read, at line 1 column 12');
    const thrown = async (error: unknown) => {
        await useWasm({
            ...fake(),
            Redactor: function Redactor() {
                throw error;
            },
        });
        return refused({});
    };
    const known = await thrown(failed('known', 'too many'));
    expect(known).toBeInstanceOf(RuleError);
    expect(known).toMatchObject({ kind: 'known', message: 'too many' });
    const broken = new RangeError('out of memory');
    expect(await thrown(broken)).toBe(broken);
    expect(await thrown(null)).toBeNull();
    expect(await thrown(failed('other', 'x'))).toMatchObject({ kind: 'other' });
    expect(await thrown(failed('too_many', 'x'))).toBeInstanceOf(TooMany);
});

test('what a key removes through a module is not read, however much of it there is', async () => {
    const [, wasm] = await both();
    const many = Array.from({ length: 1_000_001 }, () => 7);
    expect(wasm.value({ token: many, said: [7] })).toEqual({ token: '[REDACTED]', said: [7] });
});

test('a value with what JSON cannot write is compared by the package itself', async () => {
    await useWasm(fake());
    // Written as JSON, the member that holds nothing is left out, and the two would be alike.
    expect(new Alike().difference({ a: 1, b: undefined }, { a: 1 })?.pointers).toEqual(['/b']);
});

test('a module that does not match is refused, and the last one given decides', async () => {
    const module = fake();
    const refused: unknown[] = [
        fake('0.0.0-other'),
        { versions: module.versions },
        { Redactor: module.Redactor },
        { versions: () => 'null', Redactor: module.Redactor },
        { versions: () => JSON.stringify({ webhook: VERSION }), Redactor: module.Redactor },
        { versions: () => '{', Redactor: module.Redactor },
        Promise.reject(new Error('no such module')),
        null,
        undefined,
        'redact',
    ];
    for (const given of refused) {
        expect(await useWasm(module)).toBe(true);
        expect(await useWasm(given)).toBe(false);
        // The package's own code: a module's redactor would have been asked for its rules.
        expect(new Redactor().text('password=a')).toBe('password=[REDACTED]');
    }
    expect(await useWasm(Promise.resolve(module))).toBe(true);
});

test('a redactor keeps the engine it was made with', async () => {
    let made = 0;
    const module = fake();
    await useWasm({
        ...module,
        Redactor: class extends module.Redactor {
            constructor(rules: string) {
                super(rules);
                made++;
            }
        },
    });
    const wasm = new Redactor();
    await useWasm(undefined);
    const own = new Redactor();
    expect(made).toBe(1);
    expect([wasm.text('token=a'), own.text('token=a')]).toEqual([
        'token=[REDACTED]',
        'token=[REDACTED]',
    ]);
});

test('a refusal says why, and the call made last decides whichever settles first', async () => {
    const module = fake();
    expect(whyNot()).toBe('what was given is no module');
    expect(await useWasm(fake('0.0.0-other'))).toBe(false);
    expect(whyNot()).toBe(`the module carries redact 0.0.0-other, and this package is ${VERSION}`);
    expect(await useWasm({ versions: module.versions })).toBe(false);
    expect(whyNot()).toBe(
        'the module exports no Redactor: it is not started, or was built without redact',
    );
    let settle: (module: unknown) => void = () => undefined;
    const slow = new Promise((resolve) => {
        settle = resolve;
    });
    const [early, late] = [useWasm(slow), useWasm(module)];
    expect(await late).toBe(true);
    settle(undefined);
    expect(await early).toBe(false);
    expect(whyNot()).toBeUndefined();
    let made = 0;
    const counting = class extends module.Redactor {
        constructor(rules: string) {
            super(rules);
            made++;
        }
    };
    expect(await useWasm({ ...module, Redactor: counting })).toBe(true);
    new Redactor();
    expect(made).toBe(1);
});

test('a module is handed the longest line as a whole number of bytes, or none', async () => {
    const module = fake();
    const given: unknown[] = [];
    const watched = {
        ...module,
        Redactor: class extends module.Redactor {
            override stream(longestLine?: number) {
                given.push(longestLine);
                return super.stream(longestLine);
            }
        },
    };
    expect(await useWasm(watched)).toBe(true);
    const redactor = new Redactor();
    for (const longestLine of [8.9, Number.NaN, 2 ** 32 + 3, null, undefined]) {
        redactor.stream({ longestLine });
    }
    redactor.stream();
    expect(() => redactor.stream({ longestLine: -1 })).toThrow(RangeError);
    expect(given).toEqual([8, 0, 3, undefined, undefined, undefined]);
});

test('a report a module added to is in the order of its names, with what it held', async () => {
    const [own, wasm] = await both();
    for (const redactor of [own, wasm]) {
        const report: Report = new Map([['shape:jwt', 1]]);
        redactor.text('token=a password=b', report);
        expect(Array.from(report.keys())).toEqual(['key:password', 'key:token', 'shape:jwt']);
        redactor.value({ said: 'api_key=c' }, report);
        expect(Array.from(report.keys())).toEqual([
            'key:api_key',
            'key:password',
            'key:token',
            'shape:jwt',
        ]);
        const stream = redactor.stream();
        stream.push(new TextEncoder().encode('token=a\n'));
        stream.push(new TextEncoder().encode('api_key=b\n'));
        expect(Array.from(stream.report.keys())).toEqual(['key:api_key', 'key:token']);
    }
});

test('a gate, a comparison, the spellings and the references are handed to a module', async () => {
    const count = counted(fake());
    expect(await useWasm(count.module)).toBe(true);
    const calls = (work: () => unknown): [unknown, number] => {
        const before = count.calls();
        const answered = work();
        return [answered, count.calls() - before];
    };
    const gate = new Gate([new Secret('hunter2')]);
    expect(calls(() => new Gate([new Secret('hunter2')]))[1]).toBe(1);
    expect(calls(() => gate.finds('a aHVudGVyMg b'))).toEqual([true, 1]);
    expect(calls(() => spelled('a b', 'base64'))).toEqual(['YSBi', 1]);
    expect(calls(() => spellings(new Secret('a')).map((one) => one.expose()))).toEqual([
        ['a', 'YQ==', 'YQ'],
        1,
    ]);
    expect(calls(() => spellingsInEitherCase(new Secret('a')))[1]).toBe(1);
    const alike = new Alike();
    expect(calls(() => new Alike())[1]).toBe(1);
    expect(calls(() => alike.difference({ a: [1] }, { a: [2] })?.pointers)).toEqual([['/a/0'], 1]);
    expect(calls(() => alike.difference([1], [1.0]))).toEqual([undefined, 1]);
    // A blank value is handed over too, and the module answers it has no spelling.
    expect(calls(() => spellings(new Secret(' ')))).toEqual([[], 1]);
    expect(calls(() => holdsKey({ named: ['pin'] }, 'PIN'))).toEqual([true, 1]);
    expect(calls(() => holdsKey({ named: ['pin'] }, 'spin'))).toEqual([false, 1]);
    expect(calls(() => reference.isReference('SERVER_TOKEN'))).toEqual([true, 1]);
    expect(calls(() => reference.isReference(new Uint8Array([0x61])))).toEqual([false, 1]);
});

test("a value that is no JSON the module reads is compared by the package's own code", async () => {
    const holed: unknown[] = [1];
    holed[2] = 3;
    const named = Object.assign([1], { more: 1 });
    class Listed extends Array<number> {}
    const cases: [unknown, unknown][] = [
        [undefined, null],
        [[undefined], [null]],
        [{ a: undefined }, {}],
        [Number.NaN, Number.NaN],
        [Number.POSITIVE_INFINITY, Number.POSITIVE_INFINITY],
        [() => 1, () => 1],
        [Symbol.iterator, Symbol.iterator],
        [1n, 1n],
        [new Date(0), new Date(1)],
        [new Map([[1, 2]]), new Map()],
        [Listed.from([1]), [2]],
        [holed, [1, null, 3]],
        [named, [1]],
        ['\ud800', '\ud800'],
        [{ '\udc00': 1 }, { '\udc00': 2 }],
        [deep(128), deep(128, 2)],
        [[1], deep(128)],
    ];
    const count = counted(fake());
    for (const [held, taken] of cases) {
        await useWasm(undefined);
        const own = new Alike().difference(held, taken)?.pointers;
        expect(await useWasm(count.module)).toBe(true);
        const alike = new Alike();
        const before = count.calls();
        expect(alike.difference(held, taken)?.pointers).toEqual(own);
        expect(count.calls(), String(held)).toBe(before);
    }
    const plain: [unknown, unknown][] = [
        [Object.assign(Object.create(null) as object, { a: 1 }), { a: 2 }],
        [deep(127), deep(127, 2)],
        [-0, 0],
        [true, false],
        [null, null],
        ['\ud83d\ude00', '\ud83d\ude00'],
    ];
    for (const [held, taken] of plain) {
        const alike = new Alike();
        const before = count.calls();
        alike.difference(held, taken);
        expect(count.calls()).toBe(before + 1);
    }
});

test('a module is handed the lengths of hexadecimal runs a text can have', async () => {
    const module = fake();
    let given: number[] = [];
    await useWasm({
        ...module,
        Alike: class extends module.Alike {
            constructor(uuids: boolean, hex: Uint32Array, moments: boolean) {
                super(uuids, hex, moments);
                given = Array.from(hex);
            }
        },
    });
    const lengths = [1.5, -1, 0, 1, 2 ** 32, -(2 ** 32 - 1), 4, 2 ** 32 - 1];
    lengths.reduce((alike, digits) => alike.hex(digits), Alike.exact());
    expect(given).toEqual([1, 4, 2 ** 32 - 1]);
});

test('a spelling there is not is refused the same with and without a module', async () => {
    const nothing = 'nothing' as Spelling;
    expect(() => spelled('a', nothing)).toThrow(new TypeError('there is no spelling nothing'));
    await useWasm(fake());
    expect(() => spelled('a', nothing)).toThrow(new TypeError('there is no spelling nothing'));
});

test("a text with half of a pair of surrogates is spelled by the package's own code", async () => {
    const count = counted(fake());
    expect(await useWasm(count.module)).toBe(true);
    const half = 'a\ud800b';
    const before = count.calls();
    expect(spelled(half, 'written')).toBe(half);
    expect(spelled(half, 'base64')).toBe('Ye+/vWI=');
    expect(spellings(new Secret(half)).map((one) => one.expose())).toContain(half);
    expect(count.calls()).toBe(before);
});

test('what a module refuses of a gate is refused as the package refuses it', async () => {
    const thrown = async (error: unknown) => {
        await useWasm({
            ...fake(),
            Gate: function Gate() {
                throw error;
            },
        });
        try {
            new Gate([new Secret('hunter2')]);
        } catch (caught) {
            return caught;
        }
        throw new Error('nothing was refused');
    };
    const known = await thrown(failed('known', 'too many'));
    expect(known).toBeInstanceOf(RuleError);
    expect(known).toMatchObject({ kind: 'known', message: 'too many' });
    expect(await thrown(failed('request', 'unread'))).toBeInstanceOf(TypeError);
});

test('a module without a part of redact is refused', async () => {
    for (const part of ['Gate', 'Alike', 'spelled', 'spellings', 'holdsKey', 'isReference']) {
        const module = Object.fromEntries(Object.entries(fake()).filter(([name]) => name !== part));
        expect(await useWasm(module)).toBe(false);
        expect(whyNot()).toBe(
            `the module exports no ${part}: it is not started, or was built without redact`,
        );
    }
});

test('a module that broke off answers nothing more, through anything that was made of it', async () => {
    const trapping = (): never => {
        throw Object.assign(new Error('unreachable'), { name: 'RuntimeError' });
    };
    expect(await useWasm({ ...fake(), isReference: trapping })).toBe(true);
    const redactor = new Redactor();
    const stream = redactor.stream();
    const gate = new Gate([new Secret('hunter2')]);
    const alike = new Alike();
    expect(redactor.text('token=a')).toBe('token=[REDACTED]');
    const asks: (() => unknown)[] = [
        // The first breaks it off, and each after it is asked of a module that did.
        () => reference.isReference('SERVER_TOKEN'),
        () => redactor.text('token=a'),
        () => redactor.taken('token=a'),
        () => redactor.scan('token=a'),
        () => redactor.value({ token: 'a' }),
        () => redactor.stream(),
        () => stream.push(new Uint8Array([0x61])),
        () => stream.finish(),
        () => gate.finds('hunter2'),
        () => alike.difference([1], [2]),
        () => spelled('a', 'base64'),
        () => spellings(new Secret('a')),
        () => holdsKey({ named: ['pin'] }, 'PIN'),
        () => new Redactor(),
        () => new Gate([new Secret('hunter2')]),
        () => new Alike(),
    ];
    for (const [at, ask] of asks.entries()) {
        expect(ask, String(at)).toThrow(Fault);
    }
    expect(whyNot()).toContain('the module broke off');
});
