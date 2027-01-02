import { describe, expect, test } from 'vitest';

import { readsOf } from '../src/edit.ts';
import { Options, Tagged, type Tree, Yaml } from '../src/index.ts';
import { layoutOf } from '../src/layout.ts';
import { isTag, stands } from '../src/spell.ts';
import { push, put, refused, set } from './edits.ts';
import { quick } from '../../tools/quick.ts';

describe('a mapping', () => {
    test('is a Map or a plain object of its keys, in their order', () => {
        const written = 'a:\n  b: 1\n  k:\n    - x\n';
        const map = new Map<string, Tree>([
            ['b', 1n],
            ['k', ['x']],
        ]);
        expect(set('a:\n', ['a'], map)).toBe(written);
        expect(set('a:\n', ['a'], { b: 1n, k: ['x'] })).toBe(written);
        // An object names a key that is a whole number first, which a Map does not.
        expect(set('a:\n', ['a'], { k: 1n, 2: 2n })).toBe("a:\n  '2': 2\n  k: 1\n");
        const numbered = new Map<string, Tree>([
            ['k', 1n],
            ['2', 2n],
        ]);
        expect(set('a:\n', ['a'], numbered)).toBe("a:\n  k: 1\n  '2': 2\n");
    });

    test('and its texts hold half a character as U+FFFD', () => {
        const options = new Options({ tags: true });
        const value = { 'k\uD800': ['x\uDC00', new Tagged('!t', 'y\uD800')] };
        expect(set('a:\n', ['a'], value, options)).toBe(
            'a:\n  k\uFFFD:\n    - x\uFFFD\n    - !t y\uFFFD\n',
        );
        const tagged = new Tagged('!\uD800', 'x');
        expect(refused(() => set('a:\n', ['a'], tagged, options))).toEqual(['tag', 1]);
    });
});

test('a value as deep as its caller builds is taken apart, and refused for its depth', () => {
    let deep: Tree = [];
    for (let level = 0; level < 20_000; level++) {
        deep = [deep];
    }
    expect(refused(() => set('a: 1\n', ['a'], deep))[0]).toBe('too_deep');
});

test('a text with its tag shows neither', () => {
    const tagged = new Tagged('!secret', 'hunter2');
    expect([tagged.tag, tagged.text]).toEqual(['!secret', 'hunter2']);
    expect(JSON.stringify(tagged)).toBe('{}');
});

test('a tag is what YAML writes as one', () => {
    const tags = [
        '!',
        '!secret',
        '!a-b.c_d',
        '!!str',
        '!h-1!name',
        '!a%2Cb',
        '!<tag:example.com,2026:x>',
        '!<!a[0]>',
    ];
    const none = [
        ...['', 'secret', '&a', '!a b', '!a,b', '!a]', '!a{', '!a\n', '!é', '!a%2', '!a%zz'],
        ...['!a%2g', '!!', '!h!', '!h.1!x', '!a!b!c', '!<>', '!<a', '!<a b>', '!<a> b>', '!<a%2>'],
    ];
    expect(tags.filter((tag) => !isTag(tag))).toEqual([]);
    expect(none.filter((tag) => isTag(tag))).toEqual([]);
});

test('the first of each says how a text is laid out', () => {
    const cases: [string, number, number][] = [
        ['', 2, 2],
        ['a: 1\n', 2, 2],
        ['a:\n    b: 1\n', 4, 4],
        ['a:\n    b: 1\nc:\n  d: 1\n', 4, 4],
        ['a:\n- b\n', 2, 0],
        ['a:\n    - b\n', 2, 4],
        ['a:\n    - b\nc:\n- d\n', 2, 4],
        ['a:\n   b:\n    - c\n', 3, 1],
        ['a:\n  - b:\n       c: 1\n', 3, 2],
        // What is in brackets, and what an item holds, says nothing.
        ['a: {b:\n      {c: [d]}}\n', 2, 2],
        ['-   a: 1\n', 2, 2],
        ['- - a\n', 2, 2],
        // An anchor stands between the key and the sequence's first item, so the next says it.
        ['a: &x\n    - b\nc:\n- d\n', 2, 0],
    ];
    for (const [text, step, dash] of cases) {
        const chars = Array.from(text);
        expect(layoutOf(chars, readsOf(chars)), text).toEqual({ step, dash });
    }
});

describe('a block over a scalar', () => {
    const list = ['x', 'y'];

    test('goes below its key, and what stood beside the scalar stays', () => {
        expect(set('a: 1   # c\nb: 2\n', ['a'], list)).toBe('a:   # c\n  - x\n  - y\nb: 2\n');
        expect(set('a: 1  \t\r\n', ['a'], list)).toBe('a:\r\n  - x\r\n  - y\r\n');
        expect(set('- a: 1\n', ['0', 'a'], list)).toBe('- a:\n    - x\n    - y\n');
        expect(set('a: |- # c\n  y\n\nb: 2\n', ['a'], list)).toBe('a: # c\n  - x\n  - y\n\nb: 2\n');
        expect(set('a: > # c\nb: 2\n', ['a'], list)).toBe('a: # c\n  - x\n  - y\nb: 2\n');
        expect(set('--- 1 # c\n', [], list)).toBe('--- # c\n- x\n- y\n');
    });

    test('takes the column of one on a line of its own, and of an item', () => {
        expect(set('a:\n     1 # c\n', ['a'], list)).toBe('a:\n     - x\n     - y # c\n');
        expect(set('\uFEFF1\n', [], list)).toBe('\uFEFF- x\n- y\n');
        expect(set('-  1\n- 2\n', ['0'], list)).toBe('-  - x\n   - y\n- 2\n');
        expect(set('s:\n  - 1 # c\n', ['s', '0'], list)).toBe('s:\n  - # c\n    - x\n    - y\n');
    });
});

test('a value under a wide margin is refused for its bytes', () => {
    // Each line added is as wide as half the text, so what is written stops past the bytes.
    const text = `a:\n${' '.repeat(500_000)}- 1\n`;
    const items = Array.from({ length: 1000 }, () => [null, null, null]);
    expect(refused(() => push(text, ['a'], items))).toEqual(['too_large', 1_048_576]);
});

test('a key put at an index is refused where that is no place', () => {
    const file = Yaml.read('a: 1\nb: 2\n');
    for (const index of [-1, 0.5, 3, Number.NaN]) {
        expect(
            refused(() => {
                file.putAt(['x'], index, 1n);
            }),
        ).toEqual(['no_path', 0]);
    }
    file.putAt(['x'], 2, 1n);
    file.putAt(['y'], 0, 1n);
    expect(file.text).toBe('y: 1\na: 1\nb: 2\nx: 1\n');
    expect(
        refused(() => {
            Yaml.read('# none').putAt([], 0, 1n);
        }),
    ).toEqual(['empty', 6]);
    expect(
        refused(() => {
            Yaml.read('a:\n').insertAt(['a'], 1, 1n);
        }),
    ).toEqual(['no_path', 1]);
});

test('a tag that is there is asked as it is written', () => {
    const options = new Options({ tags: true });
    const same = "p: !a  'x'\n";
    expect(set(same, ['p'], new Tagged('!a', 'x'), options)).toBe(same);
    expect(set('p: x\n', ['p'], new Tagged('!a', 'x'), options)).toBe('p: !a x\n');
    expect(set(same, ['p'], new Tagged('!a', 'y'), options)).toBe("p: !a 'y'\n");
    expect(set(same, ['p'], new Tagged('!b', 'x'), options)).toBe("p: !b 'x'\n");
    expect(put('a: 1\n', ['p'], new Tagged('!a', 'x'), options)).toBe('a: 1\np: !a x\n');
});

test('a tag and a text of ten million characters are read without running out of stack', () => {
    const most = quick(10_000_000, 100_000);
    for (const tag of [`!${'a'.repeat(most)}`, `!a!${'a%41'.repeat(most / 4)}`]) {
        expect([isTag(tag), isTag(`${tag}[`)]).toEqual([true, false]);
    }
    // Past Latin-1, a class that holds characters of two code units takes stack for each it reads.
    const text = '\u4e00'.repeat(most);
    expect([stands(text), stands(`${text}\n`)]).toEqual([true, false]);
});
