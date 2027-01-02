import { describe, expect, test } from 'vitest';

import { added, alike, but, checked, readsOf, writes } from '../src/edit.ts';
import { Limits, Options, read, type Scalar, Tagged, YamlError } from '../src/index.ts';
import { layoutOf } from '../src/layout.ts';
import { afterLine, lineEnd } from '../src/places.ts';
import { own, properties } from '../src/properties.ts';
import { MOST_KEY_CHARS, pieces, type Tree } from '../src/tree.ts';
import { put, set } from './edits.ts';

/** A configuration a person keeps, with a comment for every setting. */
const KEPT = `# Where each curator is reached.
app-x:
  main:
    base_url: http://app-x:8001 # the address inside the stack
    api_key: old
    include:
      - template: app-x-defaults

# Film.
app-y:
  main:
    base_url: 'http://app-y:8002'
    api_key: "old"
`;

const steps = (path: string): string[] => (path === '' ? [] : path.split('.'));

/** The kind `text` is refused with where `path` is set, or put, to `value`. */
function refusal(text: string, path: string, adds = false, value: Scalar = 1n): string {
    return refused(text, path, adds, value).kind;
}

/** The refusal of the edit of `path` in `text` to `value`, by `put` where it `adds`. */
function refused(text: string, path: string, adds = false, value: Scalar = 1n): YamlError {
    try {
        (adds ? put : set)(text, steps(path), value);
    } catch (error) {
        if (error instanceof YamlError) {
            return error;
        }
        throw error;
    }
    throw new Error('the edit was made');
}

describe('a value set', () => {
    test('changes its own bytes and no others', () => {
        expect(set(KEPT, ['app-x', 'main', 'base_url'], 'http://other:8001')).toBe(
            KEPT.replace('http://app-x:8001 #', 'http://other:8001 #'),
        );
        const other = ['app-y', 'main', 'base_url'];
        expect(set(KEPT, other, "http://it's:1")).toContain("base_url: 'http://it''s:1'\n");
        expect(set(KEPT, other, 'x\ny')).toContain('base_url: "x\\ny"\n');
        expect(set(KEPT, ['app-y', 'main', 'api_key'], 'a"b')).toContain('api_key: "a\\"b"\n');
    });

    test.each([
        ['yes', 'yes'],
        ['true', "'true'"],
        ['12', "'12'"],
        ['~', "'~'"],
        ['', "''"],
        ['a: b', "'a: b'"],
        ['- item', "'- item'"],
        ['tab\there', "'tab\there'"],
        ['bell\u0007', '"bell\\a"'],
        ['a ', "'a '"],
        ['a:', "'a:'"],
        ['a #b', "'a #b'"],
        ['...', "'...'"],
        ['\u0001\u007F\u0085\u2028\uFEFF\u{1F600}é', '"\\x01\\x7f\\x85\\u2028\\ufeff\u{1F600}é"'],
        ['9223372036854775808', "'9223372036854775808'"],
        ['\0\b\t\n\v\f\r\u001B\\', '"\\0\\b\\t\\n\\v\\f\\r\\e\\\\"'],
    ])('of %j is quoted where it would read as something else', (value, spelled) => {
        const written = set('a: x\n', ['a'], value);
        expect(written).toBe(`a: ${spelled}\n`);
        expect(read(written).root().get('a')?.asString()).toBe(value);
    });

    test('of a type is written plainly, and one that says the same is left as it is', () => {
        const cases: [string, Scalar, string][] = [
            ["a: 'x'\n", -8n, 'a: -8\n'],
            ['a: "x"\n', true, 'a: true\n'],
            ['a: x\n', false, 'a: false\n'],
            ['a: x\n', null, 'a: null\n'],
            ["a: 'x' # c\n", 'x', "a: 'x' # c\n"],
            ['a: x # c\n', 'x', 'a: x # c\n'],
            ['a: ~\n', null, 'a: ~\n'],
            ['a: TRUE\n', true, 'a: TRUE\n'],
            ['a: 0x10\n', 16n, 'a: 0x10\n'],
            ["a: '1'\n", 1n, 'a: 1\n'],
            ['a: 1.5\n', 1n, 'a: 1\n'],
            ['a: |\n  x\n', 'x\n', 'a: |\n  x\n'],
        ];
        for (const [text, value, written] of cases) {
            expect(set(text, ['a'], value)).toBe(written);
        }
    });

    test('where it was written as nothing goes after its colon', () => {
        expect(set('a:\nb: 1\n', ['a'], 'x')).toBe('a: x\nb: 1\n');
        expect(set('a: # why\n', ['a'], 1n)).toBe('a: 1 # why\n');
        expect(set('- \n- b\n', ['0'], 'x')).toBe('- x\n- b\n');
        expect(set('-\n- b\n', ['0'], 'x')).toBe('- x\n- b\n');
        expect(set('{a: , b: 1}\n', ['a'], 2n)).toBe('{a: 2 , b: 1}\n');
        expect(set('? a\n', ['a'], null)).toBe('? a\n');
        expect(refusal('? a\nb: 1\n', 'a')).toBe('no_path');
        expect(refusal('{a}\n', 'a')).toBe('no_path');
        // The next key begins with a `:` that is no indicator.
        expect(refusal('? a\n:b: 1\n', 'a')).toBe('no_path');
        expect(refusal('? a\r\n:b *b:', 'a')).toBe('no_path');
        expect(refusal('--- \n...\n', '')).toBe('no_path');
        expect(refusal('---\n# alone', '')).toBe('no_path');
        expect(set('- # why\n- b\n', ['0'], 1n)).toBe('- 1 # why\n- b\n');
        expect(put('? a\n? b\nc:\n', ['d'], 1n)).toBe('? a\n? b\nc:\nd: 1\n');
        expect(put('a:\n  ?\nb: c\n', ['a', 'd'], 1n)).toBe('a:\n  ?\n  d: 1\nb: c\n');
        expect(set('%FOO \u{1F600} b\n--- a\n', [], null)).toBe('%FOO \u{1F600} b\n--- null\n');
        expect(set('%YAML 1.2 # é\n--- a\n', [], 1n)).toBe('%YAML 1.2 # é\n--- 1\n');
    });

    test('written as nothing is not written after a colon of the mapping around', () => {
        // A key without a `:` ends its mapping, and the `:` that follows, less deep than the
        // mapping's keys, is that of a key written as nothing in the mapping around.
        const values: Scalar[] = [-12n, true, 'x'];
        for (const end of ['\n', '\r\n', '\r']) {
            const text = `a:${end}  ? k${end}: b${end}`;
            for (const value of values) {
                expect(refusal(text, 'a.k', false, value)).toBe('no_path');
                expect(refusal(text, 'a.k', true, value)).toBe('no_path');
            }
            // A null stays as it was.
            expect(set(text, ['a', 'k'], null)).toBe(text);
        }
        // One column less deep than the mapping's keys is outside it.
        expect(refusal('x:\n  a:\n   ? k\n  : 1\n', 'x.a.k')).toBe('no_path');
        // A `:` at the column of the mapping's keys is the key's own.
        expect(set('x:\n  ? k\n  :\ny: 1\n', ['x', 'k'], 2n)).toBe('x:\n  ? k\n  : 2\ny: 1\n');
        expect(set('? a\n:\nb: 1\n', ['a'], 'x')).toBe('? a\n: x\nb: 1\n');
        expect(put('? a\n:\nb: 1\n', ['a'], false)).toBe('? a\n: false\nb: 1\n');
    });

    test('of a key with no colon is not the value of the key after its mapping', () => {
        // The text a fuzzer found: the key written as nothing after `?` ends the mapping under
        // `:ll-on`, and the `:` of the line after it is that of a key written as nothing beside
        // `:ll-on`, whose value is `:l`.
        const text = ':ll-on:\t\r  \t?\n:  :l';
        const options = new Options({ limits: new Limits().bytes(4096).depth(16), values: 1000 });
        const root = read(text, options).root();
        expect(root.get(':ll-on')?.get('')?.isNull()).toBe(true);
        expect(root.get('')?.asString()).toBe(':l');
        const path = [':ll-on', ''];
        const values: Scalar[] = [-12n, false, ''];
        for (const value of values) {
            expect(refusal(text, ':ll-on.', false, value)).toBe('no_path');
        }
        expect(set(text, path, null, options)).toBe(text);
        // The value beside it is written where it stands.
        expect(set(text, [''], -12n, options)).toBe(':ll-on:\t\r  \t?\n:  -12');
    });

    test('over a block scalar leaves the lines after it', () => {
        const block = 'a: |\n  one\n  two\n\n# next\nb: 1\n';
        expect(set(block, ['a'], 'three')).toBe('a: |-\n  three\n\n# next\nb: 1\n');
        expect(set('a: >-\n  one\n', ['a'], 'three')).toBe('a: >-\n  three\n');
    });

    test('in a flow collection, at an index, or at the document itself', () => {
        expect(set('a: {b: c}\n', ['a', 'b'], 'd,e')).toBe("a: {b: 'd,e'}\n");
        expect(set('a: [x, y]\n', ['a', '1'], 'z')).toBe('a: [x, z]\n');
        // White space, or a comment and a line end, after the bracket.
        for (const text of ['a: [ x, y ]\n', 'a: [ # c\n  x]\n', 'a: [\tx]\n']) {
            expect(set(text, ['a', '0'], 'b, c')).toBe(text.replace('x', "'b, c'"));
        }
        // A block sequence whose item is in brackets is no flow collection.
        expect(set('a:\n- [x]\n- y\n', ['a', '1'], 'b, c')).toBe('a:\n- [x]\n- b, c\n');
        expect(set('old\n', [], 'new')).toBe('new\n');
        const text = 'a: &x [1, {b: 2}]\nc: *x\nd:\n  - e: |\n      f\n  - g\nh: ë\n';
        expect(set(text, ['h'], 'j')).toBe(text.replace('h: ë', 'h: j'));
    });

    test('at a path that leads nowhere is refused by why', () => {
        expect(refusal('a: 1\n', 'b')).toBe('no_path');
        expect(refusal('a: [1]\n', 'a.1')).toBe('no_path');
        expect(refusal('a: [1]\n', 'a.01')).toBe('mismatch');
        expect(refusal('a: [1]\n', 'a.x')).toBe('mismatch');
        expect(refusal('a: 1\n', 'a.b')).toBe('mismatch');
        expect(refusal('a: {b: 1}\n', 'a')).toBe('not_scalar');
        expect(refusal('a: &x 1\nb: *x\n', 'b')).toBe('shared');
        expect(refusal('a: &x 1\nb: *x\n', 'a')).toBe('shared');
        expect(refusal('a: &x {c: 1}\n', 'a.c')).toBe('shared');
        expect(refusal('# nothing\n', 'a')).toBe('empty');
        expect(refusal('a: {b: 1}\n', 'a.c', true)).toBe('flow');
        expect(refusal('a: [b: 1]\n', 'a.0.c', true)).toBe('flow');
        expect(refusal('a: { b: 1 }\n', 'a.c', true)).toBe('flow');
        expect(refusal('a: {\n  b: 1\n}\n', 'a.c', true)).toBe('flow');
        expect(refusal('a: [1]\n', 'a.1', true)).toBe('no_path');
        expect(refusal('a: 1\n', 'a.b', true)).toBe('mismatch');
        expect(refusal(' \n', '', true)).toBe('empty');
        expect(refusal('[', 'a', true)).toBe('syntax');
    });

    test('says what each refusal of a path means', () => {
        const said = (text: string, path: string, adds = false): string =>
            refused(text, path, adds).message;
        expect(said('a: 1\n', 'b')).toBe('line 1: the path names no value');
        expect(said('a: 1\n', 'a.b')).toBe('line 1: the path steps into a value of another kind');
        expect(said('a: {b: 1}\n', 'a')).toBe('line 1: the path names a sequence or a mapping');
        expect(said('a: &x 1\nb: *x\n', 'b')).toBe(
            'line 2: the path reaches its value through an alias or an anchor',
        );
        expect(said('a: {b: 1}\n', 'a.c', true)).toBe(
            'line 1: a key would be added to a flow mapping',
        );
    });

    test('names where the path stops, in bytes', () => {
        try {
            set('é:\n  b: 1\n', ['é', 'c'], null);
            expect.unreachable();
        } catch (error) {
            expect(error).toBeInstanceOf(YamlError);
            expect([(error as YamlError).at, (error as YamlError).line]).toEqual([6, 2]);
        }
    });

    test('that would pass the bounds is refused', () => {
        expect(() =>
            set('a: 1\n', ['a'], 'longer', new Options({ limits: new Limits().bytes(8) })),
        ).toThrow('longer than 8 bytes');
        expect(() => put('a: 1\n', ['b'], null, new Options({ values: -1 }))).toThrow(RangeError);
    });

    test('in a text with an unpaired surrogate, which reads as U+FFFD', () => {
        expect(set('a: \uD800 b\nc: d\n', ['c'], 'e')).toBe('a: \uD800 b\nc: e\n');
    });
});

describe('a key put', () => {
    test('is added after the last member of its mapping, as the text writes', () => {
        expect(put(KEPT, ['app-x', 'main', 'quality'], 'web')).toBe(
            KEPT.replace(
                '      - template: app-x-defaults\n',
                '      - template: app-x-defaults\n    quality: web\n',
            ),
        );
        expect(put(KEPT, ['app-z', 'main', 'api_key'], 'k')).toBe(
            `${KEPT}app-z:\n  main:\n    api_key: k\n`,
        );
        const cases: [string, string[], Scalar, string][] = [
            ['a:\n    b: 1\n', ['a', 'c', 'd'], 2n, 'a:\n    b: 1\n    c:\n        d: 2\n'],
            ['a: 1\n', ['b', 'c'], 2n, 'a: 1\nb:\n  c: 2\n'],
            ['a: 1\r\n', ['b'], 2n, 'a: 1\r\nb: 2\r\n'],
            ['a: 1\rc: 3', ['b'], 2n, 'a: 1\rc: 3\rb: 2\r'],
            ['a: 1 # c', ['b'], 2n, 'a: 1 # c\nb: 2\n'],
            [
                'm:\n  a: |+\n    x\n\n# after\n',
                ['m', 'b'],
                1n,
                'm:\n  a: |+\n    x\n\n  b: 1\n# after\n',
            ],
            ['- a: 1\n- b: 2\n', ['0', 'c'], 3n, '- a: 1\n  c: 3\n- b: 2\n'],
            ['', ['a'], 1n, 'a: 1\n'],
            ['# settings', ['a', 'b'], 1n, '# settings\na:\n  b: 1\n'],
            ['a: 1\n', ['<<'], 2n, "a: 1\n'<<': 2\n"],
            ['a: 1\n', ['1'], 2n, "a: 1\n'1': 2\n"],
            ['a: 1\n', ['b\nc'], 2n, 'a: 1\n"b\\nc": 2\n'],
            ['a: 1\n', ['a'], 2n, 'a: 2\n'],
        ];
        for (const [text, path, value, written] of cases) {
            expect(put(text, path, value)).toBe(written);
        }
    });

    test('is put in the mapping of a block that a key less indented follows', () => {
        const cases: [string, string[], string][] = [
            [
                '- a:\n    k: |\n  b:\n    k: x\n',
                ['0', 'a', 'new'],
                '- a:\n    k: |\n    new: 1\n  b:\n    k: x\n',
            ],
            ['-\r a: \r  k: >\r b: 1\r', ['0', 'a', 'new'], '-\r a: \r  k: >\r  new: 1\r b: 1\r'],
            // White space that ends the text is no line a key follows on.
            ['a:\n  k: |+\n    x\n   ', ['a', 'new'], 'a:\n  k: |+\n    x\n  new: 1\n'],
            // Nor is a line whose indentation a tab follows: the parser ends the block before it.
            [
                'a:\n  k: |\n    x\n  \t# c\nb: 1\n',
                ['a', 'new'],
                'a:\n  k: |\n    x\n  \t# c\n  new: 1\nb: 1\n',
            ],
        ];
        for (const [text, path, written] of cases) {
            expect(put(text, path, 1n)).toBe(written);
        }
    });

    test('goes after a key written as nothing in an indented mapping', () => {
        // The text a fuzzer found: the last member of the mapping under `.` is a key written as
        // nothing, whose `:` has indentation alone before it.
        const text = '.!: \n?#?.!: \n.:\n .:\n :';
        const said = '\u0001é😀';
        const options = new Options({
            limits: new Limits().bytes(4096).depth(16),
            values: 1000,
            quoting: 'yaml_1_1',
        });
        const written = put(text, ['new', said], said, options);
        expect(written).toBe(`${text}\nnew:\n "\\x01é😀": "\\x01é😀"\n`);
        const root = read(written, options).root();
        expect(root.get('.!')?.isNull()).toBe(true);
        expect(root.get('?#?.!')?.isNull()).toBe(true);
        expect(root.get('.')?.get('.')?.isNull()).toBe(true);
        // The key written as nothing stays in its own mapping.
        expect(root.get('.')?.get('')?.isNull()).toBe(true);
        expect(root.get('new')?.get(said)?.asString()).toBe(said);
    });

    test('goes after a value written as nothing on a line of the mapping', () => {
        const cases: [string, string[], string][] = [
            // A key written as nothing, in the mapping the key is added to.
            ['a:\n  b: 1\n  :\nc: 2\n', ['a', 'new'], 'a:\n  b: 1\n  :\n  new: 1\nc: 2\n'],
            // The `:` of a key after `?`, on a line of its own.
            ['x:\n  ? a\n  :\ny: 1\n', ['x', 'new'], 'x:\n  ? a\n  :\n  new: 1\ny: 1\n'],
        ];
        for (const [text, path, written] of cases) {
            expect(put(text, path, 1n)).toBe(written);
        }
    });

    test('goes before what is less indented than the value before it', () => {
        const cases: [string, string[], string][] = [
            // A key without a `:` has its value where the next thing is written, which is a line
            // of the mapping around its own.
            [
                'x:\n  a:\n    ? k\n  b: 1\n',
                ['x', 'a', 'new'],
                'x:\n  a:\n    ? k\n    new: 1\n  b: 1\n',
            ],
            // One column less deep than the mapping's keys is outside it.
            [
                'x:\n  a:\n   ? k\n  b: 1\n',
                ['x', 'a', 'new'],
                'x:\n  a:\n   ? k\n   new: 1\n  b: 1\n',
            ],
            // So is a `:` there, which is the next mapping's key written as nothing and no `:` of
            // the key before it.
            [
                'x:\n  a:\n   ? k\n  : 1\n',
                ['x', 'a', 'new'],
                'x:\n  a:\n   ? k\n   new: 1\n  : 1\n',
            ],
            // An item written as nothing is in no mapping.
            [
                'x:\n  a:\n    k:\n      -\n  b: 1\n',
                ['x', 'a', 'new'],
                'x:\n  a:\n    k:\n      -\n    new: 1\n  b: 1\n',
            ],
            // A block's span ends at a comment less indented than its lines, which is deeper than
            // the mapping's keys and no line of the block.
            [
                'a:\n  k: |\n    x\n   # c\nb: 1\n',
                ['a', 'new'],
                'a:\n  k: |\n    x\n  new: 1\n   # c\nb: 1\n',
            ],
        ];
        for (const [text, path, written] of cases) {
            expect(put(text, path, 1n)).toBe(written);
        }
    });
});

test('the helpers answer at the edges of a text', () => {
    expect(afterLine(['a'], 0)).toBe(0);
    expect(afterLine(['a', '\n', 'b'], 1)).toBe(2);
    expect(afterLine(['a', '\r', '\n', 'b'], 1)).toBe(3);
    expect(lineEnd(['a'])).toBe('\n');
    expect(lineEnd(['a', '\r', '\n'])).toBe('\r\n');
    expect(lineEnd(['a', '\r', 'b'])).toBe('\r');
    expect(lineEnd(['a', '\n', 'b', '\r', '\n'])).toBe('\n');
    expect(lineEnd(['a', '\r', 'b', '\r', '\n'])).toBe('\r');
    expect(alike(Array.from('a: 1'), Array.from('{a: 1}'))).toBe(true);
    expect(alike(Array.from('a: [1'), Array.from('a: [1, '))).toBe(true);
    expect(alike(Array.from('a: [1'), Array.from('a: 1'))).toBe(false);
    expect(alike(Array.from('a: |+\n  x\n '), Array.from('a: |+\n  x\n \n'))).toBe(false);
});

describe('tags', () => {
    test('read a tagged scalar as its text and its tag where they are taken', () => {
        const root = read(
            'db: !secret db_password\nb: !f &m q\nlist: [!a b]\n',
            new Options({
                tags: true,
            }),
        ).root();
        expect([root.get('db')?.tag(), root.get('db')?.asString()]).toEqual([
            '!secret',
            'db_password',
        ]);
        expect(root.get('b')?.tag()).toBe('!f');
        expect(root.tag()).toBeUndefined();
        expect(() => read('a: !secret b')).toThrow('a value is written with a tag');
        expect(properties(Array.from('&a\n  !t x'), 0).tag).toBe('!t');
        expect(properties('!<open', 0)).toEqual({ tag: '!<open', end: 6 });
        expect(properties('&a x', 0)).toEqual({ tag: undefined, end: 2 });
        expect(properties('&a !t x', 0, 1)).toEqual({ tag: undefined, end: 2 });
        expect(properties('x', 0)).toEqual({ tag: undefined, end: 0 });
        // An anchor before a tag is passed with it, and a comment between them and the text.
        expect(own('&a !t # c\n  x', 0)).toBe(12);
        expect(own('x', 0)).toBe(0);
    });

    test('are dropped from a value set over them, and a quoted value keeps its comment', () => {
        const text = "db: !secret 'x' # kept elsewhere\nempty: !e\n";
        expect(set(text, ['db'], 'y', new Options({ tags: true }))).toBe(
            "db: 'y' # kept elsewhere\nempty: !e\n",
        );
        expect(set(text, ['empty'], 1n, new Options({ tags: true }))).toBe(text.replace('!e', '1'));
        expect(set("a: 'x''y' # c\n", ['a'], "it's")).toBe("a: 'it''s' # c\n");
        expect(set('a: "x\\"" # c\n', ['a'], 'y')).toBe('a: "y" # c\n');
    });
});

test('a refusal says its line, its reason and the limit it passed', () => {
    const options = new Options({ limits: new Limits().bytes(2) });
    let error: unknown;
    try {
        read('abc', options);
    } catch (thrown) {
        error = thrown;
    }
    expect(error).toBeInstanceOf(YamlError);
    expect(JSON.parse(JSON.stringify((error as YamlError).said))).toEqual({
        id: 'lines.on_line',
        arguments: {
            line: 1,
            fault: { id: 'said.refused.text_too_long', arguments: { limit: 2 } },
        },
    });
});

describe('keys put past the depth', () => {
    test('are refused before they are written', () => {
        const options = new Options({ limits: new Limits().depth(3) });
        const refusedAt = (text: string, path: readonly string[]): unknown => {
            try {
                return put(text, path, 2n, options);
            } catch (error) {
                if (error instanceof YamlError) {
                    return [error.kind, error.limit];
                }
                throw error;
            }
        };
        const deep = ['too_deep', 3];
        expect(refusedAt('a: 1\n', ['b', 'c', 'd'])).toBe('a: 1\nb:\n  c:\n    d: 2\n');
        expect(refusedAt('a: 1\n', ['b', 'c', 'd', 'e'])).toEqual(deep);
        // The steps the text has count with those added.
        expect(typeof refusedAt('b:\n  c: 1\n', ['b', 'x', 'y'])).toBe('string');
        expect(refusedAt('b:\n  c: 1\n', ['b', 'x', 'y', 'z'])).toEqual(deep);
        // Into a text that holds no document, every key is added.
        expect(typeof refusedAt('# c\n', ['b', 'c', 'd'])).toBe('string');
        expect(refusedAt('# c\n', ['b', 'c', 'd', 'e'])).toEqual(deep);
        // A path far past it is refused before its lines are written.
        const far = Array.from({ length: 100_000 }, () => 'k').join('.');
        const limit = new Limits().mostDepth();
        for (const text of ['a: 1\n', '']) {
            const error = refused(text, far, true, null);
            expect([error.kind, error.limit]).toEqual(['too_deep', limit]);
        }
    });

    test('are refused before they are written where one is longer than a reader takes', () => {
        const kind = (text: string, path: readonly string[], options = new Options()) => {
            try {
                return put(text, path, 1n, options);
            } catch (error) {
                if (error instanceof YamlError) {
                    return [error.kind, error.at];
                }
                throw error;
            }
        };
        const longest = 'k'.repeat(MOST_KEY_CHARS);
        const longer = 'k'.repeat(MOST_KEY_CHARS + 1);
        // As long as a reader takes on its line, the key is written and read back; one character
        // more, and the edit is refused.
        expect(kind('a: 1\n', [longest])).toBe(`a: 1\n${longest}: 1\n`);
        expect(kind('a: 1\n', [longer])[0]).toBe('long_key');
        // A key on the way is held to it as the last is.
        expect(kind('a: 1\n', [longer, 'b'])[0]).toBe('long_key');
        // Its quotes count: an indicator first makes the key quoted.
        const quoted = `-${'k'.repeat(MOST_KEY_CHARS - 3)}`;
        expect(kind('a: 1\n', [quoted])).toBe(`a: 1\n'${quoted}': 1\n`);
        expect(kind('a: 1\n', [`-${'k'.repeat(MOST_KEY_CHARS - 2)}`])[0]).toBe('long_key');
        // Characters are counted, not code units.
        expect(kind('a: 1\n', ['😀'.repeat(MOST_KEY_CHARS)])).toBe(
            `a: 1\n${'😀'.repeat(MOST_KEY_CHARS)}: 1\n`,
        );
        // So do the quotes a key is given for the readers the options name: a number to YAML 1.1
        // is text to the core schema.
        const number = `1${'_1'.repeat((MOST_KEY_CHARS - 2) / 2)}`;
        expect(number.length).toBe(MOST_KEY_CHARS - 1);
        expect(kind('a: 1\n', [number])).toBe(`a: 1\n${number}: 1\n`);
        const yaml11 = new Options({ quoting: 'yaml_1_1' });
        expect(kind('a: 1\n', [number], yaml11)[0]).toBe('long_key');
        // Only the keys added are written: one the text has, however long, is stepped through.
        const explicit = `? ${longer}\n:\n  x: 1\n`;
        expect(typeof kind(explicit, [longer, 'y'])).toBe('string');
        // Into a text that holds no document, at its end.
        expect(kind('# c\n', [longer])).toEqual(['long_key', 4]);
        expect(kind('# c\n', [longest])).toBe(`# c\n${longest}: 1\n`);
    });

    test('under a wide indentation stop at the bytes', () => {
        // The text indents by half its bytes, so each key added is indented as wide as the text,
        // and wider: what is written stops once it passes the bytes, and is refused for them at the
        // byte the whole would be.
        const text = `a:\n${' '.repeat(500_000)}b: 1\n`;
        const path = ['a', ...Array.from({ length: 60 }, (_, key) => `k${key}`)].join('.');
        const error = refused(text, path, true, null);
        const limit = new Limits().mostBytes();
        // The text's two lines, and the first key's, end before that byte, and the second key's
        // indentation holds it.
        expect([error.kind, error.limit, error.at, error.line]).toEqual([
            'too_large',
            limit,
            limit,
            4,
        ]);
    });
});

test('keys added are written only until the text passes its bytes', () => {
    // What the text has before them counts: a line is written while the whole is no longer than
    // the bytes, as long as them included.
    const text = 'x: 1\n';
    const place = { column: 0, end: text.length };
    const chars = Array.from(text);
    const written = (bytes: number): string =>
        added(
            chars,
            place,
            pieces(['a', 'b', 'c'], null),
            layoutOf(chars, readsOf(chars)),
            new Options({ limits: new Limits().bytes(bytes) }),
        );
    expect(written(6)).toBe('x: 1\na:\n');
    expect(written(7)).toBe('x: 1\na:\n  b:\n');
});

describe('a written text is held to the old one event for event', () => {
    const events = (text: string) => readsOf(Array.from(text));
    /** Whether the events of `text` from `from` up to `to` are what `value` at `path` is written as. */
    const says = (text: string, from: number, to: number, path: string[], value: Tree) =>
        writes(events(text).slice(from, to), Array.from(text), pieces(path, value), 'core');

    test('but for what an edit writes', () => {
        const old = events('a: 1\nb: 2\n');
        const one = (text: string, from: number, to: number, value: bigint) =>
            but(old, events(text), from, to, (fresh) =>
                writes(fresh, Array.from(text), pieces([], value), 'core'),
            );
        // Of `a`'s value, the fifth event.
        expect(one('a: 3\nb: 2\n', 4, 5, 3n)).toBe(true);
        expect(one('a: 3\nb: 2\n', 4, 5, 4n)).toBe(false);
        expect(one('a: 3\nb: 4\n', 4, 5, 3n)).toBe(false);
        expect(one('x: 3\nb: 2\n', 4, 5, 3n)).toBe(false);
        expect(one('a: 3\n', 4, 5, 3n)).toBe(false);
        expect(but(old, events(''), 4, 5, () => true)).toBe(false);
        expect(but(old, events('a: 1\nb: 2\n'), 4, 4, (fresh) => fresh.length === 0)).toBe(true);
    });

    test('a scalar written says its value with no anchor and no tag', () => {
        const value = (text: string) => says(text, 4, 5, [], 'x');
        expect(value('a: x\n')).toBe(true);
        expect(value("a: 'x'\n")).toBe(true);
        expect(value('a: y\n')).toBe(false);
        expect(value('a: &n x\n')).toBe(false);
        expect(value('a: !t x\n')).toBe(false);
        expect(value('a: [x]\n')).toBe(false);
        expect(says('a: &n x\nb: *n\n', 6, 7, [], 'x')).toBe(false);
        expect(says('[x, x]\n', 3, 5, [], 'x')).toBe(false);
        expect(says('', 0, 0, [], 'x')).toBe(false);
    });

    test('a tagged scalar says its text with that tag', () => {
        const tagged = (text: string) => says(text, 4, 5, [], new Tagged('!t', 'x'));
        expect(tagged('a: !t x\n')).toBe(true);
        expect(tagged("a: !t 'x'\n")).toBe(true);
        expect(tagged('a: x\n')).toBe(false);
        expect(tagged('a: !u x\n')).toBe(false);
        expect(tagged('a: !t y\n')).toBe(false);
        expect(tagged('a: &n !t x\n')).toBe(false);
    });

    test('keys added are each a mapping within the one before', () => {
        const keys = (text: string, to: number, path: string[], value = 1n) =>
            says(text, 2, to, path, value);
        expect(keys('a: 1\n', 6, ['a'])).toBe(true);
        expect(keys("'a': 1\n", 6, ['a'])).toBe(true);
        expect(keys('x: 1\n', 6, ['a'])).toBe(false);
        expect(keys('a: 2\n', 6, ['a'])).toBe(false);
        expect(keys('a: &n 1\n', 6, ['a'])).toBe(false);
        expect(keys('&n a: 1\n', 6, ['a'])).toBe(false);
        expect(keys('!t a: 1\n', 6, ['a'])).toBe(false);
        expect(keys('a: 1\nb: 2\n', 8, ['a'])).toBe(false);
        expect(keys('a: 1\n', 5, ['a'])).toBe(false);
        const nested = 'a:\n  b: 1\n';
        expect(keys(nested, 9, ['a', 'b'])).toBe(true);
        expect(keys(nested, 8, ['a', 'b'])).toBe(false);
        expect(keys(nested, 9, ['a', 'c'])).toBe(false);
        expect(keys('a: !m\n  b: 1\n', 9, ['a', 'b'])).toBe(false);
        expect(keys('a: &m\n  b: 1\n', 9, ['a', 'b'])).toBe(false);
    });

    test('a sequence is told from a mapping by where each opens and closes', () => {
        expect(says('[1]\n', 2, 5, [], [1n])).toBe(true);
        expect(says('- 1\n', 2, 5, [], [1n])).toBe(true);
        expect(says('&a [1]\n', 2, 5, [], [1n])).toBe(false);
        expect(says('!t [1]\n', 2, 5, [], [1n])).toBe(false);
        expect(says('{1: }\n', 2, 6, [], { 1: null })).toBe(true);
        expect(says('{}\n', 2, 4, [], {})).toBe(true);
        expect(says('[]\n', 2, 4, [], [])).toBe(true);
        expect(says('[]\n', 2, 4, [], {})).toBe(false);
        expect(says('{}\n', 2, 4, [], [])).toBe(false);
        // Only where each closes tells these apart.
        const closed = (mapping: boolean) =>
            writes(events('[]\n').slice(3, 4), [], [{ kind: 'close', mapping }], 'core');
        expect([closed(false), closed(true)]).toEqual([true, false]);
    });

    test('and refused as layout where the edit was asked', () => {
        const where = (run: () => string): readonly [string, number] | string => {
            try {
                return run();
            } catch (error) {
                return error instanceof YamlError ? [error.kind, error.at] : String(error);
            }
        };
        const text = Array.from('a: 1\nb: 2\n');
        const scalar = {
            from: 4,
            to: 5,
            at: 3,
            fresh: (fresh: readonly unknown[]) => fresh.length === 1,
        };
        expect(where(() => checked(text, readsOf(text), 'a: 3\nb: 2\n', scalar))).toBe(
            'a: 3\nb: 2\n',
        );
        expect(where(() => checked(text, readsOf(text), 'a: 3\nb: 4\n', scalar))).toEqual([
            'layout',
            3,
        ]);
        const none = Array.from('# none\n');
        const document = {
            from: 1,
            to: 1,
            at: 7,
            fresh: (fresh: readonly unknown[]) => fresh.length > 0,
        };
        expect(where(() => checked(none, readsOf(none), '# none\nc: 3\n', document))).toBe(
            '# none\nc: 3\n',
        );
        expect(where(() => checked(none, readsOf(none), '# none\n', document))).toEqual([
            'layout',
            7,
        ]);
    });
});

describe('set and put hand back no text that says more than the edit', () => {
    test('a set and a put that write what they are asked are made', () => {
        expect(set('a: 1 # one\nb: 2\n', ['a'], 3n)).toBe('a: 3 # one\nb: 2\n');
        expect(put('a: 1\n', ['b', 'c'], 'x')).toBe('a: 1\nb:\n  c: x\n');
        expect(put('# none\n', ['b'], 'x')).toBe('# none\nb: x\n');
    });
});
