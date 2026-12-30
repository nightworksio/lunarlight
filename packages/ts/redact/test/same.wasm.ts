// What JavaScript means beyond JSON is settled by the package before the module is asked, so the
// module's redactor answers what the package's own does for values JSON cannot write, and nothing
// about it shows a known value.
import { inspect } from 'node:util';

import { beforeAll, expect, test } from 'vitest';

import { Secret } from '@nightworksio/lunarlight-secret';

import { built, counted } from '../../tools/module.ts';
import { deep } from '../../tools/nesting.ts';
import { thrown } from '../../tools/thrown.ts';
import {
    Alike,
    Gate,
    type Options,
    type Report,
    Redactor,
    RuleError,
    holdsKey,
    reference,
    spelled,
    spellings,
    spellingsInEitherCase,
    useWasm,
} from '../src/index.ts';
import { TEXTS, VALUES, written } from './values.ts';

const module = await built('redact');
const count = counted(module);

/** A redactor of the package's own and one of the module, made from `options`. */
async function both(options: Options = {}): Promise<[Redactor, Redactor]> {
    await useWasm(undefined);
    const own = new Redactor(options);
    expect(await useWasm(count.module)).toBe(true);
    return [own, new Redactor(options)];
}

let own: Redactor;
let wasm: Redactor;

beforeAll(async () => {
    [own, wasm] = await both();
});

function same(value: () => unknown): void {
    const [ours, theirs] = [new Map(), new Map()] as [Report, Report];
    const before = count.calls();
    const answered = wasm.value(value(), theirs);
    expect(count.calls()).toBeGreaterThan(before);
    const expected = own.value(value(), ours);
    expect(answered).toStrictEqual(expected);
    expect(written(answered)).toBe(written(expected));
    expect(Object.fromEntries(theirs)).toEqual(Object.fromEntries(ours));
}

test.each(Object.entries(VALUES))('%s', (_, value) => {
    same(value);
});

test('text with half a character is what was given where nothing fired', () => {
    for (const text of TEXTS) {
        const [ours, theirs] = [new Map(), new Map()] as [Report, Report];
        expect(wasm.text(text, theirs)).toBe(own.text(text, ours));
        expect(theirs).toEqual(ours);
    }
});

test("a stream answers and reports as the package's own", () => {
    const encoder = new TextEncoder();
    const pieces = ['pass', 'word=hunter2\nAuthorization: Bearer abc', 'def\n'];
    const ours = own.stream({ longestLine: 30 });
    const theirs = wasm.stream({ longestLine: 30 });
    for (const piece of pieces) {
        expect(theirs.push(encoder.encode(piece))).toEqual(ours.push(encoder.encode(piece)));
        expect(theirs.report).toEqual(ours.report);
    }
    expect(theirs.finish()).toEqual(ours.finish());
    expect(theirs.report).toEqual(ours.report);
});

test('a marker is drawn, and a text scanned, as by the package itself', async () => {
    const [ours, theirs] = await both({ markerKey: 'a key for tests, and for no log!!' });
    const text = 'é password=hunter2\r\nAuthorization: Bearer hunter2';
    const before = count.calls();
    expect(theirs.text(text)).toBe(ours.text(text));
    expect(theirs.scan(text)).toEqual(ours.scan(text));
    expect(theirs.value({ token: 'hunter2', password: 1 })).toEqual({
        token: '[REDACTED:~d1c32dd6]',
        password: '[REDACTED]',
    });
    expect(count.calls()).toBeGreaterThan(before);
});

test('a rule that cannot be made is refused by the same kind', async () => {
    const refused: Options[] = [
        { marker: '' },
        { markerKey: 'x'.repeat(31) },
        { shapes: [{ name: 'a', pattern: '(?i)a' }] },
        { shapes: [{ name: 'a', pattern: 'b', proof: '(?i)c' }] },
    ];
    for (const options of refused) {
        await useWasm(undefined);
        const ours = thrown(() => new Redactor(options));
        await useWasm(count.module);
        const theirs = thrown(() => new Redactor(options));
        expect(theirs).toBeInstanceOf(RuleError);
        expect((theirs as RuleError).kind).toBe((ours as RuleError).kind);
        // The words are the same. Where in a pattern its fault is, the engines count each their own way.
        const said = (error: unknown) => (error as RuleError).message.replace(/ at \d+$/, '');
        expect(said(theirs)).toBe(said(ours));
    }
    expect(thrown(() => new Redactor({ marker: 1 as unknown as string }))).toBeInstanceOf(
        TypeError,
    );
});

test('nothing of a redactor the module holds shows a known value', async () => {
    const secret = ['hun', 'ter', '2-wasm'].join('');
    const [, redactor] = await both({ known: [{ value: secret, name: 'DB' }] });
    const stream = redactor.stream();
    for (const shown of [redactor, stream]) {
        expect(inspect(shown, { showHidden: true, depth: Number.POSITIVE_INFINITY })).not.toContain(
            secret,
        );
        expect(JSON.stringify(shown)).not.toContain(secret);
    }
    expect(redactor.text(`a ${secret} b`)).toBe('a [REDACTED] b');
    const refused = thrown(() => new Redactor({ marker: '', known: [{ value: secret }] }));
    expect(inspect(refused, { showHidden: true })).not.toContain(secret);
});

/** What `work` answers without the module, and then through it, and whether it reached it. */
async function twice<T>(work: () => T): Promise<[T, T, boolean]> {
    await useWasm(undefined);
    const own = work();
    expect(await useWasm(count.module)).toBe(true);
    const before = count.calls();
    const theirs = work();
    return [own, theirs, count.calls() > before];
}

/**
 * Where `taken` first differs from `held`, without the module and then through it, and whether the
 * comparison reached it. An `Alike` made while the module is in use is made in it, so it is made
 * before the calls are counted, and what is counted is the comparison alone.
 */
async function differences(
    held: unknown,
    taken: unknown,
): Promise<[readonly string[] | undefined, readonly string[] | undefined, boolean]> {
    await useWasm(undefined);
    const own = new Alike().difference(held, taken)?.pointers;
    expect(await useWasm(count.module)).toBe(true);
    const alike = new Alike();
    const before = count.calls();
    const theirs = alike.difference(held, taken)?.pointers;
    return [own, theirs, count.calls() > before];
}

test('values as deep as the engine reads are compared by it, and deeper ones without it', async () => {
    for (const [levels, reached] of [
        [126, true],
        [127, true],
        [128, false],
        [2_000, false],
    ] as const) {
        const [own, theirs, through] = await differences(deep(levels), deep(levels, 2));
        expect(theirs).toEqual(own);
        expect(through, String(levels)).toBe(reached);
    }
    const documents = JSON.stringify(deep(127));
    const [own, theirs] = await twice(
        () => new Alike().difference([documents], [JSON.stringify(deep(127, 2))])?.pointers,
    );
    expect(theirs).toEqual(own);
});

test('numbers and texts JSON writes one way are compared by the module as by the package', async () => {
    const pairs: [unknown, unknown][] = [
        [-0, 0],
        [1e21, 1e21],
        [0.1 + 0.2, 0.3],
        [2 ** 53, 2 ** 53 + 2],
        [Number.MAX_VALUE, Number.MAX_VALUE],
        [5e-324, 0],
        ['\u{1F600}', '\u{1F600}'],
        [
            { '\u{10000}': 1, '\uffff': 1 },
            { '\u{10000}': 1, '\uffff': 2 },
        ],
        [Object.assign(Object.create(null) as object, { b: [1] }), { b: [1, 2] }],
    ];
    for (const [held, taken] of pairs) {
        const [own, theirs, through] = await differences(held, taken);
        expect(theirs).toEqual(own);
        expect(through).toBe(true);
    }
});

test('a text with half of a pair of surrogates is spelled as the package spells it', async () => {
    for (const value of ['a\ud800b', '\udc00', 'é \u{1F600}']) {
        const [own, theirs] = await twice(() => [
            spelled(value, 'written'),
            spelled(value, 'base64'),
            spellings(new Secret(value)).map((one) => one.expose()),
            spellingsInEitherCase(new Secret(value)).map((one) => one.expose()),
        ]);
        expect(theirs).toEqual(own);
    }
});

test('a name with half of a pair of surrogates is read as the package reads it', async () => {
    for (const name of ['A\ud800', '\udc00', 'SERVER_TOKEN', new Uint8Array([0x41, 0xff])]) {
        const [own, theirs] = await twice(() => reference.isReference(name));
        expect(theirs).toEqual(own);
    }
});

test('a name is held by the keys the module holds it by', async () => {
    const keys = { sets: ['credentials', 'settings'], ending: ['_pin'] } as const;
    for (const name of ['DB_PASSWORD', 'dbPass', 'compass', 'door-pin', 'qbt.sid', 'a\ud800']) {
        const [own, theirs] = await twice(() => holdsKey(keys, name));
        expect(theirs).toEqual(own);
    }
});

test('nothing of a gate the module holds shows a secret', async () => {
    const secret = ['hun', 'ter', '2-gate'].join('');
    const [, gate, through] = await twice(() => new Gate([new Secret(secret)]));
    expect(through).toBe(true);
    expect(inspect(gate, { showHidden: true, depth: Number.POSITIVE_INFINITY })).not.toContain(
        secret,
    );
    expect(JSON.stringify(gate)).not.toContain(secret);
    expect(gate.finds(`a ${btoa(secret)} b`)).toBe(true);
});
