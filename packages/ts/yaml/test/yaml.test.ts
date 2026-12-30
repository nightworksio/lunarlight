import { inspect } from 'node:util';

import { describe, expect, expectTypeOf, test, vi } from 'vitest';

import type { Held } from '../src/document.ts';
import {
    BYTES,
    DEPTH,
    Key,
    type Kind,
    Limits,
    Mapping,
    MERGE_KEYS,
    type MergeKeys,
    type Node,
    Options,
    QUOTING,
    type Quoting,
    read,
    readAll,
    Sequence,
    VALUES,
    YamlError,
} from '../src/index.ts';

test('the kinds a value is of are those a value is held as', () => {
    expectTypeOf<Held['kind']>().toEqualTypeOf<Kind>();
});

/** The error `text` is refused with. */
function refusal(text: string, options: Options = new Options()): YamlError {
    try {
        read(text, options);
    } catch (error) {
        if (error instanceof YamlError) {
            return error;
        }
        throw error;
    }
    throw new Error('the text was read');
}

describe('a document', () => {
    const text =
        'name: deploy\non: push\nretries: 3\nratio: 0.5\nflag: true\nnone: ~\nenv: &env {REGION: eu}\njobs:\n  - env: *env\n';
    const document = read(text);
    const root = document.root();

    test('holds its values, an alias writing none', () => {
        expect(document).toHaveLength(11);
        expect(root.kind).toBe('mapping');
        expect(root.at).toBe(0);
    });

    test('gives each scalar as what the core schema says it is', () => {
        expect(root.get('name')?.asString()).toBe('deploy');
        expect(root.get('on')?.asString()).toBe('push');
        expect(root.get('retries')?.asInteger()).toBe(3n);
        expect(root.get('ratio')?.asFloat()).toBe(0.5);
        expect(root.get('flag')?.asBool()).toBe(true);
        expect(root.get('none')?.isNull()).toBe(true);
        expect(root.get('none')?.value()).toBeNull();
    });

    test('gives nothing for a scalar asked as another kind', () => {
        const retries = root.get('retries');
        expect(retries?.asFloat()).toBeUndefined();
        expect(retries?.asString()).toBeUndefined();
        expect(retries?.asBool()).toBeUndefined();
        expect(retries?.isNull()).toBe(false);
        expect(root.get('ratio')?.asInteger()).toBeUndefined();
        expect(retries?.get('a')).toBeUndefined();
        expect(retries?.item(0)).toBeUndefined();
    });

    test('names the value an alias names, where its anchor is', () => {
        const job = root.get('jobs')?.item(0);
        const env = job?.get('env');
        expect(env?.get('REGION')?.asString()).toBe('eu');
        expect(env?.at).toBe(root.get('env')?.at);
        expect(env?.at).toBe(text.indexOf('&env'));
    });

    test('walks a sequence', () => {
        const jobs = root.get('jobs')?.value();
        expect(jobs).toBeInstanceOf(Sequence);
        const sequence = jobs as Sequence;
        expect(sequence).toHaveLength(1);
        expect(sequence.items().map((item) => item.kind)).toEqual(['mapping']);
        expect(sequence.get(0)?.kind).toBe('mapping');
        expect(sequence.get(1)).toBeUndefined();
        expect(root.get('jobs')?.item(1)).toBeUndefined();
    });

    test('walks a mapping, each key with where it starts', () => {
        const mapping = root.value() as Mapping;
        expect(mapping).toBeInstanceOf(Mapping);
        expect(mapping).toHaveLength(8);
        const [first] = mapping.members();
        expect(first?.[0]).toBeInstanceOf(Key);
        expect(first?.[0].name()).toBe('name');
        expect(first?.[0].at).toBe(0);
        expect(first?.[1].asString()).toBe('deploy');
        expect(mapping.get('missing')).toBeUndefined();
        expect(root.item(0)).toBeUndefined();
    });

    test('finds each key of a mapping, whatever its name', () => {
        const names = ['', '__proto__', 'constructor', '1', 'b', 'a'];
        const mapping = read(names.map((name, n) => `${JSON.stringify(name)}: ${n}\n`).join(''))
            .root()
            .value() as Mapping;
        names.forEach((name, n) => {
            expect(mapping.get(name)?.asInteger()).toBe(BigInt(n));
        });
        expect(mapping.get('toString')).toBeUndefined();
    });

    test('finds each key of a large mapping without reading the keys before it', () => {
        // A mapping of `size` keys, its index built by the first key asked, and as many keys of it
        // to ask as the largest has, each of its own in turn.
        const mapping = (size: number): readonly [Node, readonly string[]] => {
            const names = Array.from({ length: size }, (_, n) => `k${n}`);
            const root = read(
                names.map((name, n) => `${name}: ${n}\n`).join(''),
                new Options({
                    values: 100_000,
                }),
            ).root();
            root.get('k0');
            return [root, Array.from({ length: 32_000 }, (_, n) => `k${n % size}`)];
        };
        const timed = ([root, asked]: readonly [Node, readonly string[]]): number => {
            const started = performance.now();
            asked.forEach((name) => root.get(name));
            return performance.now() - started;
        };
        // The fastest of many rounds, the two mappings asked in turn in each, so that a busy
        // machine slows both alike.
        const [small, large] = [mapping(1_000), mapping(32_000)];
        let [fastestSmall, fastestLarge] = [Infinity, Infinity];
        for (let round = 0; round < 20; round++) {
            fastestSmall = Math.min(fastestSmall, timed(small));
            fastestLarge = Math.min(fastestLarge, timed(large));
        }
        // As many lookups take as long in a mapping of 32 times the keys through an index, and 32
        // times as long reading the keys in order; a ratio says so on a runner of any speed.
        expect(fastestLarge / fastestSmall).toBeLessThan(8);
    });

    test('shows nothing of what it says', () => {
        const job = root.get('jobs')?.item(0);
        const [key] = (root.value() as Mapping).members()[0] ?? [];
        for (const shown of [document, root, job, root.value(), root.get('jobs')?.value(), key]) {
            expect(JSON.stringify(shown)).not.toMatch(/deploy|push|eu|name/u);
            expect(inspect(shown)).not.toMatch(/deploy|push|eu|'name'/u);
        }
    });
});

describe('a stream', () => {
    test('is every document, and none for comments alone', () => {
        expect(readAll('a\n---\nb\n').map((document) => document.root().asString())).toEqual([
            'a',
            'b',
        ]);
        expect(readAll('# nothing\n')).toEqual([]);
    });
});

describe('a refusal', () => {
    test('names its kind, its byte and its line, and quotes nothing', () => {
        const error = refusal('a: 1\r\nsecret: 2\r\nsecret: 3\n');
        expect(error.kind).toBe('duplicate_key');
        expect(error.at).toBe(17);
        expect(error.line).toBe(3);
        expect(error.limit).toBeUndefined();
        expect(error.name).toBe('YamlError');
        expect(error.message).toBe('line 3: a mapping has a key twice');
        expect(String(error)).not.toContain('secret');
    });

    test('counts a carriage return alone as a line end, and one before a line feed as none', () => {
        expect(refusal('a: 1\rb: !!str c').line).toBe(2);
        expect(refusal('a: 1\r\nb: !!str c').line).toBe(2);
    });

    test('says what each kind means', () => {
        const said = (text: string, options: Options = new Options()): string =>
            refusal(text, options).message;
        expect(said('[')).toBe('line 1: the text is not YAML');
        expect(said('')).toBe('line 1: the text holds no document');
        expect(said('a\n--- b')).toBe('line 2: the text holds more than one document');
        expect(said('!!str a')).toBe('line 1: a value is written with a tag');
        expect(said('<<: a')).toBe('line 1: a mapping has a merge key');
        expect(said('[a]: b')).toBe('line 1: a key is not a scalar');
        expect(said('&a [*a]')).toBe('line 1: an alias names the value it is inside');
        expect(said('99999999999999999999')).toBe('line 1: an integer is larger than 64 bits hold');
        expect(said('abc', new Options({ limits: new Limits().bytes(2) }))).toBe(
            'line 1: the text is longer than 2 bytes',
        );
        expect(said('[[1]]', new Options({ limits: new Limits().depth(1) }))).toBe(
            'line 1: the text nests deeper than 1 once its aliases are expanded',
        );
        expect(said('[1]', new Options({ values: 1 }))).toBe(
            'line 1: the text holds more than 1 value once its aliases are expanded',
        );
        expect(said('[1, 2, 3]', new Options({ values: 2 }))).toBe(
            'line 1: the text holds more than 2 values once its aliases are expanded',
        );
        expect(said('ab', new Options({ limits: new Limits().bytes(1) }))).toBe(
            'line 1: the text is longer than 1 byte',
        );
        expect(new YamlError('too_long', new Uint8Array(), 0, 1).message).toBe(
            'line 1: the values say more than 1 byte once the aliases are expanded',
        );
        expect(said('[&a abcdefgh, *a, *a]', new Options({ limits: new Limits().bytes(21) }))).toBe(
            'line 1: the values say more than 21 bytes once the aliases are expanded',
        );
    });

    test('carries the limit a text passed', () => {
        expect(refusal('abc', new Options({ limits: new Limits().bytes(2) })).limit).toBe(2);
        expect(refusal('[[1]]', new Options({ limits: new Limits().depth(1) })).limit).toBe(1);
        expect(refusal('[1]', new Options({ values: 1 })).limit).toBe(1);
    });
});

describe('a text', () => {
    test('is read as its UTF-8, an unpaired surrogate as the character that replaces it', () => {
        const document = read('a: "\uD800"\nb: c');
        expect(document.root().get('a')?.asString()).toBe('\uFFFD');
        expect(document.root().get('b')?.at).toBe(12);
    });

    test('places a value by bytes, past characters of every width', () => {
        const root = read('[é, €, 😀, x]').root();
        expect(root.item(3)?.at).toBe(16);
    });
});

describe('the options', () => {
    test('are a mebibyte, 64 deep and a hundred thousand values by default', () => {
        expect([BYTES, DEPTH, VALUES]).toEqual([1_048_576, 64, 100_000]);
        const limits = new Limits();
        expect([limits.mostBytes(), limits.mostDepth()]).toEqual([BYTES, DEPTH]);
    });

    test('set each bound alone', () => {
        const limits = new Limits().bytes(10);
        expect([limits.mostBytes(), limits.mostDepth()]).toEqual([10, DEPTH]);
        expect([limits.depth(2).mostBytes(), limits.depth(2).mostDepth()]).toEqual([10, 2]);
        expect(refusal('[[1]]', new Options({ limits: limits.depth(1) })).kind).toBe('too_deep');
        expect(refusal('[[1], [2], [3]]', new Options({ limits })).kind).toBe('too_large');
    });

    test('refuse a text longer than the bound before its characters are looked at', () => {
        const limits = new Limits().bytes(10);
        const wide = refusal('[éééééé]', new Options({ limits }));
        expect([wide.kind, wide.at, wide.limit]).toEqual(['too_large', 10, 10]);
        const long = refusal('a: 1\nb: 2\nc: 3\n', new Options({ limits }));
        expect([long.kind, long.at, long.line, long.limit]).toEqual(['too_large', 10, 3, 10]);
        const huge = refusal('x'.repeat(1 << 26));
        expect([huge.kind, huge.at, huge.line]).toEqual(['too_large', BYTES, 1]);
    });

    test('encode no more of a text than one unit past the bound', () => {
        const encode = vi.spyOn(TextEncoder.prototype, 'encode');
        try {
            const tiny = new Options({ limits: new Limits().bytes(3) });
            expect(refusal('x'.repeat(1000), tiny).at).toBe(3);
            expect(encode).toHaveBeenCalledWith('xxxx');
            expect(encode.mock.calls.every(([text]) => (text?.length ?? 0) <= 4)).toBe(true);
        } finally {
            encode.mockRestore();
        }
    });

    test('refuse a limit that is not whole, or is negative', () => {
        expect(() => new Limits().bytes(-1)).toThrow(RangeError);
        expect(() => new Limits().depth(1.5)).toThrow('a limit is a count, not 1.5');
        expect(() => readAll('a', new Options({ values: Number.NaN }))).toThrow(RangeError);
    });

    test('refuse a merge key unless they read it plainly, as the key it is written as', () => {
        expect(MERGE_KEYS).toEqual(['refused', 'plain']);
        expect([new Options().mergeKeys(), new Options({ tags: true }).mergeKeys()]).toEqual([
            'refused',
            'refused',
        ]);
        const plain = new Options({ mergeKeys: 'plain', tags: true });
        expect([plain.mergeKeys(), plain.tags(), plain.values()]).toEqual(['plain', true, VALUES]);
        const text = 'a: &a {x: 1}\nb:\n  <<: *a\n  x: 2\n';
        const refused = refusal(text);
        expect([refused.kind, refused.at, refused.line]).toEqual(['merge_key', 18, 3]);
        expect(refusal(text, new Options({ mergeKeys: 'refused' })).kind).toBe('merge_key');
        const b = read(text, plain).root().get('b');
        expect(b?.get('<<')?.get('x')?.asInteger()).toBe(1n);
        expect(b?.get('x')?.asInteger()).toBe(2n);
        const twice = refusal("'<<': 1\n<<: 2\n", plain);
        expect([twice.kind, twice.at, twice.line]).toEqual(['duplicate_key', 8, 2]);
    });

    test('say which readers a text is quoted for, those of the core schema by default', () => {
        expect(QUOTING).toEqual(['core', 'yaml_1_1']);
        expect([new Options().quoting(), new Options({ tags: true }).quoting()]).toEqual([
            'core',
            'core',
        ]);
        const quoted = new Options({ quoting: 'yaml_1_1', mergeKeys: 'plain' });
        expect([quoted.quoting(), quoted.mergeKeys()]).toEqual(['yaml_1_1', 'plain']);
        expect(read('a: no', quoted).root().get('a')?.asString()).toBe('no');
        expect(() => new Options({ quoting: '1.1' as Quoting })).toThrow(
            '`quoting` is `core` or `yaml_1_1`',
        );
        expect(() => new Options({ quoting: 'Core' as Quoting })).toThrow(RangeError);
    });

    test('refuse a way of reading merge keys that is none', () => {
        expect(() => new Options({ mergeKeys: 'merged' as MergeKeys })).toThrow(
            '`mergeKeys` is `refused` or `plain`',
        );
        expect(() => new Options({ mergeKeys: 'Plain' as MergeKeys })).toThrow(RangeError);
    });
});

describe("a value's own text", () => {
    /** The node at `key` of the one document of `text`, read with tags taken. */
    function at(text: string, key: string) {
        const node = read(text, new Options({ tags: true }))
            .root()
            .get(key);
        if (node === undefined) {
            throw new Error(`no ${key}`);
        }
        return node;
    }

    test('is found to the end of the text, where a tag written as nothing ends it', () => {
        expect(at('a: !t', 'a').textAt('a: !t')).toBe(5);
        expect(at('a: &x !t', 'a').textAt('a: &x !t')).toBe(8);
    });

    test('is never looked for past the end of a text other than the one read', () => {
        const verbatim = at('a: !<x> b\n', 'a');
        expect(verbatim.textAt('a: !<x b')).toBe(8);
        const anchored = at('a: &x b\n', 'a');
        expect(anchored.textAt('a: &x # c')).toBe(9);
        expect(anchored.textAt('a: &x')).toBe(5);
    });
});
