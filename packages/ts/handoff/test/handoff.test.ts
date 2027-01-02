import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import {
    type Exports,
    Fault,
    ModuleRequired,
    dateOf,
    handoff,
    instantOf,
    opened,
    settled,
    through,
} from '../src/index.ts';
import { BROKEN, FAULT, translated } from '../src/thrown.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

interface Module extends Exports {
    readonly read: () => string;
}

const made = (version = '1.0.0', name = 'a'): Module => ({
    versions: () => JSON.stringify({ statement: version }),
    read: () => name,
});

const fresh = () => handoff<Module>('statement', '1.0.0', ['read']);

/** A promise, and the way to settle it later. */
function later<T>(): { readonly promise: Promise<T>; readonly settle: (value: T) => void } {
    let settle: (value: T) => void = () => undefined;
    const promise = new Promise<T>((resolve) => {
        settle = resolve;
    });
    return { promise, settle };
}

test('the cases that run inside workerd are answered here', async () => {
    expect(await failures(cases(), answer)).toEqual([]);
});

test('an instant is the milliseconds of a date, named as such', () => {
    const at = new Date('1969-12-31T23:59:59.500Z');
    expect(JSON.stringify(instantOf(at))).toBe('{"milliseconds":-500}');
    expect(dateOf({ milliseconds: -500 })).toEqual(at);
});

test('a module that matches is used, given as it is or as a promise', async () => {
    const held = fresh();
    expect([held.module(), held.whyNot()]).toEqual([undefined, 'no module was given']);
    const module = made();
    expect(await held.useWasm(module)).toBe(true);
    expect([held.module(), held.whyNot()]).toEqual([module, undefined]);
    const other = made();
    expect(await held.useWasm(Promise.resolve(other))).toBe(true);
    expect(held.module()).toBe(other);
    // The exports of a module may be a function with fields, as a default export is.
    const callable = Object.assign(() => undefined, made());
    expect(await held.useWasm(callable)).toBe(true);
    expect(held.module()).toBe(callable);
});

test('a module that does not match is refused, with why, and the own code is put back', async () => {
    const built = 'it is not started, or was built without statement';
    const refused: [unknown, string][] = [
        [undefined, 'what was given is no module'],
        [null, 'what was given is no module'],
        ['statement', 'what was given is no module'],
        [7, 'what was given is no module'],
        [{}, `the module exports no versions: ${built}`],
        [{ ...made(), versions: '1.0.0' }, `the module exports no versions: ${built}`],
        [{ ...made(), read: undefined }, `the module exports no read: ${built}`],
        [made('1.0.1'), 'the module carries statement 1.0.1, and this package is 1.0.0'],
        [made(''), 'the module carries statement , and this package is 1.0.0'],
        [
            { ...made(), versions: () => '{"redact":"1.0.0"}' },
            'the module names no version of statement',
        ],
        [
            { ...made(), versions: () => '{"statement":1}' },
            'the module names no version of statement',
        ],
        [{ ...made(), versions: () => 'null' }, 'the module names no version of statement'],
    ];
    const failing = 'the module could not be loaded, or could not say its versions';
    refused.push(
        [Promise.reject(new Error('no such module: /srv/app')), failing],
        [{ ...made(), versions: () => '{' }, failing],
        [
            {
                ...made(),
                versions: () => {
                    throw new Error('the module is not started');
                },
            },
            failing,
        ],
    );
    const held = fresh();
    for (const [given, why] of refused) {
        expect(await held.useWasm(made())).toBe(true);
        expect(held.whyNot()).toBeUndefined();
        expect(await held.useWasm(given)).toBe(false);
        expect([held.module(), held.whyNot()]).toEqual([undefined, why]);
    }
});

test('a package that asks for nothing but the versions takes a module that has them', async () => {
    const held = handoff<Exports>('locale', '2.0.0', []);
    expect(await held.useWasm({ versions: () => '{"locale":"2.0.0"}' })).toBe(true);
});

test('the call made last decides, whichever settles first', async () => {
    const held = fresh();
    const [first, second] = [made('1.0.0', 'first'), made('1.0.0', 'second')];
    const [slow, fast] = [later<Module>(), later<Module>()];
    const [early, late] = [held.useWasm(slow.promise), held.useWasm(fast.promise)];
    fast.settle(second);
    expect(await late).toBe(true);
    expect(held.module()).toBe(second);
    slow.settle(first);
    expect(await early).toBe(false);
    expect([held.module(), held.whyNot()]).toEqual([second, undefined]);
});

test('a call that was overtaken changes nothing, whatever it was given', async () => {
    const held = fresh();
    const module = made();
    // A refusal that settles after a later module was taken does not put the own code back.
    const slow = later<unknown>();
    const [early, late] = [held.useWasm(slow.promise), held.useWasm(module)];
    expect(await late).toBe(true);
    slow.settle(null);
    expect(await early).toBe(false);
    expect([held.module(), held.whyNot()]).toEqual([module, undefined]);
    // A module that settles after a later refusal is not used.
    const other = later<unknown>();
    const [before, after] = [held.useWasm(other.promise), held.useWasm(made('2.0.0'))];
    expect(await after).toBe(false);
    other.settle(made());
    expect(await before).toBe(false);
    expect(held.module()).toBeUndefined();
    expect(held.whyNot()).toBe('the module carries statement 2.0.0, and this package is 1.0.0');
});

test('the choice in place stays until the last call settles', async () => {
    const held = fresh();
    const module = made();
    expect(await held.useWasm(module)).toBe(true);
    const slow = later<unknown>();
    const pending = held.useWasm(slow.promise);
    expect([held.module(), held.whyNot()]).toEqual([module, undefined]);
    slow.settle(undefined);
    expect(await pending).toBe(false);
    expect(held.module()).toBeUndefined();
});

test('two hand-offs keep a module each', async () => {
    const [one, other] = [fresh(), fresh()];
    expect(await one.useWasm(made())).toBe(true);
    expect(other.module()).toBeUndefined();
    expect(other.whyNot()).toBe('no module was given');
});

class Kind extends Error {
    readonly kind: string;

    constructor(kind: string, message: string) {
        super(message);
        this.kind = kind;
    }
}

const own = (kind: string, said: string) =>
    kind === 'known' ? new RangeError(`${kind}: ${said}`) : undefined;

test('what a module says beside its message is handed to the package as it is', () => {
    const asked: unknown[] = [];
    const told = (kind: string, said: string, detail: unknown) => {
        asked.push(detail);
        return new RangeError(`${kind}: ${said}`);
    };
    const timed = Object.assign(new Kind('late', 'too late'), { detail: { timing: 'expired' } });
    expect(translated(timed, told)).toEqual(new RangeError('late: too late'));
    translated(new Kind('late', 'too late'), told);
    expect(asked).toEqual([{ timing: 'expired' }, {}]);
});

test('what a module throws is read by its kind', () => {
    expect(translated(new Kind('request', 'no JSON'), own)).toEqual(new TypeError('no JSON'));
    expect(translated(new Kind('request', 'no JSON'), own)).toBeInstanceOf(TypeError);
    expect(translated(new Kind('known', 'short'), own)).toEqual(new RangeError('known: short'));
    expect(translated({ kind: 'known' }, own)).toEqual(new RangeError('known: undefined'));
    const asked: string[] = [];
    translated(new Kind('request', 'no JSON'), (kind) => asked.push(kind));
    expect(asked).toEqual([]);
});

test('what has no kind, or one the package does not know, is thrown as it was', () => {
    const asked: unknown[] = [];
    const none = (kind: unknown) => {
        asked.push(kind);
        return undefined;
    };
    const thrown = [new Kind('other', 'a'), new Error('a'), { kind: 7 }, { kind: null }];
    for (const error of [...thrown, 'a', null, undefined]) {
        expect(translated(error, none)).toBe(error);
    }
    expect(asked).toEqual(['other']);
});

/** What a panic of a module comes to. */
const trap = (): Error => Object.assign(new Error('unreachable'), { name: 'RuntimeError' });

/** What a call that throws `error` does. */
const throwing = (error: unknown) => (): never => {
    throw error;
};

test('a trap of the module is a fault, which the package may name', () => {
    const fault = translated(trap(), own);
    expect(fault).toBeInstanceOf(Fault);
    expect(fault).toMatchObject({
        kind: FAULT,
        name: 'Fault',
        message: 'the library broke off where it panicked',
    });
    const asked: [string, string, unknown][] = [];
    const named = translated(trap(), (kind, said, detail) => {
        asked.push([kind, said, detail]);
        return new RangeError(said);
    });
    expect(named).toEqual(new RangeError('the library broke off where it panicked'));
    expect(asked).toEqual([['fault', 'the library broke off where it panicked', {}]]);
    expect(translated(new Error('unreachable'), own)).toEqual(new Error('unreachable'));
});

test('a call is answered, or throws what its error is read as', async () => {
    const module = made();
    expect(through(module, () => 7, own)).toBe(7);
    expect(await settled(module, () => 7, own)).toBe(7);
    expect(await settled(module, () => Promise.resolve(8), own)).toBe(8);
    const other = new Error('a');
    for (const [error, read] of [
        [new Kind('request', 'no JSON'), new TypeError('no JSON')],
        [new Kind('known', 'short'), new RangeError('known: short')],
        [other, other],
    ] as const) {
        expect(() => through(module, throwing(error), own)).toThrow(read);
        await expect(settled(module, throwing(error), own)).rejects.toThrow(read);
        await expect(settled(module, () => Promise.reject(error), own)).rejects.toThrow(read);
    }
    // None of them broke the module off.
    expect(through(module, () => 7, own)).toBe(7);
});

test('a module that broke off is asked nothing more, by any package that holds it', async () => {
    const [one, another] = [fresh(), fresh()];
    const module = made();
    expect(await one.useWasm(module)).toBe(true);
    // A package may hold a copy of the exports, which are the same start of the module.
    expect(await another.useWasm({ ...module })).toBe(true);
    expect(() => through(module, throwing(trap()), own)).toThrow(Fault);
    let calls = 0;
    const counting = () => {
        calls++;
    };
    for (const held of [one, another]) {
        const asked = held.module() ?? made();
        expect(() => {
            through(asked, counting, own);
        }).toThrow(Fault);
        await expect(settled(asked, counting, own)).rejects.toThrow(Fault);
        // The package may name it as it names the first.
        expect(() => {
            through(asked, counting, () => new RangeError('named'));
        }).toThrow('named');
        expect(held.whyNot()).toBe(BROKEN);
    }
    expect(calls).toBe(0);
    // Given again it is refused, and a module started anew answers.
    expect(await one.useWasm(module)).toBe(false);
    expect([one.module(), one.whyNot()]).toEqual([undefined, BROKEN]);
    await expect(one.requireWasm({ ...module })).rejects.toThrow(
        `the module is required for statement, and ${BROKEN}`,
    );
    const anew = made();
    expect(await one.useWasm(anew)).toBe(true);
    expect([one.module(), one.whyNot()]).toEqual([anew, undefined]);
    through(anew, counting, own);
    expect(calls).toBe(1);
});

test('a stack that ran out within a module breaks it off as a trap does, and no other error does', async () => {
    const named = (name: string, message: string) => Object.assign(new Error(message), { name });
    for (const error of [
        trap(),
        new RangeError('Maximum call stack size exceeded'),
        named('InternalError', 'too much recursion'),
    ]) {
        const [thrown, rejected] = [made(), made()];
        expect(() => through(thrown, throwing(error), own)).toThrow(Fault);
        expect(() => through(thrown, () => 7, own)).toThrow(Fault);
        await expect(settled(rejected, () => Promise.reject(error), own)).rejects.toThrow(Fault);
        expect(() => through(rejected, () => 7, own)).toThrow(Fault);
    }
    for (const error of [
        new RangeError('Invalid array length'),
        new Error('Maximum call stack size exceeded'),
        { name: 'RuntimeError' },
        null,
    ]) {
        const module = made();
        const caught = await settled(module, throwing(error), own).catch((one: unknown) => one);
        expect(caught).toBe(error);
        expect(through(module, () => 7, own)).toBe(7);
    }
});

test('the module of a required call is taken by one call of either name', async () => {
    const held = fresh();
    expect(await held.useWasm(made(), {})).toBe(true);
    expect(await held.useWasm(made(), { required: false })).toBe(true);
    expect(held.required()).toBe(false);
    expect(await held.useWasm(made(), { required: true })).toBe(true);
    expect(held.required()).toBe(true);
    await expect(held.useWasm(made('2.0.0'), { required: true })).rejects.toThrow(ModuleRequired);
});

test('a module required is used, and none in its place refuses every call from then on', async () => {
    const held = fresh();
    expect(held.required()).toBe(false);
    const module = made();
    await held.requireWasm(module);
    expect([held.module(), held.required()]).toEqual([module, true]);
    // A module refused later leaves none in use, and the own code does not answer in its place.
    expect(await held.useWasm(made('2.0.0'))).toBe(false);
    expect(() => held.module()).toThrow(
        new ModuleRequired(
            'statement',
            'the module carries statement 2.0.0, and this package is 1.0.0',
        ),
    );
    expect(await held.useWasm(module)).toBe(true);
    expect(held.module()).toBe(module);
});

test('a module required and refused rejects, with why', async () => {
    const held = fresh();
    const refused = held.requireWasm(made('1.0.1'));
    await expect(refused).rejects.toBeInstanceOf(ModuleRequired);
    await expect(held.requireWasm(undefined)).rejects.toMatchObject({
        name: 'ModuleRequired',
        kind: 'module_required',
        engine: 'statement',
        message: 'the module is required for statement, and what was given is no module',
    });
    expect(() => held.module()).toThrow('the module is required for statement');
    // A require overtaken by a later call says so, and requires all the same.
    const slow = later<Module>();
    const first = held.requireWasm(slow.promise);
    await held.useWasm(undefined);
    slow.settle(made());
    await expect(first).rejects.toThrow('a later call was made in its place');
});

test('a credential beside an answer is read at the place the answer names it by', () => {
    const json = JSON.stringify({ token: { secret: 1 }, hash: 'h', issued: 7, more: null, of: {} });
    expect(opened({ json, secrets: ['a', 'b'] })).toEqual({
        token: 'b',
        hash: 'h',
        issued: 7,
        more: null,
        of: {},
    });
    expect(opened({ json: '{"id": {"secret": 0}}', secrets: [''] })).toEqual({ id: '' });
});

test("a place that holds no credential is the module's fault", () => {
    const json = '{"id": {"secret": 0}}';
    for (const answer of [{ json }, { json, secrets: [] }, { json, secrets: [1] }]) {
        expect(() => opened(answer)).toThrow(Fault);
    }
});
