import { existsSync, globSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

import { expect, test } from 'vitest';

import { CRATE_ONLY, PASSED_OVER, crateOnlyIn, partOf, repository, vectorsOf } from './files.ts';
import { unwritable } from '@nightworksio/lunarlight-http';

import {
    drawing,
    failures,
    fields,
    headerPlaces,
    hexBytes,
    kinded,
    list,
    mostBytesPlaces,
    number,
    optional,
    placesNamed,
    received,
    sent,
    text,
    vector,
} from './vectors.ts';

const written = (input: object, expect: object, more = {}, component = 'a') =>
    vector('a/case.json', JSON.stringify({ component, case: 'case', input, expect, ...more }));

class Kind extends Error {
    readonly kind = 'wrong';
}

test('a vector is read without its seams, of a component whose vectors have them', () => {
    for (const component of ['forge', 'oauth', 'openid', 'redact', 'webhook']) {
        expect(written({ 'a<>b': 'c<><>d' }, { ok: '<>' }, {}, component)).toEqual({
            path: 'a/case.json',
            input: { ab: 'cd' },
            expect: { ok: '' },
        });
    }
    expect(written({ 'a<>b': 'c<>d' }, { ok: '<>' }, {}, 'statement')).toEqual({
        path: 'a/case.json',
        input: { 'a<>b': 'c<>d' },
        expect: { ok: '<>' },
    });
    expect(() => vector('a/case.json', '[]')).toThrow('is no object');
    expect(() => vector('a/case.json', 'null')).toThrow('null is no object');
    expect(() => vector('a/case.json', '"forge"')).toThrow('"forge" is no object');
});

test('a vector with a key that is not known is refused', () => {
    expect(() => written({}, {}, { more: 1 })).toThrow('does not know how to answer more');
    expect(() => fields({ a: 1, b: 2, c: 3 }, ['a'])).toThrow('answer b, c');
    expect(fields({ a: 1 })).toEqual({ a: 1 });
});

test('what is not of its type is refused', () => {
    for (const value of [null, [], 'a', undefined]) {
        expect(() => fields(value)).toThrow('is no object');
    }
    expect(() => list({})).toThrow('{} is no list');
    expect(() => text(1)).toThrow('1 is no text');
    expect(() => number('1')).toThrow('"1" is no number');
    expect(number(-0.5)).toBe(-0.5);
    expect(() => optional(null)).toThrow('null is no text');
    expect([list(undefined), list([1]), optional(undefined), optional('a')]).toEqual([
        [],
        [1],
        undefined,
        'a',
    ]);
});

test('an answer is its value or the kind of its error, in any order of fields', async () => {
    const vectors = [
        written({ a: { b: [1], c: 2 } }, { ok: { c: 2, b: [1] } }),
        written({ a: null }, { ok: null }),
        written({ a: 1 }, { ok: 2 }),
        written({}, { error: 'wrong' }),
        written({ throws: true }, { error: 'wrong' }),
    ];
    const answer = ({ a, throws }: { readonly a?: unknown; readonly throws?: unknown }) => {
        if (throws === true) {
            throw new TypeError('broken');
        }
        if (a === undefined) {
            throw new Kind();
        }
        return Promise.resolve(a);
    };
    expect(await failures(vectors, answer)).toEqual([
        'a/case.json\n  expected {"ok":2}\n  answered {"ok":1}',
        'a/case.json\n  expected {"error":"wrong"}\n  answered {"thrown":"TypeError: broken"}',
    ]);
});

test('a refusal is named by its kind and the places the component reads of it', async () => {
    const answer = () => {
        throw new Kind();
    };
    const vectors = [written({}, { error: 'wrong', field: 'hour' })];
    expect(await failures(vectors, answer, () => ({ field: 'hour' }))).toEqual([]);
    expect(await failures(vectors, answer)).toEqual([
        'a/case.json\n  expected {"error":"wrong","field":"hour"}\n  answered {"error":"wrong"}',
    ]);
});

test('a refusal names each place it sets, and leaves out the ones it does not', () => {
    const lined = placesNamed('line', 'at');
    expect(lined({ kind: 'syntax', line: 3, at: 7, other: 1 })).toEqual({ line: 3, at: 7 });
    expect(lined({ kind: 'syntax', line: 3 })).toEqual({ line: 3 });
    expect(lined({ kind: 'too_large', line: undefined })).toStrictEqual({});
    expect(Object.keys(lined({ kind: 'syntax', line: undefined, at: 7 }))).toEqual(['at']);
    expect(lined(new Kind())).toStrictEqual({});
});

test('a refusal of an answer too long names the most bytes read, and any other refusal nothing', () => {
    expect(mostBytesPlaces({ kind: 'too_large', mostBytes: 4096 })).toEqual({ most_bytes: 4096 });
    expect(mostBytesPlaces({ kind: 'too_large', mostBytes: undefined })).toStrictEqual({});
    expect(mostBytesPlaces(new Kind())).toStrictEqual({});
    expect(mostBytesPlaces(undefined)).toStrictEqual({});
});

test("http's refusal of a header names its byte, and any other refusal nothing", () => {
    expect(headerPlaces(unwritable('Accept', 'a\nb'))).toEqual({ at: 1 });
    expect(headerPlaces(new Kind())).toEqual({});
    expect(headerPlaces(undefined)).toEqual({});
});

test('vectors sent to another runtime are received as they are, a negative zero among them', () => {
    const vectors = [
        { path: 'a', input: { n: -0, m: [0, -0], text: 'negative zero' }, expect: { ok: '-0' } },
        { path: 'b', input: { text: 'negative zero!' }, expect: { ok: -0 } },
    ];
    const back = received(sent(vectors));
    expect(back).toEqual(vectors);
    expect(Object.is(back[0]?.input['n'], -0)).toBe(true);
    expect((back[0]?.input['m'] as number[]).map((n) => Object.is(n, -0))).toEqual([false, true]);
    expect(back[0]?.input['text']).toBe('negative zero');
    expect(back[1]?.input['text']).toBe('negative zero!');
    expect(Object.is((back[1]?.expect as { ok: number }).ok, -0)).toBe(true);
    expect(JSON.parse(sent(vectors))).toHaveProperty('zero', 'negative zero!!');
    expect(received(sent([]))).toEqual([]);
});

test('a vector the crate alone answers is passed over', () => {
    expect(existsSync(join(repository, 'vectors/messageformat/placeholder', CRATE_ONLY))).toBe(
        true,
    );
    const paths = vectorsOf('messageformat').map(({ path }) => path);
    expect(paths.length).toBeGreaterThan(0);
    expect(paths.filter((path) => path.startsWith('placeholder/'))).toEqual([]);
});

test('a vector no TypeScript package carries is passed over by its marker', () => {
    for (const marker of globSync(`*/**/${PASSED_OVER}`, { cwd: join(repository, 'vectors') })) {
        const [component = '', ...below] = dirname(marker).split('/');
        const directory = `${below.join('/')}/`;
        const paths = vectorsOf(component).map(({ path }) => path);
        expect(
            paths.filter((path) => path.startsWith(directory)),
            marker,
        ).toEqual([]);
    }
});

test('a split covers every vector the packages answer exactly once', () => {
    const all = vectorsOf('json').map(({ path }) => path);
    const parts = { one: ['parse/'], other: all.filter((path) => !path.startsWith('parse/')) };
    const one = partOf('json', parts, 'one').map(({ path }) => path);
    expect(one.length).toBeGreaterThan(0);
    expect(one.every((path) => path.startsWith('parse/'))).toBe(true);
    expect([...one, ...partOf('json', parts, 'other').map(({ path }) => path)].sort()).toEqual(
        [...all].sort(),
    );
    expect(() => partOf('json', parts, 'third')).toThrow(
        'third is not one of the packages json is split between',
    );
    expect(() => partOf('json', { one: ['parse/'] }, 'one')).toThrow(
        'is answered by no one or by more than one package',
    );
    expect(() => partOf('json', { ...parts, both: ['parse/'] }, 'one')).toThrow(
        'is answered by no one or by more than one package',
    );
});

test('a marker names the vectors below its directory, and one at the top names them all', () => {
    const directory = mkdtempSync(join(tmpdir(), 'lunarlight-crate-only-'));
    try {
        expect(crateOnlyIn(directory)).toEqual([]);
        mkdirSync(join(directory, 'a/b'), { recursive: true });
        writeFileSync(join(directory, 'a/b', CRATE_ONLY), '# the crate alone\n');
        expect(crateOnlyIn(directory)).toEqual(['a/b/']);
        writeFileSync(join(directory, CRATE_ONLY), '# the crate alone\n');
        expect(crateOnlyIn(directory).sort()).toEqual(['', 'a/b/']);
        expect(crateOnlyIn(directory, PASSED_OVER)).toEqual([]);
        writeFileSync(join(directory, 'a', PASSED_OVER), "# not the packages'\n");
        expect(crateOnlyIn(directory, PASSED_OVER)).toEqual(['a/']);
    } finally {
        rmSync(directory, { recursive: true, force: true });
    }
});

test('drawn bytes are handed out in order, as many as each buffer holds, and no more', () => {
    const draw = drawing('0a0b0c');
    const two = new Uint8Array(2);
    draw(two);
    expect([...two]).toEqual([10, 11]);
    const one = new Uint8Array(1);
    draw(one);
    expect([...one]).toEqual([12]);
    draw(new Uint8Array(0));
    expect(() => {
        draw(new Uint8Array(1));
    }).toThrow('no more bytes were drawn');
    const none = drawing('');
    none(new Uint8Array(0));
    expect(() => {
        none(new Uint8Array(1));
    }).toThrow('no more bytes were drawn');
});

test("a vector's hex is read in either case, and hex that is not whole digits fails", () => {
    expect([...hexBytes('0aFf')]).toEqual([10, 255]);
    expect([...hexBytes('')]).toEqual([]);
    for (const bad of ['abc', '0x00', '0a 0b', 'zz']) {
        expect(() => hexBytes(bad), bad).toThrow(`${JSON.stringify(bad)} is no hexadecimal`);
    }
    expect(() => hexBytes(10)).toThrow('10 is no text');
    expect(() => drawing('0g')).toThrow('"0g" is no hexadecimal');
});

test('a vector is told its kind by the first directories of its place', () => {
    const vectors = [
        { path: 'edit/set/one.json', input: { at: 1 }, expect: null },
        { path: 'read/two.json', input: {}, expect: null },
    ];
    expect(kinded(vectors).map(({ input }) => input)).toEqual([
        { at: 1, kind: 'edit' },
        { kind: 'read' },
    ]);
    expect(kinded(vectors, 2).map(({ input }) => input['kind'])).toEqual([
        'edit/set',
        'read/two.json',
    ]);
    const deep = kinded(vectors, (path) => (path.startsWith('edit/') ? 2 : 1));
    expect(deep.map(({ input }) => input['kind'])).toEqual(['edit/set', 'read']);
    expect(deep[0]?.path).toBe('edit/set/one.json');
    expect(() =>
        kinded([{ path: 'read/one.json', input: { kind: 'other' }, expect: null }]),
    ).toThrow('read/one.json has a kind of its own, which its place would replace');
});
