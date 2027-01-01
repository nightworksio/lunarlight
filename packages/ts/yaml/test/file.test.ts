import { describe, expect, test } from 'vitest';

import { Limits, Options, Yaml } from '../src/index.ts';
import { refused } from './edits.ts';

describe('a Yaml file', () => {
    test('is read once and edited one edit after another', () => {
        const text = '# kept\nhosts:\n  - a\nport: 80\n';
        const file = Yaml.read(text);
        file.set(['port'], 81n);
        file.push(['hosts'], 'b');
        file.insertAt(['hosts'], 0, 'z');
        file.removeAt(['hosts'], 1);
        file.put(['service', 'url'], 'http://b');

        expect(file.text).toBe(
            '# kept\nhosts:\n  - z\n  - b\nport: 81\nservice:\n  url: http://b\n',
        );
        expect(file.original).toBe(text);
        // The document is the one the edits left.
        expect(file.get(['hosts', '1'])?.asString()).toBe('b');
        expect(file.get(['service', 'url'])?.asString()).toBe('http://b');
        expect(file.get(['port'])?.asInteger()).toBe(81n);
    });

    test('is left as it was by an edit that is refused', () => {
        const file = Yaml.read('a: [1]\n');

        expect(
            refused(() => {
                file.set(['b'], null);
            }),
        ).toEqual(['no_path', 0]);
        expect(
            refused(() => {
                file.push(['a', '0'], null);
            })[0],
        ).toBe('mismatch');
        expect(
            refused(() => {
                file.removeAt(['a'], 1);
            })[0],
        ).toBe('no_path');
        expect(
            refused(() => {
                file.insertAt(['a'], 2, null);
            })[0],
        ).toBe('no_path');
        expect(
            refused(() => {
                file.put(['a', 'b'], null);
            })[0],
        ).toBe('mismatch');
        expect(file.text).toBe('a: [1]\n');
        expect(file.get(['a', '0'])?.asInteger()).toBe(1n);
    });

    test('that holds no document is given one by a key put, and refuses every other edit', () => {
        const file = Yaml.read('# a');

        expect(file.document).toBeUndefined();
        expect(file.get([])).toBeUndefined();
        expect(
            refused(() => {
                file.set(['a'], null);
            }),
        ).toEqual(['empty', 3]);
        expect(
            refused(() => {
                file.push(['a'], null);
            }),
        ).toEqual(['empty', 3]);
        expect(
            refused(() => {
                file.insertAt(['a'], 0, null);
            }),
        ).toEqual(['empty', 3]);
        expect(
            refused(() => {
                file.removeAt(['a'], 0);
            }),
        ).toEqual(['empty', 3]);
        // The empty path names the document's own value, which is not there.
        expect(
            refused(() => {
                file.put([], null);
            }),
        ).toEqual(['empty', 3]);
        file.put(['a'], 1n);
        expect(file.text).toBe('# a\na: 1\n');
        expect(file.get(['a'])?.asInteger()).toBe(1n);
        expect(file.document?.length).toBe(2);
    });

    test('is refused for what the reader refuses its text for', () => {
        expect(refused(() => Yaml.read('['))[0]).toBe('syntax');
        expect(refused(() => Yaml.read('a: 1\n---\nb: 2\n'))[0]).toBe('documents');
        const small = new Options({ limits: new Limits().bytes(4).depth(4) });
        expect(refused(() => Yaml.read('a: 1\n', small))[0]).toBe('too_large');
    });

    test('holds every edit to the options it was read within', () => {
        const file = Yaml.read('a: 1\n', new Options({ limits: new Limits().bytes(8).depth(4) }));

        expect(
            refused(() => {
                file.set(['a'], 'longer');
            })[0],
        ).toBe('too_large');
        file.set(['a'], 'ab');
        expect(file.text).toBe('a: ab\n');
    });

    test('finds a value by its path, through aliases', () => {
        const file = Yaml.read('a: &x [1, {b: 2}]\nc: *x\n');
        const found = (path: string[]) => file.get(path)?.asInteger();

        expect(found(['a', '1', 'b'])).toBe(2n);
        expect(found(['c', '0'])).toBe(1n);
        expect(found(['a', '01'])).toBeUndefined();
        expect(found(['a', 'x'])).toBeUndefined();
        expect(found(['a', '2'])).toBeUndefined();
        expect(found(['a', '0', 'b'])).toBeUndefined();
        expect(found(['d'])).toBeUndefined();
        expect(found(['d', 'e'])).toBeUndefined();
        expect(file.get([])?.kind).toBe('mapping');
    });
});

describe('half a character', () => {
    test('in a step or a text is the U+FFFD the text’s UTF-8 holds in its place', () => {
        const file = Yaml.read('"k\uFFFD": 1\nl\uFFFD:\n  - a\n  - b\n');
        expect(file.get(['k\uD800'])?.value()).toBe(1n);
        file.set(['k\uDC00'], 'x\uD800');
        expect(file.text).toBe('"k\uFFFD": x\uFFFD\nl\uFFFD:\n  - a\n  - b\n');
        file.put(['n\uD800'], 'v\uDC00');
        expect(file.text).toBe('"k\uFFFD": x\uFFFD\nl\uFFFD:\n  - a\n  - b\nn\uFFFD: v\uFFFD\n');
        file.push(['l\uD800'], 'c\uD800');
        file.insertAt(['l\uDC00'], 0, 'd\uDC00');
        file.removeAt(['l\uD800'], 1);
        expect(file.text).toBe(
            '"k\uFFFD": x\uFFFD\nl\uFFFD:\n  - d\uFFFD\n  - b\n  - c\uFFFD\nn\uFFFD: v\uFFFD\n',
        );
    });
});

test('a collection that holds nothing is written in place, and a comment is passed by its column', () => {
    const edited = (text: string, edit: (yaml: Yaml) => void): string => {
        const yaml = Yaml.read(text);
        edit(yaml);
        return yaml.text;
    };
    expect(
        edited('- a\n', (yaml) => {
            yaml.push([], new Map([['k', []]]));
        }),
    ).toBe('- a\n- k: []\n');
    expect(
        edited('a: 1\n', (yaml) => {
            yaml.put(['b'], new Map([['k', new Map()]]));
        }),
    ).toBe('a: 1\nb:\n  k: {}\n');
    expect(
        edited('a:\n  - b\n   \t # c\nd: 1\n', (yaml) => {
            yaml.push(['a'], 'x');
        }),
    ).toBe('a:\n  - b\n   \t # c\n  - x\nd: 1\n');
});
