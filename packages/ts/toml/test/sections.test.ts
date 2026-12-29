// A table as a value of a TOML file, as the Rust crate's `Toml` takes one: set, added, pushed onto
// an array of tables and cleared, with every other character as it was. Each case here is one of
// the crate's own tests.
import { describe, expect, test } from 'vitest';

import { Limits, MOST_DEPTH, Toml, Value as TomlValue } from '../src/index.ts';

import { put, refusal } from './edits.ts';

const int = (value: number): TomlValue => TomlValue.integer(BigInt(value));
const txt = (value: string): TomlValue => TomlValue.text(value);
const yes = TomlValue.bool(true);
const table = (...entries: [string, TomlValue][]): TomlValue => TomlValue.table(entries);
const list = (...items: TomlValue[]): TomlValue => TomlValue.list(items);

/** `text` with `value` pushed onto `path`, which reads back as its last item. */
function pushed(text: string, path: readonly string[], value: TomlValue): string {
    const file = Toml.read(text);
    file.push(path, value);
    expect(file.get(path)?.items().at(-1)?.equals(value)).toBe(true);
    return file.text;
}

/** `text` with the table at `path` cleared, which reads back as an empty table. */
function cleared(text: string, path: readonly string[]): string {
    const file = Toml.read(text);
    file.clear(path);
    expect(file.get(path)?.equals(table())).toBe(true);
    return file.text;
}

describe('a TOML table', () => {
    test('is read as a value with its keys in the order the file names them', () => {
        const file = Toml.read(
            "z = 1\n[t]\nb = 'x'\na.c = true\ninline = { k = [1] }\n[t.sub]\n[[p]]\nn = 1\n[[p]]\n",
        );
        const expected = table(
            ['b', txt('x')],
            ['a', table(['c', yes])],
            ['inline', table(['k', list(int(1))])],
            ['sub', table()],
        );
        expect(file.get(['t'])?.equals(expected)).toBe(true);
        expect(file.get(['p'])?.equals(list(table(['n', int(1)]), table()))).toBe(true);
        expect(file.get([])?.entries().length).toBe(3);
        expect(file.get(['t'])?.equals(table(['b', txt('x')]))).toBe(false);
        expect(Toml.read('[t]\nu.f = 1.5\n').get(['t'])).toBeUndefined();
        expect(Toml.read('[[p]]\nf = 1.5\n').get(['p'])).toBeUndefined();
    });

    test('nested past the bound is read as none', () => {
        const deep = Array.from({ length: MOST_DEPTH }, () => 'a');
        const file = Toml.read(`[${deep.join('.')}]\nk = 1\n`);
        expect(file.get(deep)?.equals(table(['k', int(1)]))).toBe(true);
        expect(file.get(deep.slice(0, 1))).toBeDefined();
        expect(file.get([])).toBeUndefined();
        // An item of an array of tables is a table as deep again as its array.
        const items = (count: number): string =>
            Array.from({ length: count }, (_, at) => `[[${deep.slice(0, at + 1).join('.')}]]`).join(
                '\n',
            );
        expect(Toml.read(items(MOST_DEPTH / 2 - 1)).get([])).toBeDefined();
        expect(Toml.read(items(MOST_DEPTH / 2)).get([])).toBeUndefined();
    });

    test('added where a header can open it is a section of its own', () => {
        expect(
            put('name = "x" # n\n', ['server'], table(['host', txt('a')], ['port', int(80)])),
        ).toBe('name = "x" # n\n\n[server]\nhost = "a"\nport = 80\n');
        expect(
            put(
                '',
                ['a'],
                table(
                    ['x', int(1)],
                    ['empty', list()],
                    ['b', table(['y', int(2)])],
                    ['list', list(table(['z', int(3)]), table(['z', int(4)]))],
                ),
            ),
        ).toBe(
            '[a]\nx = 1\nempty = []\n\n[a.b]\ny = 2\n\n[[a.list]]\nz = 3\n\n[[a.list]]\nz = 4\n',
        );
        expect(put('[s]\nx = 1\n[s.t]\ny = 2\n\n[u]\n', ['s', 'v'], table(['k', txt('v')]))).toBe(
            '[s]\nx = 1\n[s.t]\ny = 2\n\n[s.v]\nk = "v"\n\n[u]\n',
        );
        expect(put('[[p]]\nn = 1\n[[p]]\nn = 2\n', ['p', '0', 't'], table(['k', int(1)]))).toBe(
            '[[p]]\nn = 1\n\n[p.t]\nk = 1\n[[p]]\nn = 2\n',
        );
        expect(put('a = 1\r\n', ['x', 'y'], table())).toBe('a = 1\r\n\r\n[x.y]\r\n');
        expect(put('[a.b]\n', ['a', 'c'], table(['k', int(1)]))).toBe('[a.b]\n\n[a.c]\nk = 1\n');
        expect(put('a = 1', ['bin'], list(table(['name', txt('x')])))).toBe(
            'a = 1\n\n[[bin]]\nname = "x"\n',
        );
    });

    test('anywhere else is written in braces', () => {
        expect(put('t = { a = 1 }\n', ['t', 'u'], table(['k', int(1)], ['e', table()]))).toBe(
            't = { a = 1, u = { k = 1, e = {} } }\n',
        );
        expect(put('a.b = 1\n', ['a', 'c'], table(['k', int(1)]))).toBe(
            'a.b = 1\na.c = { k = 1 }\n',
        );
        expect(put('x = 1 # c\n', ['x'], table(['q r', int(1)]))).toBe('x = { "q r" = 1 } # c\n');
        expect(put('a = [1, 2]\n', ['a'], list(table(['k', int(1)])))).toBe('a = [{ k = 1 }]\n');
        expect(put('a = [1, 2]\n', ['a', '1'], table())).toBe('a = [1, {}]\n');
    });

    test('set over one keeps its header and its place', () => {
        expect(
            put(
                '# servers\n[server] # main\nhost = "a" # old\nport = 1\n\n[other]\nx = 1\n',
                ['server'],
                table(['host', txt('b')], ['tls', table(['on', yes])]),
            ),
        ).toBe(
            '# servers\n[server] # main\nhost = "b"\n\n[server.tls]\non = true\n\n[other]\nx = 1\n',
        );
        expect(put('[[p]]\nn = 1\n[[p]]\nn = 2\n', ['p', '1'], table(['m', int(3)]))).toBe(
            '[[p]]\nn = 1\n[[p]]\nm = 3\n',
        );
        expect(put('a.b = 1\nc = 2\n', ['a'], table(['k', int(1)]))).toBe('c = 2\n\n[a]\nk = 1\n');
        expect(put('[a.b]\nx = 1\n', ['a'], table(['k', int(1)]))).toBe('[a]\nk = 1\n');
        expect(put('t = { a = 1 } # c\n', ['t'], table(['b', int(2)]))).toBe('t = { b = 2 } # c\n');
        const same = "[t]\nb   =  0x1 # one\na.c = 'x'\n";
        const file = Toml.read(same);
        file.set(['t'], table(['b', int(1)], ['a', table(['c', txt('x')])]));
        expect(file.text).toBe(same);
    });

    test('is pushed onto an array of tables', () => {
        expect(pushed('[[bin]]\nname = "a"\n\n[other]\n', ['bin'], table(['name', txt('b')]))).toBe(
            '[[bin]]\nname = "a"\n\n[[bin]]\nname = "b"\n\n[other]\n',
        );
        expect(
            pushed(
                '[[p]]\nn = 1\n[p.t]\nk = 1\n[x]\n',
                ['p'],
                table(['n', int(2)], ['t', table(['k', int(2)])]),
            ),
        ).toBe('[[p]]\nn = 1\n[p.t]\nk = 1\n\n[[p]]\nn = 2\n\n[p.t]\nk = 2\n[x]\n');
        expect(
            pushed('[[a]]\n[[a.b]]\nk = 1\n[[a]]\n', ['a', '0', 'b'], table(['k', int(2)])),
        ).toBe('[[a]]\n[[a.b]]\nk = 1\n\n[[a.b]]\nk = 2\n[[a]]\n');
        expect(pushed('a = 1\n', ['bin'], table(['name', txt('x')]))).toBe(
            'a = 1\n\n[[bin]]\nname = "x"\n',
        );
        expect(pushed('[t]\nx = 1\n', ['t', 'p'], table())).toBe('[t]\nx = 1\n\n[[t.p]]\n');
        expect(pushed('t = {}\n', ['t', 'p'], table())).toBe('t = { p = [{}] }\n');
    });
});

describe('an item pushed onto an array', () => {
    test('goes after its last', () => {
        expect(pushed('a = [1, 2]\n', ['a'], int(3))).toBe('a = [1, 2, 3]\n');
        expect(pushed('a = []\n', ['a'], int(3))).toBe('a = [3]\n');
        expect(pushed('a = [ ] # c\n', ['a'], int(3))).toBe('a = [3] # c\n');
        expect(pushed('a = [  ]\n', ['a'], int(3))).toBe('a = [3]\n');
        expect(pushed('a = [ # none\n]\n', ['a'], int(3))).toBe('a = [3 # none\n]\n');
        expect(pushed('a = [\n  1,\n  2, # two\n]\n', ['a'], int(3))).toBe(
            'a = [\n  1,\n  2, # two\n  3,\n]\n',
        );
        expect(pushed('a = [\n  1,\n  2 # two\n]\n', ['a'], int(3))).toBe(
            'a = [\n  1,\n  2, # two\n  3\n]\n',
        );
        expect(pushed('a = [\r\n    1,\r\n]\r\n', ['a'], int(3))).toBe(
            'a = [\r\n    1,\r\n    3,\r\n]\r\n',
        );
        expect(pushed('a = [\n  1,\n  2]\n', ['a'], int(3))).toBe('a = [\n  1,\n  2,\n  3]\n');
        expect(pushed('a = [\n    1\n]\n', ['a'], int(3))).toBe('a = [\n    1,\n    3\n]\n');
        expect(pushed('a = [\n  1 ]\n', ['a'], int(3))).toBe('a = [\n  1,\n  3 ]\n');
        expect(pushed('a = [\r\n  1 # one\r\n]\r\n', ['a'], int(3))).toBe(
            'a = [\r\n  1, # one\r\n  3\r\n]\r\n',
        );
        expect(pushed('a = [\n\t1,\t# one\n]\n', ['a'], int(3))).toBe(
            'a = [\n\t1,\t# one\n\t3,\n]\n',
        );
        expect(pushed('a = [\n  1,  # one\n]\n', ['a'], int(3))).toBe(
            'a = [\n  1,  # one\n  3,\n]\n',
        );
        expect(pushed('a = [\n  1, \n]\n', ['a'], int(3))).toBe('a = [\n  1, \n  3,\n]\n');
        expect(pushed('a = [{ x = 1 }]\n', ['a'], table(['x', int(2)]))).toBe(
            'a = [{ x = 1 }, { x = 2 }]\n',
        );
        expect(pushed('', ['a'], int(1))).toBe('a = [1]\n');
        expect(pushed('a = [[1]]\n', ['a', '0'], txt('x'))).toBe('a = [[1, "x"]]\n');
    });

    test('is taken by an array alone', () => {
        const one = int(1);
        expect(
            refusal('a = 1\n', (file) => {
                file.push(['a'], one);
            }),
        ).toEqual(['mismatch', 0, ['a', '0']]);
        expect(
            refusal('[t]\n', (file) => {
                file.push(['t'], one);
            }),
        ).toEqual(['mismatch', 1, ['t', '0']]);
        expect(
            refusal('[[p]]\n', (file) => {
                file.push(['p'], one);
            }),
        ).toEqual(['mismatch', 2, ['p', '1']]);
        expect(
            refusal('a = 1\n', (file) => {
                file.push([], one);
            }),
        ).toEqual(['no_path', 0, []]);
        expect(
            refusal('a = 1\n', (file) => {
                file.push(['a', 'b'], one);
            }),
        ).toEqual(['mismatch', 0, ['a', 'b']]);
    });
});

describe('a TOML table cleared', () => {
    test('keeps its header', () => {
        expect(
            cleared('[t] # keep\n# about x\nx = 1\ny.z = 2\n[t.u]\nk = 1\n\n[v]\nw = 1\n', ['t']),
        ).toBe('[t] # keep\n# about x\n\n[v]\nw = 1\n');
        expect(cleared('t = { a = 1, b.c = 2 } # c\n', ['t'])).toBe('t = {} # c\n');
        expect(cleared('[[p]]\nn = 1\n[[p]]\nn = 2\n', ['p', '0'])).toBe('[[p]]\n[[p]]\nn = 2\n');
        expect(cleared('a = 1\n# c\n[t]\nx = 1\n', [])).toBe('# c\n');
        expect(cleared('[t]\n', ['t'])).toBe('[t]\n');
        expect(cleared('a.b = 1\nc = 2\n', ['a'])).toBe('c = 2\n\n[a]\n');
        expect(cleared('[a.b]\nx = 1\n', ['a'])).toBe('[a]\n');
        expect(cleared('t = { a.b = 1, c = 2 }\n', ['t', 'a'])).toBe('t = { c = 2, a = {} }\n');
    });

    test('is filled again in its place', () => {
        const file = Toml.read('[package] # ours\nname = "a"\nversion = "1"\n\n[deps]\nx = 1\n');
        file.clear(['package']);
        file.insert(['package'], 'name', txt('b'));
        file.insert(['package'], 'meta', table(['k', int(1)]));
        expect(file.text).toBe(
            '[package] # ours\nname = "b"\n\n[package.meta]\nk = 1\n\n[deps]\nx = 1\n',
        );
    });

    test('is a table alone', () => {
        expect(
            refusal('a = 1\n', (file) => {
                file.clear(['a']);
            }),
        ).toEqual(['mismatch', 0, ['a']]);
        expect(
            refusal('[[p]]\n', (file) => {
                file.clear(['p']);
            }),
        ).toEqual(['mismatch', 2, ['p']]);
        expect(
            refusal('a = 1\n', (file) => {
                file.clear(['b']);
            }),
        ).toEqual(['no_path', 0, ['b']]);
    });
});

describe('a TOML table that holds a key twice', () => {
    test('is refused, about that key', () => {
        const twice = table(['a', int(1)], ['a', int(2)]);
        const deep = table(['s', list(table(), table(['k', int(1)], ['k', int(1)]))]);
        expect(
            refusal('x = 1\n', (file) => {
                file.put(['t'], twice);
            }),
        ).toEqual(['duplicate_key', 0, ['t', 'a']]);
        expect(
            refusal('x = 1\n[t]\n', (file) => {
                file.set(['t'], deep);
            }),
        ).toEqual(['duplicate_key', 7, ['t', 's', '1', 'k']]);
        expect(
            refusal('x = 1\n', (file) => {
                file.set(['x'], twice);
            }),
        ).toEqual(['duplicate_key', 0, ['x', 'a']]);
        expect(
            refusal('[t]\n', (file) => {
                file.insert(['t'], 'u', twice);
            }),
        ).toEqual(['duplicate_key', 1, ['t', 'u', 'a']]);
        expect(
            refusal('[t]\nk = 1\n', (file) => {
                file.insertAt(['t'], 0, 'u', twice);
            }),
        ).toEqual(['duplicate_key', 1, ['t', 'u', 'a']]);
        expect(
            refusal('[[p]]\n', (file) => {
                file.push(['p'], twice);
            }),
        ).toEqual(['duplicate_key', 2, ['p', '1', 'a']]);
        expect(
            refusal('[t]\nk = 1\n', (file) => {
                file.insert(['t'], 'k', twice);
            }),
        ).toEqual(['key_exists', 4, ['t', 'k']]);
    });
});

describe('a TOML value', () => {
    test('a table is written in braces in one line', () => {
        expect(table().written('basic')).toBe('{}');
        const nested = table(
            ['a b', int(1)],
            ['t', table(['x', list(table())])],
            ['s', txt("it's")],
            ['p', txt('plain')],
        );
        expect(nested.written('literal')).toBe(
            '{ "a b" = 1, t = { x = [{}] }, s = "it\'s", p = "plain" }',
        );
    });

    test('a table or a list of tables is written as sections', () => {
        const value = table(
            ['sub', table(['k', yes])],
            ['x', int(1)],
            ['items', list(table(['i', int(1)]), table())],
        );
        expect(value.sections(['a', 'b c'], '\r\n')).toBe(
            '[a."b c"]\r\nx = 1\r\n\r\n[a."b c".sub]\r\nk = true\r\n\r\n' +
                '[[a."b c".items]]\r\ni = 1\r\n\r\n[[a."b c".items]]\r\n',
        );
        for (const [held, sectioned] of [
            [table(), true],
            [list(table()), true],
            [list(), false],
            [list(table(), int(1)), false],
            [int(1), false],
        ] as const) {
            expect(held.sectioned()).toBe(sectioned);
            if (!sectioned) {
                expect(held.sections(['a'], '\n')).toBe('');
            }
        }
    });

    test('are written only until they pass the bytes', () => {
        // A table's own tables stop once what is written is longer than `most`: as long as it, the
        // next is written still.
        const tables = table(['b', table()], ['c', table()]);
        expect(tables.sections(['a'], '\n', 4)).toBe('[a]\n\n[a.b]\n');
        expect(tables.sections(['a'], '\n', 11)).toBe('[a]\n\n[a.b]\n\n[a.c]\n');
        // A list of tables stops so between its items.
        const items = list(table(), table(), table());
        expect(items.sections(['a'], '\n', 0)).toBe('[[a]]\n');
        expect(items.sections(['a'], '\n', 6)).toBe('[[a]]\n\n[[a]]\n');
        // What a table within them writes counts towards the bytes as theirs does.
        const within = table(['b', table(['c', table()], ['d', table()])]);
        expect(within.sections(['a'], '\n', 19)).toBe('[a]\n\n[a.b]\n\n[a.b.c]\n');
        expect(within.sections(['a'], '\n', 20)).toBe('[a]\n\n[a.b]\n\n[a.b.c]\n\n[a.b.d]\n');
        const held = list(table(['c', table()]), table(['c', table()]));
        expect(held.sections(['a'], '\n', 5)).toBe('[[a]]\n');
        expect(held.sections(['a'], '\n', 6)).toBe('[[a]]\n\n[a.c]\n');
    });

    test('a key held twice is named by its path within the value', () => {
        const one = int(1);
        expect(table(['a', one], ['b', one]).repeated()).toBeUndefined();
        expect(one.repeated()).toBeUndefined();
        expect(table(['a', one], ['b', one], ['a', one]).repeated()).toEqual(['a']);
        expect(list(table(), table(['t', table(['k', one], ['k', one])])).repeated()).toEqual([
            '1',
            't',
            'k',
        ]);
    });

    test('tables are equal by their keys in order', () => {
        const ab = table(['a', int(1)], ['b', int(2)]);
        expect(ab.equals(table(['a', int(1)], ['b', int(2)]))).toBe(true);
        expect(ab.equals(table(['b', int(2)], ['a', int(1)]))).toBe(false);
        expect(ab.equals(table(['a', int(1)], ['b', int(3)]))).toBe(false);
        expect(ab.equals(table(['a', int(1)]))).toBe(false);
        expect(table(['a', int(1)]).equals(ab)).toBe(false);
        expect(ab.equals(list())).toBe(false);
        expect(table().equals(list())).toBe(false);
        expect(ab.entries().map(([key]) => key)).toEqual(['a', 'b']);
        expect(int(1).entries()).toEqual([]);
    });
});

test("a consumer's edits keep every other character", () => {
    const file = Toml.read(
        '# The app\'s settings.\ntitle = "app"  # shown\n\n' +
            '[server]\n  host = "0.0.0.0"\n  limits.body = 10   # KiB\n\n' +
            '[[route]]\npath = "/"\n\n[[route]]\npath = "/api"\nauth = { user = "u" }\n',
    );
    file.set(['server', 'host'], txt('127.0.0.1'));
    file.put(['server', 'limits', 'header'], int(8));
    file.remove(['title']);
    file.put(['route', '1', 'auth', 'pass'], txt('p'));
    file.push(['route'], table(['path', txt('/health')]));
    file.set(['route', '0'], table(['path', txt('/home')]));
    expect(file.text).toBe(
        "# The app's settings.\n\n" +
            '[server]\n  host = "127.0.0.1"\n  limits.body = 10   # KiB\n  limits.header = 8\n\n' +
            '[[route]]\npath = "/home"\n\n[[route]]\npath = "/api"\n' +
            'auth = { user = "u", pass = "p" }\n\n[[route]]\npath = "/health"\n',
    );
});

test('a header through an array of many tables goes on in its last item alone', () => {
    // More items than the engine takes as the arguments of one call, each a header goes through.
    const count = 150_000;
    const text = '[[a]]\n[a.b]\n'.repeat(count);
    const file = Toml.read(text, new Limits().bytes(text.length).lines(2 * count + 1));
    expect(
        file
            .get(['a'])
            ?.equals(TomlValue.list(Array.from({ length: count }, () => table(['b', table()])))),
    ).toBe(true);
});
