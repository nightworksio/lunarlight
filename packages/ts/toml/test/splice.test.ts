// A section of another TOML file, or an item of its array of tables, spliced in with its own bytes,
// as the Rust crate's `Toml` splices one. Each case here is one of the crate's own tests.
import { describe, expect, test } from 'vitest';

import { Limits, Toml, TomlError, type Value as TomlValue } from '../src/index.ts';

const PRESETS =
    '# presets\n[preset.dark] # the dark one\n# colours\n' +
    'bg = "#000"   # black\nfg = 1\n\n[preset.dark.extra]\nk = true\n\n[other]\nz = 0\n';

const ITEMS =
    '[[presets]]\nname = "a"\n[[presets]] # second\n' + 'name = "b" # bee\n[presets.opts]\nx = 1\n';

/** `value` as text a reader of either order of a table's keys writes alike. */
function canonical(value: TomlValue | undefined): string {
    if (value === undefined) {
        return 'none';
    }
    if (value.kind === 'table') {
        const entries = value.entries().map(([key, item]) => `${key}=${canonical(item)}`);
        return `{${entries.sort().join(',')}}`;
    }
    if (value.kind === 'list') {
        return `[${value.items().map(canonical).join(',')}]`;
    }
    return value.written('basic');
}

/** `text` with the table at `fromPath` of `from` spliced in at `path`, the table read back there. */
function spliced(
    text: string,
    path: readonly string[],
    from: string,
    fromPath: readonly string[],
): string {
    const file = Toml.read(text);
    const source = Toml.read(from);
    file.splice(path, source, fromPath);
    const taken = source.get(fromPath);
    const there = file.get(path);
    if (taken !== undefined) {
        const read = there?.kind === 'list' ? there.items().at(-1) : there;
        expect(canonical(read)).toBe(canonical(taken));
    }
    return file.text;
}

/** What splicing is refused for: its kind, its byte and its path, the file left as it was. */
function refused(
    text: string,
    path: readonly string[],
    from: string,
    fromPath: readonly string[],
): [string, number | undefined, readonly string[]] {
    const file = Toml.read(text);
    try {
        file.splice(path, Toml.read(from), fromPath);
    } catch (error) {
        expect(file.text).toBe(text);
        if (error instanceof TomlError) {
            return [error.kind, error.at, error.path ?? []];
        }
        throw error;
    }
    throw new Error('the splice was made');
}

describe('a TOML section spliced in', () => {
    test('keeps its own bytes', () => {
        expect(spliced('title = "x"\n', ['theme'], PRESETS, ['preset', 'dark'])).toBe(
            'title = "x"\n\n[theme] # the dark one\n# colours\nbg = "#000"   # black\n' +
                'fg = 1\n\n[theme.extra]\nk = true\n',
        );
        expect(
            spliced('[tool]\nx = 1\n[other]\n', ['tool', 'app'], PRESETS, ['preset', 'dark']),
        ).toBe(
            '[tool]\nx = 1\n\n[tool.app] # the dark one\n# colours\nbg = "#000"   # black\n' +
                'fg = 1\n\n[tool.app.extra]\nk = true\n[other]\n',
        );
        expect(
            spliced('', ['a b'], '[ "pre set" . dark ] # c\nk = 1\n["pre set".dark.sub]\nj = 2\n', [
                'pre set',
                'dark',
            ]),
        ).toBe('["a b"] # c\nk = 1\n["a b".sub]\nj = 2\n');
        expect(spliced('', ['t'], ' [ s ]\nk = 1\n [  s.x ]\nj = 2\n', ['s'])).toBe(
            ' [t]\nk = 1\n [  t.x ]\nj = 2\n',
        );
        expect(spliced('', ['t'], '\t[\ts ]\nk = 1\n\t[\ts.x ]\nj = 2\n', ['s'])).toBe(
            '\t[t]\nk = 1\n\t[\tt.x ]\nj = 2\n',
        );
        expect(spliced('[[p]]\nn = 1\n', ['p', '0', 'new'], '[t]\nk = 1\n', ['t'])).toBe(
            '[[p]]\nn = 1\n\n[p.new]\nk = 1\n',
        );
        expect(spliced('[a.b]\nk = 1\n', ['a', 'c'], '[t]\nk = 1\n', ['t'])).toBe(
            '[a.b]\nk = 1\n\n[a.c]\nk = 1\n',
        );
        expect(spliced('a = 1\n', ['t'], '[t]\r\nk = 1', ['t'])).toBe('a = 1\n\n[t]\r\nk = 1\n');
        expect(spliced('', ['t'], '[s.x]\nk = 1\n[s]\nj = 2\n', ['s'])).toBe(
            '[t.x]\nk = 1\n[t]\nj = 2\n',
        );
        expect(spliced('', ['t'], '[s]\na = 1\n[o]\nb = 2\n[s.x]\nc = 3\n', ['s'])).toBe(
            '[t]\na = 1\n[t.x]\nc = 3\n',
        );
    });

    test('over a table replaces it in place', () => {
        expect(
            spliced(
                'a = 1\n\n[theme] # mine\nbg = "#fff"\n[theme.extra]\nz = 1\n\n[after]\nq = 1\n',
                ['theme'],
                PRESETS,
                ['preset', 'dark'],
            ),
        ).toBe(
            'a = 1\n\n[theme] # the dark one\n# colours\nbg = "#000"   # black\nfg = 1\n\n' +
                '[theme.extra]\nk = true\n\n[after]\nq = 1\n',
        );
        expect(spliced('[x.y]\nk = 1\n[z]\n', ['x'], '[t]\nj = 2\n', ['t'])).toBe(
            '[x]\nj = 2\n[z]\n',
        );
        expect(
            spliced('[t]\na = 1\n[o]\nb = 2\n[t.x]\nc = 3\n', ['t'], '[s]\nj = 2\n', ['s']),
        ).toBe('[t]\nj = 2\n[o]\nb = 2\n');
        expect(spliced('[[p]]\nn = 1\n[[p]]\nn = 2\n', ['p', '0'], ITEMS, ['presets', '1'])).toBe(
            '[[p]] # second\nname = "b" # bee\n[p.opts]\nx = 1\n[[p]]\nn = 2\n',
        );
        expect(spliced('[[p]]\nn = 1\n', ['p', '0'], '[t] # c\nk = 1\n', ['t'])).toBe(
            '[[p]] # c\nk = 1\n',
        );
        expect(spliced('[theme]\nk = 0\n', ['theme'], ITEMS, ['presets', '0'])).toBe(
            '[theme]\nname = "a"\n',
        );
    });

    test('onto an array of tables is its last item', () => {
        expect(spliced('[[presets]]\nname = "mine"\n', ['presets'], ITEMS, ['presets', '1'])).toBe(
            '[[presets]]\nname = "mine"\n\n[[presets]] # second\nname = "b" # bee\n' +
                '[presets.opts]\nx = 1\n',
        );
        expect(spliced('[[p]]\n', ['p'], PRESETS, ['preset', 'dark'])).toBe(
            '[[p]]\n\n[[p]] # the dark one\n# colours\nbg = "#000"   # black\nfg = 1\n\n' +
                '[p.extra]\nk = true\n',
        );
        expect(spliced('[[p]]\n', ['p'], '[s.x]\nk = 1\n# s\n[s]\nj = 2\n', ['s'])).toBe(
            '[[p]]\n\n[[p]]\nj = 2\n[p.x]\nk = 1\n# s\n',
        );
        expect(spliced('[[p]]\n', ['p'], '[s.x]\nk = 1\n[o]\n[s]\nj = 2\n', ['s'])).toBe(
            '[[p]]\n\n[[p]]\nj = 2\n[p.x]\nk = 1\n',
        );
        expect(spliced('a = 1\n', ['tools'], ITEMS, ['presets', '0'])).toBe(
            'a = 1\n\n[[tools]]\nname = "a"\n',
        );
    });

    test('is a section alone', () => {
        // About the file spliced from, by kinds of its own.
        expect(refused('', ['t'], 'x = 1\n', ['x'])).toEqual(['source_mismatch', 0, ['x']]);
        expect(refused('', ['t'], 'x = 1\n', ['x', 'y'])).toEqual([
            'source_mismatch',
            0,
            ['x', 'y'],
        ]);
        expect(refused('', ['t'], '[a.b]\n', ['a'])).toEqual(['source_mismatch', 1, ['a']]);
        expect(refused('', ['t'], 't = { k = 1 }\n', ['t'])).toEqual(['source_mismatch', 0, ['t']]);
        expect(refused('', ['t'], '[[p]]\n', ['p'])).toEqual(['source_mismatch', 2, ['p']]);
        expect(refused('', ['t'], '[t]\n', ['u'])).toEqual(['no_source', 0, ['u']]);
        expect(refused('a = 1\n', [], '[t]\n', ['t'])).toEqual(['no_path', 0, []]);
        expect(refused('t = { k = 1 }\n', ['t', 'u'], '[t]\n', ['t'])).toEqual([
            'mismatch',
            0,
            ['t', 'u'],
        ]);
        expect(refused('t = { k = 1 }\n', ['t', 'k'], '[t]\n', ['t'])).toEqual([
            'mismatch',
            6,
            ['t', 'k'],
        ]);
        expect(refused('[s]\nt.k = 1\n', ['s', 't', 'u'], '[t]\n', ['t'])).toEqual([
            'mismatch',
            4,
            ['s', 't', 'u'],
        ]);
        expect(refused('a = [1]\n', ['a', '0'], '[t]\n', ['t'])).toEqual([
            'mismatch',
            5,
            ['a', '0'],
        ]);
        expect(refused('x = 1\n', ['x', 'y'], '[t]\n', ['t'])).toEqual(['mismatch', 0, ['x', 'y']]);
    });

    test('over a value that is no section is refused, and the value stays', () => {
        expect(
            refused('routes = [{ id = "a" }]\n', ['routes'], '[[r]]\nid = "b"\n', ['r', '0']),
        ).toEqual(['mismatch', 0, ['routes']]);
        expect(refused('a = 0\ntheme = 1\n', ['theme'], '[t]\nk = 1\n', ['t'])).toEqual([
            'mismatch',
            6,
            ['theme'],
        ]);
        expect(refused('t = { k = 1 }\n', ['t'], '[t]\n', ['t'])).toEqual(['mismatch', 0, ['t']]);
        expect(refused('[s]\nt.k = 1\n', ['s', 't'], '[t]\n', ['t'])).toEqual([
            'mismatch',
            4,
            ['s', 't'],
        ]);
        expect(refused('a = []\n', ['a'], '[[p]]\n', ['p', '0'])).toEqual(['mismatch', 0, ['a']]);
    });

    test('past the limits is refused', () => {
        const file = Toml.read('a = 1\n', new Limits().lines(3));
        expect(() => {
            file.splice(['t'], Toml.read(PRESETS), ['preset', 'dark']);
        }).toThrow(TomlError);
        expect(file.text).toBe('a = 1\n');
    });
});
