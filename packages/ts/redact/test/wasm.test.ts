// What the package hands a module, and how it reads the answers, with a module of its own making that
// answers through the module's interface: every vector, the values JavaScript holds and JSON does
// not, the refusals, and the choice of a module.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { afterEach, expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { type Report, Redactor, RuleError, TooMany, useWasm, whyNot } from '../src/index.ts';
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
    expect(await failures(vectorsOf('redact'), answer)).toEqual([]);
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
    // What a key keeps is read by an engine and not before, so this is refused by the engine.
    const kept = Array.from({ length: 500_000 }, () => ({ test_pass: 'passed' }));
    for (const redactor of [own, wasm]) {
        const report: Report = new Map([['key:token', 1]]);
        expect(() => redactor.value(kept, report)).toThrow(TooMany);
        expect(Object.fromEntries(report)).toEqual({ 'key:token': 1 });
        expect(redactor.value(kept.slice(1), report)).toHaveLength(499_999);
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
    const module = fake();
    const watched = {
        ...module,
        Redactor: class extends module.Redactor {
            constructor(rules: string) {
                super(rules);
                given = rules;
            }
        },
    };
    await useWasm(watched);
    const options = {
        marker: '[X]',
        keys: { sets: ['settings'], named: ['a'], holding: ['b'], ending: ['c'], more: 1 },
        shapes: [{ name: 'd', pattern: 'e', proof: 'f', more: 1 }],
        known: [{ value: 'g', name: 'h', more: 1 }],
        more: 1,
    } as const;
    new Redactor(options);
    expect(JSON.parse(given)).toEqual({
        marker: '[X]',
        keys: { sets: ['settings'], named: ['a'], holding: ['b'], ending: ['c'] },
        shapes: [{ name: 'd', pattern: 'e', proof: 'f' }],
        known: [{ value: 'g', name: 'h' }],
    });
    new Redactor();
    expect(given).toBe('{}');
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
            versions: () => JSON.stringify({ redact: VERSION }),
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
    expect(await thrown(null)).toBe(null);
    expect(await thrown(failed('other', 'x'))).toMatchObject({ kind: 'other' });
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
