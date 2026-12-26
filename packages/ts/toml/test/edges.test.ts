// The edges of the reader and the writer that the vectors do not reach: each answered as the Rust
// crate answers it.
import { describe, expect, test } from 'vitest';

import { type Node, nodeAt, tableAt } from '../src/document.ts';
import { Toml, TomlError, Value as TomlValue } from '../src/index.ts';
import { integer } from '../src/value.ts';

/** The kind, line and column of the error `edit` is refused with, or what it answers. */
function said(edit: () => unknown): unknown {
    try {
        return edit();
    } catch (error) {
        if (error instanceof TomlError) {
            return [error.kind, error.line, error.column];
        }
        throw error;
    }
}

describe('a TOML document', () => {
    test('names the node a TOML document lacks', () => {
        expect(() => nodeAt([], 3)).toThrow(new RangeError('the TOML document has no node 3'));
        const root = Toml.read('a = 1\n');
        expect(root.get(['a'])?.number()).toBe(1n);
        expect(() => tableAt([{ table: undefined }] as unknown as Node[], 0)).toThrow(
            new RangeError('the node 0 of the TOML document is no table'),
        );
    });
});

describe('a TOML file', () => {
    const edited = (text: string, edit: (file: Toml) => void): unknown =>
        said(() => {
            const file = Toml.read(text);
            edit(file);
            return file.text;
        });
    const refusal = (text: string): unknown => said(() => Toml.read(text));

    test('refuses what no TOML reader reads, where it is', () => {
        expect(
            [
                'a = [1,\r2]\n',
                'a = truex\n',
                'a = 12024-01-01 12:00:00\n',
                'a = 2024-01-01\t12:00:00\n',
                'a = 2024-01-01abc 1\n',
                'a = "x\\ \n"\n',
                'a = """x\x01"""\n',
                "a = '''x\x01'''\n",
                'a = """x\ry"""\n',
                'a = """a\\ x\nb"""\n',
                'a = """a\\ \rX"""\n',
                'a = "\\U00110000"\n',
                'a = [\n',
                'a = {x = 1,\n',
                'a = """x\x01\ny"""\n',
                "a = '''x\x01\ny'''\n",
                'a = xtrue\n',
                'a = 1\rb = 2\n',
                'a = 1 # x\x01\n',
                'a = 1 # x\ry\nb = 2\n',
            ].map(refusal),
        ).toEqual([
            ['toml', 1, 8],
            ['toml', 1, 5],
            ['toml', 1, 17],
            ['toml', 1, 16],
            ['toml', 1, 19],
            ['toml', 1, 7],
            ['toml', 1, 9],
            ['toml', 1, 9],
            ['toml', 1, 9],
            ['toml', 1, 9],
            ['toml', 1, 9],
            ['toml', 1, 6],
            ['toml', 2, 1],
            ['toml', 2, 1],
            ['toml', 1, 9],
            ['toml', 1, 9],
            ['toml', 1, 5],
            ['toml', 1, 6],
            ['toml', 1, 10],
            ['toml', 1, 10],
        ]);
    });

    test('reads what TOML reads', () => {
        expect(Toml.read('a = """a\\ \r\n  b"""\n').get(['a'])?.said()).toBe('ab');
        expect(Toml.read('a = "\\U0010FFFF"\n').get(['a'])?.said()).toBe('\u{10FFFF}');
        expect(Toml.read('a = """x\r\ny"""\n').get(['a'])?.said()).toBe('x\r\ny');
        expect(Toml.read("a = '''x\r\ny'''\n").get(['a'])?.said()).toBe('x\r\ny');
        expect(Toml.read('a = 1 # x\r\nb = 2\n').get(['b'])?.number()).toBe(2n);
        const tables = Toml.read('[[a]]\n[[a]]\n[a.b]\nx = 1\n');
        expect([
            tables.get(['a', '1', 'b', 'x'])?.number(),
            tables.get(['a', '0', 'b', 'x']),
        ]).toEqual([1n, undefined]);
    });

    test('steps into an array by an index of its items alone', () => {
        const set = (text: string, path: string[]) =>
            edited(text, (file) => {
                file.set(path, TomlValue.integer(1n));
            });
        expect(set('arr = [1, 2]\n', ['arr', '10'])).toEqual(['no_path', 1, 1]);
        expect(set('arr = [1, 2]\n', ['arr', '1x'])).toEqual(['mismatch', 1, 1]);
        expect(set('a = 1\n', ['a', '0'])).toEqual(['mismatch', 1, 1]);
    });

    test('renames a key everywhere the file names it', () => {
        const renamed = (text: string) =>
            edited(text, (file) => {
                file.rename(['a'], 'c');
            });
        expect(renamed('[a.b]\nx = 1\n[a]\ny = 1\n')).toBe('[c.b]\nx = 1\n[c]\ny = 1\n');
        expect(renamed('[[a]]\nx = 1\n[[a]]\ny = 1\n')).toBe('[[c]]\nx = 1\n[[c]]\ny = 1\n');
        expect(renamed('a.b = 1\na.c = 2\n')).toBe('c.b = 1\nc.c = 2\n');
    });

    test('takes out a line with its `\\r\\n`', () => {
        expect(
            edited('a = 1\r\nb = 2\r\n', (file) => {
                file.remove(['a']);
            }),
        ).toBe('b = 2\r\n');
    });

    test('takes the members of an inline table out together', () => {
        expect(
            edited('t = { b = 3, a.x = 1, a.y = 2 }\n', (file) => {
                file.remove(['t', 'a']);
            }),
        ).toBe('t = { b = 3 }\n');
        expect(
            edited('t = { a.x = 1, a.y = 2, b = 3 }\n', (file) => {
                file.remove(['t', 'a']);
            }),
        ).toBe('t = { b = 3 }\n');
    });

    test('adds a key at an index in a basic string, before the member there', () => {
        const at = (text: string, path: string[], index: number) =>
            edited(text, (file) => {
                file.insertAt(path, index, 'k', TomlValue.text('v'));
            });
        expect(at('x = 1\n\n# c\n[a]\ny = 2\n', [], 1)).toBe('x = 1\nk = "v"\n\n# c\n[a]\ny = 2\n');
        expect(at('x = 1\n[[a]]\ny = 2\n', [], 1)).toBe('x = 1\nk = "v"\n[[a]]\ny = 2\n');
        expect(at('x = 1\ny = 2\n', [], 1)).toBe('x = 1\nk = "v"\ny = 2\n');
        expect(at('t = { a = 1 }\n', ['t'], 0)).toBe('t = { k = "v", a = 1 }\n');
        expect(at('a.b = 1\nc = 2\n', ['a'], 0)).toBe('a.k = "v"\na.b = 1\nc = 2\n');
        expect(at('[a.b.c]\nx = 1\n', ['a'], 0)).toBe('[a]\nk = "v"\n\n[a.b.c]\nx = 1\n');
        expect(at('x = 1\n\n# c\n[a.b]\ny = 2\n', [], 1)).toBe(
            'x = 1\nk = "v"\n\n# c\n[a.b]\ny = 2\n',
        );
    });

    test('adds a table after the run of sections of the one it is in', () => {
        expect(
            edited('[a]\nx = 1\n[b]\ny = 2\n[a.c]\nz = 3\n', (file) => {
                file.put(['a', 'd', 'w'], TomlValue.integer(1n));
            }),
        ).toBe('[a]\nx = 1\n\n[a.d]\nw = 1\n[b]\ny = 2\n[a.c]\nz = 3\n');
        expect(
            edited('[a]\nx = 1\n[b]\ny = 2\n\n', (file) => {
                file.put(['a', 'd', 'w'], TomlValue.integer(1n));
            }),
        ).toBe('[a]\nx = 1\n\n[a.d]\nw = 1\n[b]\ny = 2\n\n');
        expect(
            edited('', (file) => {
                file.put(['t', 'k'], TomlValue.text('v'));
            }),
        ).toBe('[t]\nk = "v"\n');
    });

    test('holds an integer to 64 bits, written in a base by its digits alone', () => {
        expect(() => TomlValue.integer(2n ** 63n)).toThrow(
            new RangeError('a TOML integer is held in 64 bits'),
        );
        expect(
            [
                '0xg1',
                '0x1g',
                '0o8',
                '0o18',
                '0o81',
                '0b2',
                '0b12',
                '0b21',
                '1-2',
                '0x01',
                '-9223372036854775809',
            ].map(integer),
        ).toEqual([
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
            1n,
            undefined,
        ]);
    });

    test('tells an empty array from the empty text', () => {
        expect(TomlValue.list([]).equals(TomlValue.text(''))).toBe(false);
        expect(TomlValue.list([]).equals(TomlValue.list([]))).toBe(true);
    });
});
