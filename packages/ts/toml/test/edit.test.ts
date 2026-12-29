// A TOML file edited in place, as the Rust crate's `Toml` edits one: each case here is one of the
// crate's own tests, with the text a TOML reader reads back as exactly that change.
import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { read } from '../src/document.ts';
import { Limits, MOST_DEPTH, Toml, TomlError, Value as TomlValue } from '../src/index.ts';

import { refusal as edited, thrown } from './edits.ts';

const int = (value: number): TomlValue => TomlValue.integer(BigInt(value));
const txt = (value: string): TomlValue => TomlValue.text(value);

/**
 * `text` with `value` put at `path`, which reads back as `value`. Where `text` has a value at
 * `path`, setting it there makes the same text, and otherwise is refused.
 */
function setIn(text: string, path: readonly string[], value: TomlValue): string {
    const file = Toml.read(text);
    file.put(path, value);
    expect(file.get(path)?.equals(value)).toBe(true);
    expect(file.original).toBe(text);
    const set = Toml.read(text);
    try {
        set.set(path, value);
        expect(set.text).toBe(file.text);
    } catch (error) {
        expect(error instanceof TomlError && error.kind).toBe('no_path');
        expect(set.text).toBe(text);
    }
    return file.text;
}

/** `text` with `path` taken out. */
function removed(text: string, path: readonly string[]): string {
    const file = Toml.read(text);
    file.remove(path);
    return file.text;
}

/** What `run` refuses `file` for: its kind, its byte and its path, the file left as it was. */
function refusedOf(file: Toml, run: (file: Toml) => void): unknown[] {
    const before = file.text;
    const error = thrown(() => {
        run(file);
    });
    expect(file.text).toBe(before);
    return [error.kind, error.at, error.path];
}

/** The refusal of `text`: its kind, the byte it is at, and its path, dotted. */
function refusal(text: string): [string, number | undefined, string | undefined] {
    const error = thrown(() => Toml.read(text));
    return [error.kind, error.at, error.path?.join('.')];
}

describe('a TOML value', () => {
    test('holds what it was made of, and shows none of it', () => {
        const value = TomlValue.list([txt('secret'), int(-7), TomlValue.bool(false)]);
        expect(value.kind).toBe('list');
        expect(value.items().map((item) => item.kind)).toEqual(['text', 'integer', 'bool']);
        expect(value.items().map((item) => item.said())).toEqual(['secret', undefined, undefined]);
        expect(value.items().map((item) => item.number())).toEqual([undefined, -7n, undefined]);
        expect(value.items().map((item) => item.flag())).toEqual([undefined, undefined, false]);
        expect(txt('x').items()).toEqual([]);
        expect(inspect(value)).not.toContain('secret');
        expect(JSON.stringify(value)).not.toContain('secret');
    });

    test('is an integer within 64 bits', () => {
        expect(TomlValue.integer(-(2n ** 63n)).number()).toBe(-(2n ** 63n));
        expect(TomlValue.integer(2n ** 63n - 1n).number()).toBe(2n ** 63n - 1n);
        expect(() => TomlValue.integer(2n ** 63n)).toThrow(RangeError);
        expect(() => TomlValue.integer(-(2n ** 63n) - 1n)).toThrow(RangeError);
    });

    test('equals one of the same kind that holds the same', () => {
        const list = (...items: TomlValue[]): TomlValue => TomlValue.list(items);
        expect(list(int(1), txt('a')).equals(list(int(1), txt('a')))).toBe(true);
        expect(list(int(1)).equals(list(int(1), int(1)))).toBe(false);
        expect(list(int(1), int(2)).equals(list(int(1)))).toBe(false);
        expect(list(int(1)).equals(list(int(2)))).toBe(false);
        expect(int(1).equals(txt('1'))).toBe(false);
        expect(TomlValue.bool(true).equals(TomlValue.bool(false))).toBe(false);
        expect(list().equals(list())).toBe(true);
    });

    test('is written so that a TOML reader reads back exactly it', () => {
        const written = (value: TomlValue): string => setIn('a = 1\n', ['a'], value);
        expect(written(txt('tab\tline\nbell\u0007del\u007Fquote"back\\\b\f\r\u001F'))).toBe(
            'a = "tab\\tline\\nbell\\u0007del\\u007Fquote\\"back\\\\\\b\\f\\r\\u001F"\n',
        );
        expect(written(TomlValue.list([int(1), txt('x'), TomlValue.list([])]))).toBe(
            'a = [1, "x", []]\n',
        );
        expect(written(TomlValue.integer(-9_223_372_036_854_775_807n))).toBe(
            'a = -9223372036854775807\n',
        );
        expect(written(TomlValue.bool(true))).toBe('a = true\n');
        // A text over single quotes keeps them where nothing in it needs a double quote.
        expect(setIn("p = 'C:\\old'\n", ['p'], txt('D:\\new'))).toBe("p = 'D:\\new'\n");
        expect(setIn("p = 'old'\n", ['p'], txt("it's"))).toBe('p = "it\'s"\n');
        expect(setIn("p = 'old'\n", ['p'], txt('a\tb'))).toBe("p = 'a\tb'\n");
        expect(setIn("p = 'old'\n", ['p'], txt('a\nb'))).toBe('p = "a\\nb"\n');
        expect(setIn("p = '''old'''\n", ['p'], txt('new'))).toBe('p = "new"\n');
        expect(setIn("p = ['a']\n", ['p'], TomlValue.list([txt('b')]))).toBe('p = ["b"]\n');
    });

    test('is a key bare where every character of it may be, and quoted otherwise', () => {
        expect(setIn('', ['A-z_09'], int(1))).toBe('A-z_09 = 1\n');
        for (const [key, written] of [
            ['a b', '"a b"'],
            ['a.b', '"a.b"'],
            ['', '""'],
            ['é', '"é"'],
            ['a"', '"a\\""'],
        ] as const) {
            expect(setIn('', [key], int(1))).toBe(`${written} = 1\n`);
        }
    });
});

describe('a TOML file', () => {
    const file = Toml.read(
        '\uFEFF# settings\nname = "a\\tb" # note\nlit = \'C:\\p\'\n' +
            'ml = """\nab\\\n   cd\\\\\n"""\nmll = \'\'\'\r\nraw\\n\'\'\'\nn = 0x1F\nb = false\n' +
            'f = 1.5\nd = 1979-05-27 07:32:00Z\nlist = [1, [true], "x",]\nmixed = [1, 2.5]\n' +
            "[t]\ninline = { a = -1, b.c = 'x' }\n[[aot]]\nk = 1_000\n[[aot]]\nk = 2\n",
    );

    test('reads each value as it says', () => {
        const said = (...path: string[]): unknown => {
            const value = file.get(path);
            return value?.said() ?? value?.number() ?? value?.flag() ?? value?.kind;
        };
        expect(said('name')).toBe('a\tb');
        expect(said('lit')).toBe('C:\\p');
        expect(said('ml')).toBe('abcd\\\n');
        expect(said('mll')).toBe('raw\\n');
        expect(said('n')).toBe(31n);
        expect(said('b')).toBe(false);
        expect(said('list')).toBe('list');
        expect(said('list', '1', '0')).toBe(true);
        expect(said('list', '2')).toBe('x');
        expect(said('mixed', '0')).toBe(1n);
        expect(said('t', 'inline', 'a')).toBe(-1n);
        expect(said('t', 'inline', 'b', 'c')).toBe('x');
        expect(said('aot', '0', 'k')).toBe(1000n);
        expect(said('aot', '1', 'k')).toBe(2n);
        // A table is its keys, and an array of tables a list of its tables.
        const inline = TomlValue.table([
            ['a', int(-1)],
            ['b', TomlValue.table([['c', txt('x')]])],
        ]);
        expect(file.get(['t'])?.equals(TomlValue.table([['inline', inline]]))).toBe(true);
        expect(file.get(['t', 'inline'])?.equals(inline)).toBe(true);
        const item = (k: number): TomlValue => TomlValue.table([['k', int(k)]]);
        expect(file.get(['aot'])?.equals(TomlValue.list([item(1000), item(2)]))).toBe(true);
        expect(file.get(['aot', '0'])?.equals(item(1000))).toBe(true);
        // The file's own table holds a float, and what names nothing holds no value.
        for (const nothing of [
            ['f'],
            ['d'],
            ['mixed'],
            ['aot', '2', 'k'],
            ['aot', '01', 'k'],
            ['aot', 'x'],
            ['name', 'a'],
            ['list', '3'],
            ['missing'],
            [],
            [''],
        ]) {
            expect(file.get(nothing)).toBeUndefined();
        }
    });

    test('lists every setting that is no table and no item, in the order it is set', () => {
        expect(
            file.settings().map(([path, value]) => `${path.join('.')}=${value !== undefined}`),
        ).toEqual([
            'name=true',
            'lit=true',
            'ml=true',
            'mll=true',
            'n=true',
            'b=true',
            'f=false',
            'd=false',
            'list=true',
            'mixed=false',
            't.inline.a=true',
            't.inline.b.c=true',
            'aot.0.k=true',
            'aot.1.k=true',
        ]);
    });

    test('keeps what it holds out of an inspection', () => {
        expect(inspect(Toml.read('token = "secret"\n'))).not.toContain('secret');
    });

    test('reads each kind of string as a TOML reader does', () => {
        const said = (text: string): string | undefined => Toml.read(text).get(['a'])?.said();
        expect(said("a = ''")).toBe('');
        expect(said('a = """\r\nx"""')).toBe('x');
        expect(said('a = """\n\nx"""')).toBe('\nx');
        expect(said('a = """x"""""')).toBe('x""');
        expect(said("a = '''\nx'''''")).toBe("x''");
        expect(said('a = """x"y""z"""')).toBe('x"y""z');
        expect(said("a = '''x'y''z'''")).toBe("x'y''z");
        expect(said('a = """x \\  \n\n  \t y"""')).toBe('x y');
        expect(said('a = """x\\\r\n y"""')).toBe('xy');
        expect(said('a = """x\\\\\ny"""')).toBe('x\\\ny');
        expect(said('a = """\\tx\\\\"""')).toBe('\tx\\');
        expect(said('a = "\\b\\t\\n\\f\\r\\e\\"\\\\\\x41\\u00e9\\U0001F600"')).toBe(
            '\b\t\n\f\r\u001B"\\Aé😀',
        );
    });

    test('reads a bare value as a boolean or an integer, and a word a number starts as as none', () => {
        const value = (text: string): unknown => Toml.read(text).get(['a'])?.number();
        expect(Toml.read('a = true').get(['a'])?.flag()).toBe(true);
        expect(Toml.read('a = false # no').get(['a'])?.flag()).toBe(false);
        for (const [text, number] of [
            ['a = 1_000', 1000n],
            ['a = +7', 7n],
            ['a = -0', 0n],
            ['a = 0xdead_BEEF', 0xdeadbeefn],
            ['a = 0o17', 15n],
            ['a = 0b101', 5n],
            ['a = 9223372036854775807', 2n ** 63n - 1n],
            ['a = -9223372036854775808', -(2n ** 63n)],
        ] as const) {
            expect(value(text)).toBe(number);
        }
        for (const text of [
            'a = 9223372036854775808',
            'a = 01',
            'a = 0_1',
            'a = 1__0',
            'a = 1_',
            'a = -0x1',
            'a = 0x',
            'a = 0b2',
            'a = 0o8',
            'a = +',
            'a = 1.5',
            'a = 1e5',
            'a = inf',
            'a = nan',
            'a = 1979-05-27 07:32:00',
            'a = 07:32:00',
        ]) {
            expect(Toml.read(text).get(['a'])).toBeUndefined();
        }
    });
});

describe('a TOML file read', () => {
    test('reads an array over lines that end in CR LF', () => {
        const file = Toml.read('a = [\r\n  1,\r\n  2,\r\n]\r\n');
        expect(file.get(['a', '1'])?.number()).toBe(2n);
    });

    test('throws back what reading a text that is no string throws', () => {
        // A caller in JavaScript may hand over anything.
        expect(() => Toml.read(42 as unknown as string)).toThrow(TypeError);
        // One whose lines are counted, and that fails as the reader asks it, fails as it does.
        const failure = new RangeError('no');
        const odd = Object.assign(new String('a = 1\n'), {
            startsWith: () => {
                throw failure;
            },
        });
        expect(() => Toml.read(odd as unknown as string)).toThrow(failure);
    });

    test('names a node and a table only where the reader made one', () => {
        // The file's own table, and `a`, a value.
        const document = read('a = 1\n');
        expect(document.tableAt(0).keys.get('a')).toBe(1);
        expect(() => document.node(2)).toThrow(RangeError);
        expect(() => document.tableAt(1)).toThrow(RangeError);
        expect(document.parentOf(1)).toBe(0);
        expect(() => document.parentOf(0)).toThrow(
            new RangeError("the TOML file's own table is in none"),
        );
    });
});

describe('a TOML file a reader refuses', () => {
    test('is refused where it stops, about the setting there', () => {
        for (const [text, kind, at, path] of [
            ['a\n', 'toml', 1, 'a'],
            ['a = \n', 'toml', 4, 'a'],
            ['= 1\n', 'toml', 0, undefined],
            ['é = 1\n', 'toml', 0, 'é'],
            ['a = _1', 'toml', 4, 'a'],
            ['a = 1 b = 2\n', 'toml', 6, 'a'],
            ['a = 1\rb = 2\n', 'toml', 5, 'a'],
            ['a = 1\r b = 2\n', 'toml', 5, 'a'],
            ['a = 1 #\r', 'toml', 7, 'a'],
            ['# a\rb\n', 'toml', 3, undefined],
            ['# \u0000', 'toml', 2, undefined],
            ['a = [ # \u0001\n 1 ]', 'toml', 8, 'a'],
            ['a = 1 # \u007F\n', 'toml', 8, 'a'],
            ['a = 1 # x\u007F\r\n', 'toml', 9, 'a'],
            ['a = hello\n', 'toml', 4, 'a'],
            ['a = true1', 'toml', 4, 'a'],
            ['a = 1979-05-27 x', 'toml', 15, 'a'],
            ['a = 12:00 07:00', 'toml', 10, 'a'],
            ['a = ,', 'toml', 4, 'a'],
            ['a = "open\n', 'toml', 9, 'a'],
            ['a = "x\ny"', 'toml', 6, 'a'],
            ["a = 'open\n", 'toml', 9, 'a'],
            ['a = """open\n', 'toml', 12, 'a'],
            ["a = '''open", 'toml', 11, 'a'],
            ["a = '''x\ry'''", 'toml', 8, 'a'],
            ['a = """x\ry"""', 'toml', 8, 'a'],
            ['a = """x""""""', 'toml', 13, 'a'],
            ["a = '''x''''''", 'toml', 13, 'a'],
            ['a = """x\u0001"""', 'toml', 8, 'a'],
            ["a = '\u0000'", 'toml', 5, 'a'],
            ['a = "\\q"\n', 'toml', 5, 'a'],
            ['a = "\\', 'toml', 5, 'a'],
            ['a = "\\uD800"\n', 'toml', 5, 'a'],
            ['a = "\\uDFFF"\n', 'toml', 5, 'a'],
            ['a = "\\U00110000"', 'toml', 5, 'a'],
            ['a = "\\x4"\n', 'toml', 5, 'a'],
            ['a = "\\x4G"\n', 'toml', 5, 'a'],
            ['a = "\\x+1"\n', 'toml', 5, 'a'],
            ['a = "\\u12', 'toml', 5, 'a'],
            ['a = "\\q1"', 'toml', 5, 'a'],
            ['a = """\\ x"""\n', 'toml', 7, 'a'],
            ['a = """x\\\n\r y"""\n', 'toml', 10, 'a'],
            ['a = "\u0001"\n', 'toml', 5, 'a'],
            ['a = [1 2]\n', 'toml', 7, 'a.0'],
            ['a = [1,,2]\n', 'toml', 7, 'a'],
            ['a = [,]', 'toml', 5, 'a'],
            ['a = [1}', 'toml', 6, 'a.1'],
            ['a = { b = 1 c = 2 }\n', 'toml', 12, 'a.b'],
            ['a = { b }\n', 'toml', 8, 'a'],
            ['a = {,}', 'toml', 5, 'a'],
            ['a = {b = 1]', 'toml', 10, 'a'],
            ['a = [\n', 'toml', 6, 'a'],
            ['[a\n', 'toml', 2, 'a'],
            ['[a]]', 'toml', 3, 'a'],
            ['[[a]\n', 'toml', 4, 'a.0'],
            ['[[a] ]', 'toml', 4, 'a.0'],
            ['[]\n', 'toml', 1, undefined],
            ['[.a]', 'toml', 1, undefined],
            ['[a b]', 'toml', 3, 'a'],
            ['["""a"""]', 'toml', 3, 'a'],
            ['[a] b\n', 'toml', 4, 'a'],
            ['a. = 1\n', 'toml', 3, 'a'],
            ['a.b c = 1', 'toml', 4, 'a.b'],
            ['"a\nb" = 1\n', 'toml', 2, 'a'],
            ['a = 1\n\uFEFFb = 1\n', 'toml', 6, '\uFEFFb'],
            ['a = 1\na = 2\n', 'duplicate_key', 6, 'a'],
            ["a = 'é'\nb = 1\nb = 2\n", 'duplicate_key', 15, 'b'],
            ['[a]\n[a]\n', 'duplicate_key', 5, 'a'],
            ['a = 1\n[a]\n', 'duplicate_key', 7, 'a'],
            ['a = 1\n[a.b]\n', 'duplicate_key', 7, 'a'],
            ['a = {}\n[a.b]\n', 'duplicate_key', 8, 'a'],
            ['a = {}\na.b = 1\n', 'duplicate_key', 7, 'a'],
            ['a = []\n[[a]]\n', 'duplicate_key', 9, 'a.0'],
            ['[a]\n[[a]]\n', 'duplicate_key', 6, 'a.0'],
            ['[[a]]\n[a]\n', 'duplicate_key', 7, 'a.0'],
            ['[a.b]\n[[a]]\n', 'duplicate_key', 8, 'a.0'],
            ['a.b = 1\n[a]\n', 'duplicate_key', 9, 'a'],
            ['[f]\na.b = 1\n[f.a]\n', 'duplicate_key', 15, 'f.a'],
            ['[a.b]\n[a]\nb.c = 1\n', 'duplicate_key', 10, 'a.b'],
            ['[[a.b]]\n[a]\nb.c = 1\n', 'duplicate_key', 12, 'a.b'],
            ['[a.b.c]\nz = 9\n[a]\nb.c.t = 1\n', 'duplicate_key', 20, 'a.b.c'],
            ['[a.b.c]\n[a]\nb.d = 1\n[a.b]\n', 'duplicate_key', 23, 'a.b'],
            ['[a.b.c]\n[a]\nb.d = 1\nb.c.x = 1\n', 'duplicate_key', 22, 'a.b.c'],
            ['[a.b.c]\n[a]\nb = {}\n', 'duplicate_key', 12, 'a.b'],
            ['[a]\nb.c = 1\n[[a.b]]\n', 'duplicate_key', 16, 'a.b.0'],
            ['a.b.c = 1\n[a.b]\n', 'duplicate_key', 13, 'a.b'],
            ['[a]\n[a.b]\n[a]\n', 'duplicate_key', 11, 'a'],
            ['a = {b = 1}\n[a.c]\n', 'duplicate_key', 13, 'a'],
            ['a = { b = 1, b = 2 }\n', 'duplicate_key', 13, 'a.b'],
            ['a.b = 1\na.b.c = 2\n', 'duplicate_key', 10, 'a.b'],
        ] as const) {
            expect([text, ...refusal(text)]).toEqual([text, kind, at, path]);
            expect(thrown(() => Toml.read(text)).fix).toBeTypeOf('string');
        }
    });

    test('is what TOML refuses, and no more', () => {
        for (const text of [
            '[a.b.c]\n[a]\nb.d = 1\n',
            '[a.b.c]\n[a]\nb.d = 1\n[a.b.e]\n',
            '[a.b.c]\n[a]\nb.d = 1\n[[a.b.f]]\n',
            '[a.b.c]\n[x]\n[a]\nb.d = 1\n',
            '[[a.b.c]]\n[a]\nb.d = 1\n',
            'a.b.c = 1\n[a.b.d]\n',
            '[a]\nb.c = 1\n[a.b.d]\n',
            '[ a . "b.c" . \'d\' ]\n[[ e ]] # x\n"" = 1\n',
            't = {\n a = 1 # one\n}\n',
            't = { a = 1, }\n',
            'a = [1,]\n',
            's = "\\e\\x41"\n',
            'a = """\\  \r\n x"""\n',
            'a = """x\\\n\r\n y"""\n',
            'a = 1 #\r\n',
            '# a\tb\r\n#\n#',
            '\uFEFFa = 1\n',
            'a = 1979-05-27 07:32:00\n',
            'a = 1979-05-27T07:32:00.5+01:00',
            'a = +inf\nb = nan\nc = 0.5e-3',
        ]) {
            expect(() => Toml.read(text)).not.toThrow();
        }
    });

    test('nests arrays and inline tables as deep as the bound and no deeper', () => {
        const nested = (depth: number, open: string, close: string): string =>
            `a = ${open.repeat(depth)}${close.repeat(depth)}\n`;
        let value = Toml.read(nested(MOST_DEPTH, '[', ']')).get(['a']);
        for (let depth = 1; depth < MOST_DEPTH; depth += 1) {
            value = value?.items()[0];
        }
        expect(value?.items()).toEqual([]);
        expect(refusal(nested(MOST_DEPTH + 1, '[', ']')).slice(0, 2)).toEqual([
            'too_deep',
            4 + MOST_DEPTH,
        ]);
        const tables = (depth: number): string =>
            `a = ${'{ b = '.repeat(depth - 1)}{}${' }'.repeat(depth - 1)}\n`;
        expect(() => Toml.read(tables(MOST_DEPTH))).not.toThrow();
        expect(refusal(tables(MOST_DEPTH + 1)).slice(0, 2)).toEqual([
            'too_deep',
            4 + 6 * MOST_DEPTH,
        ]);
    });

    test('has its depth from the Rust crate', () => {
        expect(tables('toml')['DEPTH']).toBe(MOST_DEPTH);
    });

    test('is past the limits before anything is read', () => {
        expect(thrown(() => Toml.read('a = 1\nb = 2\n', new Limits().lines(1))).kind).toBe(
            'too_many_lines',
        );
        expect(thrown(() => Toml.read('a = 1\n', new Limits().bytes(4))).kind).toBe('too_large');
    });
});

describe('a value set in a TOML file', () => {
    test('is written over in place, with every other character as it was', () => {
        expect(setIn('a = 1 # one\nb = 2\n', ['a'], int(5))).toBe('a = 5 # one\nb = 2\n');
        expect(setIn('[t]\n  key   =   "old"  # why\n', ['t', 'key'], txt('new'))).toBe(
            '[t]\n  key   =   "new"  # why\n',
        );
        expect(setIn('a = [\n  1,\n  2,\n] # list\nb = { c = 1 }\n', ['a'], txt('x'))).toBe(
            'a = "x" # list\nb = { c = 1 }\n',
        );
        expect(setIn('b = { c = 1 }\n', ['b'], TomlValue.list([TomlValue.bool(true)]))).toBe(
            'b = [true]\n',
        );
        expect(setIn('a = [1, 2, 3]\n', ['a', '1'], txt('two'))).toBe('a = [1, "two", 3]\n');
        expect(setIn('[[p]]\nn = 1\n[[p]]\nn = 2\n', ['p', '1', 'n'], int(9))).toBe(
            '[[p]]\nn = 1\n[[p]]\nn = 9\n',
        );
        expect(setIn('a = """\nx\ny"""\n', ['a'], txt('z'))).toBe('a = "z"\n');
        expect(setIn("a = 'é' # é\nb = 1\n", ['b'], txt('ü'))).toBe('a = \'é\' # é\nb = "ü"\n');
    });

    test('that says what the new one says is left as it is written', () => {
        for (const [text, value] of [
            ['n = 0x10\n', int(16)],
            ['n = +1_000 # sic\n', int(1000)],
            ["s = 'x'\n", txt('x')],
            ['s = """\nx"""\n', txt('x')],
            ['l = [ 1 ,2 ]\n', TomlValue.list([int(1), int(2)])],
            ['b = true\n', TomlValue.bool(true)],
        ] as const) {
            const file = Toml.read(text);
            file.set([text.charAt(0)], value);
            expect(file.text).toBe(text);
        }
    });

    test('is added after the last line of its table', () => {
        expect(setIn('a = 1\n# about t\n[t]\nx = 1\n', ['b'], int(2))).toBe(
            'a = 1\nb = 2\n# about t\n[t]\nx = 1\n',
        );
        expect(setIn('# head\n[t]\n', ['b'], int(2))).toBe('b = 2\n# head\n[t]\n');
        expect(setIn('', ['b'], int(2))).toBe('b = 2\n');
        expect(setIn('\uFEFF[t]\n', ['b'], int(2))).toBe('\uFEFFb = 2\n[t]\n');
        expect(setIn('[t]\n  x = [\n    1,\n  ]\n\n# u\n[u]\n', ['t', 'y'], int(2))).toBe(
            '[t]\n  x = [\n    1,\n  ]\n  y = 2\n\n# u\n[u]\n',
        );
        expect(setIn('[t]\n\t x = 1\n', ['t', 'y'], int(2))).toBe('[t]\n\t x = 1\n\t y = 2\n');
        expect(setIn('[t]\n\n[u]\n', ['t', 'y'], int(2))).toBe('[t]\ny = 2\n\n[u]\n');
        expect(setIn('[t]\r\nx = 1', ['t', 'y'], int(2))).toBe('[t]\r\nx = 1\r\ny = 2\r\n');
        expect(setIn('[t]', ['t', 'y'], int(2))).toBe('[t]\ny = 2\n');
        expect(setIn('a = 1', ['b'], int(2))).toBe('a = 1\nb = 2\n');
        expect(setIn('[[p]]\nn = 1\n[[p]]\nn = 2\n', ['p', '0', 'm'], int(3))).toBe(
            '[[p]]\nn = 1\nm = 3\n[[p]]\nn = 2\n',
        );
        expect(setIn('[t]\n', ['t', 'a.b c'], int(1))).toBe('[t]\n"a.b c" = 1\n');
    });

    test('within a dotted table is a dotted line after its last', () => {
        expect(setIn('[t]\na.b = 1\n  a.c.d = 2\ne = 3\n', ['t', 'a', 'x'], int(4))).toBe(
            '[t]\na.b = 1\n  a.c.d = 2\n  a.x = 4\ne = 3\n',
        );
        expect(setIn('a.b = 1\n', ['a', 'c', 'd'], int(4))).toBe('a.b = 1\na.c.d = 4\n');
        expect(setIn('[f]\na.b = 1\n[f.a.t]\nx = 1\n', ['f', 'a', 'c'], int(2))).toBe(
            '[f]\na.b = 1\na.c = 2\n[f.a.t]\nx = 1\n',
        );
        expect(setIn('[a.b.c]\n[a]\nb.d = 1\n', ['a', 'b', 'e'], int(2))).toBe(
            '[a.b.c]\n[a]\nb.d = 1\nb.e = 2\n',
        );
    });

    test('within an inline table is an entry after its last', () => {
        expect(setIn('t = { a = 1 } # c\n', ['t', 'b'], int(2))).toBe('t = { a = 1, b = 2 } # c\n');
        expect(setIn('t = {}\n', ['t', 'b', 'c'], int(2))).toBe('t = { b.c = 2 }\n');
        expect(setIn('t = {   }\n', ['t', 'b'], int(2))).toBe('t = { b = 2 }\n');
        expect(setIn('t = { a.b = 1, c = 2 }\n', ['t', 'a', 'd'], int(3))).toBe(
            't = { a.b = 1, c = 2, a.d = 3 }\n',
        );
        expect(setIn('p = [{ x = 1 }, { x = 2 }]\n', ['p', '1', 'y'], txt('z'))).toBe(
            'p = [{ x = 1 }, { x = 2, y = "z" }]\n',
        );
    });

    test('in a table that is missing is under a header of its own', () => {
        expect(setIn('a = 1\n[t]\nx = 1\n# end\n', ['x', 'y', 'z'], int(1))).toBe(
            'a = 1\n[t]\nx = 1\n# end\n\n[x.y]\nz = 1\n',
        );
        expect(setIn('a = 1', ['x', 'y'], int(1))).toBe('a = 1\n\n[x]\ny = 1\n');
        expect(setIn('a = 1\n\n', ['x', 'y'], int(1))).toBe('a = 1\n\n[x]\ny = 1\n');
        expect(setIn('a = 1\r\n\r\n', ['x', 'y'], int(1))).toBe('a = 1\r\n\r\n[x]\r\ny = 1\r\n');
        expect(setIn('a = 1\r\n', ['x', 'y'], int(1))).toBe('a = 1\r\n\r\n[x]\r\ny = 1\r\n');
        expect(setIn('', ['x', 'y'], int(1))).toBe('[x]\ny = 1\n');
        expect(setIn('\uFEFF', ['x', 'y'], int(1))).toBe('\uFEFF[x]\ny = 1\n');
        expect(setIn('[a]\nx = 1\n[a.b]\ny = 2\n\n[c]\nz = 3\n', ['a', 'd', 'e'], int(4))).toBe(
            '[a]\nx = 1\n[a.b]\ny = 2\n\n[a.d]\ne = 4\n\n[c]\nz = 3\n',
        );
        expect(
            setIn('[[p]]\nn = 1\n[p.s]\nq = 1\n\n[[p]]\nn = 2\n', ['p', '0', 't', 'u'], int(5)),
        ).toBe('[[p]]\nn = 1\n[p.s]\nq = 1\n\n[p.t]\nu = 5\n\n[[p]]\nn = 2\n');
        expect(setIn('[a.b]\nx = 1\n\n[c]\n', ['a', 'y'], int(2))).toBe(
            '[a.b]\nx = 1\n\n[a]\ny = 2\n\n[c]\n',
        );
        expect(setIn('[a.b.c]\n', ['a', 'd', 'e'], txt('f'))).toBe('[a.b.c]\n\n[a.d]\ne = "f"\n');
        // A section of another table before the table's own is passed over.
        expect(setIn('[x]\nk = 1\n\n[a.b]\nc = 1\n', ['a', 'd', 'e'], int(1))).toBe(
            '[x]\nk = 1\n\n[a.b]\nc = 1\n\n[a.d]\ne = 1\n',
        );
        expect(setIn('', ['a b', 'c.d', 'e'], TomlValue.bool(true))).toBe(
            '["a b"."c.d"]\ne = true\n',
        );
    });

    test('at a path that names no value is refused where it stops, by every edit alike', () => {
        const refused = (text: string, path: readonly string[]): unknown[] => {
            const edits: ((file: Toml) => void)[] = [
                (file) => {
                    file.set(path, int(1));
                },
                (file) => {
                    file.put(path, int(1));
                },
                (file) => {
                    file.remove(path);
                },
                (file) => {
                    file.rename(path, 'renamed');
                },
            ];
            const said = edits.map((edit) => refusedOf(Toml.read(text), edit));
            for (const each of said) {
                expect(each).toEqual(said[0]);
            }
            return said[0] ?? [];
        };
        expect(refused('', [])).toEqual(['no_path', 0, undefined]);
        expect(refused('\uFEFFa = 1\n', [])).toEqual(['no_path', 3, undefined]);
        expect(refused('a = [1]\n', ['a', '1'])).toEqual(['no_path', 0, ['a', '1']]);
        expect(refused('[[p]]\n', ['p', '1', 'x'])).toEqual(['no_path', 2, ['p', '1', 'x']]);
        expect(refused('x = 1\na = 1\n', ['a', 'b'])).toEqual(['mismatch', 6, ['a', 'b']]);
        expect(refused("x = 'é'\na = 1\n", ['a', 'b'])).toEqual(['mismatch', 9, ['a', 'b']]);
        expect(refused('a = [1]\n', ['a', 'b'])).toEqual(['mismatch', 0, ['a', 'b']]);
        expect(refused('a = [1]\n', ['a', '01'])).toEqual(['mismatch', 0, ['a', '01']]);
        expect(refused('"" = 1\n', ['', ''])).toEqual(['mismatch', 0, ['', '']]);
    });

    test('is set only where the file has one', () => {
        const missing = (text: string, path: readonly string[]): unknown[] =>
            refusedOf(Toml.read(text), (file) => {
                file.set(path, int(1));
            });
        expect(missing('a = 1\n', ['b'])).toEqual(['no_path', 0, ['b']]);
        expect(missing('\n[t]\n', ['t', 'x', 'y'])).toEqual(['no_path', 2, ['t', 'x', 'y']]);
        expect(missing('t = {}\n', ['t', 'x'])).toEqual(['no_path', 0, ['t', 'x']]);
    });

    test('is no item of an array of tables, which only a table can be', () => {
        for (const edit of [
            (file: Toml) => {
                file.set(['p', '0'], int(1));
            },
            (file: Toml) => {
                file.put(['p', '0'], int(1));
            },
        ]) {
            expect(refusedOf(Toml.read('[[p]]\n'), edit)).toEqual(['mismatch', 2, ['p', '0']]);
        }
    });

    test('over a table takes the table out and adds its key', () => {
        expect(setIn('[t]\nx = 1\n', ['t'], int(1))).toBe('t = 1\n');
        expect(setIn('a = 0\n\n[t]\nx = 1\n[t.u]\n[v]\n', ['t'], int(1))).toBe(
            'a = 0\nt = 1\n\n[v]\n',
        );
        expect(setIn('a.b = 1\nc = 2\n', ['a'], txt('x'))).toBe('c = 2\na = "x"\n');
        expect(setIn('[a.b]\n', ['a'], TomlValue.bool(true))).toBe('a = true\n');
        expect(setIn('[[p]]\nn = 1\n[[p]]\n', ['p'], TomlValue.list([]))).toBe('p = []\n');
        expect(setIn('[s]\n[s.t]\nx = 1\n', ['s', 't'], int(2))).toBe('[s]\nt = 2\n');
        expect(setIn('t = { a = 1 } # c\n', ['t'], int(2))).toBe('t = 2 # c\n');
    });

    test('past the limits is refused in the text it would make', () => {
        const file = Toml.read('a = 1\n', new Limits().bytes(8));
        expect(
            [
                thrown(() => {
                    file.set(['a'], int(1234));
                }),
            ].map((error) => [error.kind, error.at]),
        ).toEqual([['too_large', 8]]);
        expect(
            thrown(() => {
                file.put(['b'], int(1));
            }).kind,
        ).toBe('too_large');
        expect(file.text).toBe('a = 1\n');
        const lines = Toml.read('a = 1\n', new Limits().lines(1));
        const error = thrown(() => {
            lines.put(['b'], int(1));
        });
        expect([error.kind, error.line]).toEqual(['too_many_lines', 2]);
    });

    test('under the empty key is set like any other', () => {
        const file = Toml.read('"" = 1\n[t]\n');
        expect(file.get([''])?.number()).toBe(1n);
        file.insert(['t'], '', TomlValue.bool(true));
        file.put(['u', '', 'v'], int(3));
        expect(file.text).toBe('"" = 1\n[t]\n"" = true\n\n[u.""]\nv = 3\n');
        file.remove(['']);
        expect(file.text).toBe('[t]\n"" = true\n\n[u.""]\nv = 3\n');
    });
});

describe('a value taken out of a TOML file', () => {
    test('takes its lines', () => {
        expect(removed('a = 1 # one\n# two\nb = 2\n', ['a'])).toBe('# two\nb = 2\n');
        expect(removed('a = [\n  1,\n]\nb = 2\n', ['a'])).toBe('b = 2\n');
        expect(removed('a = 1\r\nb = 2', ['b'])).toBe('a = 1');
        // A place in the string is not its place in the file's bytes.
        expect(removed('a = "é€😀"\nb = 1 # é\nc = 2', ['b'])).toBe('a = "é€😀"\nc = 2');
        expect(removed('a = "é€😀"\nb = 1', ['b'])).toBe('a = "é€😀"');
        expect(removed('a = 1\nb = 2', ['b'])).toBe('a = 1');
        expect(removed('b = 2', ['b'])).toBe('');
        expect(removed('[t]\nx = 1\n  y = 2\n', ['t', 'y'])).toBe('[t]\nx = 1\n');
    });

    test('takes a member with what parts it from the next', () => {
        expect(removed('t = { a = 1, b = 2 }\n', ['t', 'a'])).toBe('t = { b = 2 }\n');
        expect(removed('t = { a = 1, b = 2 }\n', ['t', 'b'])).toBe('t = { a = 1 }\n');
        expect(removed('t = { a = 1 }\n', ['t', 'a'])).toBe('t = {}\n');
        expect(removed('t = { a.b = 1, c = 2, a.d = 3 }\n', ['t', 'a'])).toBe('t = { c = 2 }\n');
        expect(removed('t = { a.b = 1, c = 2, a.d = 3 }\n', ['t', 'c'])).toBe(
            't = { a.b = 1, a.d = 3 }\n',
        );
        expect(removed('a = [1, 2, 3]\n', ['a', '1'])).toBe('a = [1, 3]\n');
        expect(removed('a = [1, 2, 3]\n', ['a', '2'])).toBe('a = [1, 2]\n');
        expect(removed('a = [1]\n', ['a', '0'])).toBe('a = []\n');
        expect(removed('a = [\n  1, # one\n  2,\n]\n', ['a', '0'])).toBe('a = [\n  2,\n]\n');
        expect(removed('a = [\n  1, # one\n  2,\n]\n', ['a', '1'])).toBe('a = [\n  1,\n]\n');
        expect(removed('p = [{ x = 1, y = 2 }]\n', ['p', '0', 'x'])).toBe('p = [{ y = 2 }]\n');
        expect(removed('p = [[1, 2], 3]\n', ['p', '0'])).toBe('p = [3]\n');
    });

    test('takes a table with its header, its section and what it holds', () => {
        expect(removed('a = 1\n\n[t]\nx = 1\n# in t\ny = 2\n\n# u\n[u]\n', ['t'])).toBe(
            'a = 1\n\n\n# u\n[u]\n',
        );
        expect(removed('[t]\nx = 1\n[u]\n[t.v]\ny = 2\n', ['t'])).toBe('[u]\n');
        expect(removed('[t]\nx = 1\n[t.v]\ny = 2\n', ['t', 'v'])).toBe('[t]\nx = 1\n');
        expect(removed('[f]\na.b = 1\nc = 2\na.d = 3\n[f.a.t]\nx = 1\n', ['f', 'a'])).toBe(
            '[f]\nc = 2\n',
        );
        expect(removed('[a.b]\nx = 1\n[c]\n[a.d]\n', ['a'])).toBe('[c]\n');
        expect(removed('[[p]]\nn = 1\n[p.s]\nq = 1\n[[p]]\nn = 2\n', ['p', '0'])).toBe(
            '[[p]]\nn = 2\n',
        );
        expect(removed('x = 1\n[[p]]\n[[p]]\n', ['p'])).toBe('x = 1\n');
        expect(removed('[t]\nx = 1', ['t'])).toBe('');
    });

    test('that is not there is refused, and nothing taken out', () => {
        const text = 'a = [1]\n[t]\nx = 1\n';
        for (const [path, kind] of [
            [['b'], 'no_path'],
            [['t', 'y'], 'no_path'],
            [['a', '1'], 'no_path'],
            [['a', 'x'], 'mismatch'],
            [['t', 'x', 'y'], 'mismatch'],
            [['t', ''], 'no_path'],
        ] as const) {
            const said = refusedOf(Toml.read(text), (file) => {
                file.remove(path);
            });
            expect(said[0]).toBe(kind);
        }
    });
});

describe('a key inserted into a TOML file', () => {
    const inserted = (text: string, path: readonly string[], key: string): string => {
        const file = Toml.read(text);
        file.insert(path, key, int(1));
        expect(file.text).toBe(setIn(text, [...path, key], int(1)));
        return file.text;
    };
    const refused = (text: string, path: readonly string[], key: string): unknown[] =>
        refusedOf(Toml.read(text), (file) => {
            file.insert(path, key, int(1));
        });

    test('goes where a key put there goes', () => {
        expect(inserted('a = 0\n', [], 'b')).toBe('a = 0\nb = 1\n');
        expect(inserted('[t]\n', ['t'], 'x y')).toBe('[t]\n"x y" = 1\n');
        expect(inserted('t = {}\n', ['t'], 'a')).toBe('t = { a = 1 }\n');
        expect(inserted('[[p]]\n[[p]]\n', ['p', '1'], 'a')).toBe('[[p]]\n[[p]]\na = 1\n');
        expect(inserted('[a.b]\n', ['a'], 'c')).toBe('[a.b]\n\n[a]\nc = 1\n');
    });

    test('is refused where the table has it, or where there is no table', () => {
        expect(refused('a = 0\n[t]\nx = 1\n', ['t'], 'x')).toEqual(['key_exists', 10, ['t', 'x']]);
        expect(refused('a = 0\n[t.x]\n', [], 't')).toEqual(['key_exists', 7, ['t']]);
        expect(refused('a = 0\n', ['a'], 'x')).toEqual(['mismatch', 0, ['a', 'x']]);
        expect(refused('[[p]]\n', ['p'], 'x')).toEqual(['mismatch', 2, ['p', 'x']]);
        expect(refused('a = 0\n', ['b'], 'x')).toEqual(['no_path', 0, ['b']]);
    });
});

describe('a key inserted at an index into a TOML file', () => {
    const insertedAt = (text: string, path: readonly string[], index: number): string => {
        const file = Toml.read(text);
        file.insertAt(path, index, 'k', int(1));
        expect(file.get([...path, 'k'])?.equals(int(1))).toBe(true);
        return file.text;
    };
    const refused = (
        text: string,
        path: readonly string[],
        index: number,
        key: string,
    ): unknown[] =>
        refusedOf(Toml.read(text), (file) => {
            file.insertAt(path, index, key, int(1));
        });

    test('goes at its place among the members', () => {
        expect(insertedAt('a = 1\nb = 2\n', [], 0)).toBe('k = 1\na = 1\nb = 2\n');
        expect(insertedAt('a = 1\n  b = 2\n', [], 1)).toBe('a = 1\n  k = 1\n  b = 2\n');
        expect(insertedAt('a = 1\nb = 2\n', [], 2)).toBe('a = 1\nb = 2\nk = 1\n');
        expect(insertedAt('\uFEFFa = 1\n', [], 0)).toBe('\uFEFFk = 1\na = 1\n');
        // Before a member a dotted key or a header names.
        expect(insertedAt('[t]\nx = 1\ny.z = 2\n', ['t'], 1)).toBe('[t]\nx = 1\nk = 1\ny.z = 2\n');
        expect(insertedAt('a = 1\n[t]\nx = 1\n', [], 1)).toBe('a = 1\nk = 1\n[t]\nx = 1\n');
        expect(insertedAt('[t]\nx = 1\n[t.u]\n', ['t'], 1)).toBe('[t]\nx = 1\nk = 1\n[t.u]\n');
        // Before an array of tables, as before a header: after the table's own lines.
        expect(insertedAt('a = 1\n\n[[t]]\n', [], 1)).toBe('a = 1\nk = 1\n\n[[t]]\n');
        // Within a dotted table, an inline table, and a dotted table in one.
        expect(insertedAt('a.b = 1\na.c = 2\n', ['a'], 1)).toBe('a.b = 1\na.k = 1\na.c = 2\n');
        expect(insertedAt('t = { a = 1, b.c = 2 }\n', ['t'], 1)).toBe(
            't = { a = 1, k = 1, b.c = 2 }\n',
        );
        expect(insertedAt('t = { a.b = 1, a.c = 2 }\n', ['t', 'a'], 0)).toBe(
            't = { a.k = 1, a.b = 1, a.c = 2 }\n',
        );
        // A table only named on the way is given a header before the member.
        expect(insertedAt('[t.u]\nx = 1\n[t.v]\n', ['t'], 1)).toBe(
            '[t.u]\nx = 1\n[t]\nk = 1\n\n[t.v]\n',
        );
        expect(insertedAt('[t.u]\nx = 1\n', ['t'], 1)).toBe('[t.u]\nx = 1\n\n[t]\nk = 1\n');
        // An item of an array of tables.
        expect(insertedAt('[[p]]\nn = 1\n[p.s]\n', ['p', '0'], 1)).toBe(
            '[[p]]\nn = 1\nk = 1\n[p.s]\n',
        );
    });

    test('is refused where TOML has no place for it, past the members, or as insert is', () => {
        // A header that names a member comes before the table's own lines.
        expect(refused('[t.u]\n[t]\nx = 1\n', ['t'], 0, 'k')).toEqual(['mismatch', 3, ['t', 'k']]);
        // After the last member, which a header names after the table's lines.
        expect(refused('[t]\nx = 1\n[t.u]\n', ['t'], 2, 'k')).toEqual(['mismatch', 13, ['t', 'k']]);
        expect(refused('a = 1\n', [], 2, 'k')).toEqual(['no_path', 0, ['k']]);
        expect(refused('a = 1\n', [], 0, 'a')).toEqual(['key_exists', 0, ['a']]);
        expect(refused('a = 1\n', ['a'], 0, 'k')).toEqual(['mismatch', 0, ['a', 'k']]);
    });
});

describe('a key renamed in a TOML file', () => {
    const renamed = (text: string, path: readonly string[], key: string): string => {
        const file = Toml.read(text);
        file.rename(path, key);
        return file.text;
    };

    test('is written again wherever the file writes it', () => {
        expect(renamed('a = 1 # one\n', ['a'], 'b')).toBe('b = 1 # one\n');
        expect(renamed('a = 1\n', ['a'], 'b c')).toBe('"b c" = 1\n');
        expect(renamed('[t]\nx = 1\n[t.u]\n[v.t]\n', ['t'], 's')).toBe(
            '[s]\nx = 1\n[s.u]\n[v.t]\n',
        );
        expect(renamed('a.b = 1\nc = 2\na."d" = 3\n[x]\n', ['a'], 'e')).toBe(
            'e.b = 1\nc = 2\ne."d" = 3\n[x]\n',
        );
        expect(renamed('[[p]]\nn = 1\n[p.s]\n[[p]]\n', ['p'], 'q')).toBe(
            '[[q]]\nn = 1\n[q.s]\n[[q]]\n',
        );
        expect(renamed('[[p]]\n[p.s]\nx = 1\n', ['p', '0', 's'], 't')).toBe(
            '[[p]]\n[p.t]\nx = 1\n',
        );
        expect(renamed('t = { a.b = 1, c = 2 }\n', ['t', 'a'], "'x'")).toBe(
            't = { "\'x\'".b = 1, c = 2 }\n',
        );
        expect(renamed("'a' = 1\n", ['a'], 'a')).toBe("'a' = 1\n");
    });

    test('is refused where its table has the key, or it is an item', () => {
        const refused = (text: string, path: readonly string[], key: string): unknown[] =>
            refusedOf(Toml.read(text), (file) => {
                file.rename(path, key);
            });
        expect(refused('a = 1\n[b]\n', ['a'], 'b')).toEqual(['key_exists', 7, ['b']]);
        expect(refused('[t]\na = 1\nb = 2\n', ['t', 'b'], 'a')).toEqual([
            'key_exists',
            4,
            ['t', 'a'],
        ]);
        expect(refused('a = [1]\n', ['a', '0'], 'b')).toEqual(['mismatch', 5, ['a', '0']]);
        expect(refused('[[p]]\n', ['p', '0'], 'b')).toEqual(['mismatch', 2, ['p', '0']]);
    });

    test('keeps the file as it was read through every edit', () => {
        const file = Toml.read('a = 1\n');
        file.put(['b'], int(2));
        file.rename(['a'], 'c');
        thrown(() => {
            file.remove(['x']);
        });
        expect([file.original, file.text]).toEqual(['a = 1\n', 'c = 1\nb = 2\n']);
    });
});

/** `inner` within `levels` lists, each its one item. */
function listed(levels: number, inner: TomlValue): TomlValue {
    let value = inner;
    for (let level = 0; level < levels; level += 1) {
        value = TomlValue.list([value]);
    }
    return value;
}

/** `inner` within `levels` tables, each its one key `k`. */
function tabled(levels: number, inner: TomlValue): TomlValue {
    let value = inner;
    for (let level = 0; level < levels; level += 1) {
        value = TomlValue.table([['k', value]]);
    }
    return value;
}

describe('a value nested past the depth', () => {
    test('is refused before anything is written, however deep', () => {
        const start = 'x = 1\nl = [1]\n';
        const value = listed(100_000, txt('v'));
        const edits: [(file: Toml) => void, readonly string[]][] = [
            [
                (file) => {
                    file.set(['x'], value);
                },
                ['x'],
            ],
            [
                (file) => {
                    file.put(['a'], value);
                },
                ['a'],
            ],
            [
                (file) => {
                    file.insert([], 'a', value);
                },
                ['a'],
            ],
            [
                (file) => {
                    file.insertAt([], 0, 'a', value);
                },
                ['a'],
            ],
            [
                (file) => {
                    file.push(['a'], value);
                },
                ['a'],
            ],
            [
                (file) => {
                    file.push(['l'], value);
                },
                ['l', '1'],
            ],
        ];
        for (const [edit, path] of edits) {
            expect(edited(start, edit)).toEqual(['too_deep', undefined, path]);
        }
    });

    test('is written as deep as the bound, and refused one deeper', () => {
        const start = 'x = 1\n';
        // Lists are written in brackets, which a TOML reader reads as deep as the bound and no
        // deeper.
        const lists = listed(MOST_DEPTH, txt('v'));
        const file = Toml.read(start);
        file.put(['a'], lists);
        expect(file.get(['a'])?.equals(lists)).toBe(true);
        const error = thrown(() => {
            Toml.read(start).put(['a'], listed(1, lists));
        });
        expect([error.kind, error.at, error.line, error.path, error.fix, error.limit]).toEqual([
            'too_deep',
            undefined,
            undefined,
            ['a'],
            undefined,
            MOST_DEPTH,
        ]);
        expect(error.message).toBe(`lists and tables are nested deeper than ${MOST_DEPTH}`);
        // Tables are written as sections, which a reader reads however deep, but are refused past
        // the bound all the same: no table nested past it is read back.
        const tables = tabled(MOST_DEPTH, txt('v'));
        const sectioned = Toml.read(start);
        sectioned.put(['a'], tables);
        expect(sectioned.get(['a'])?.equals(tables)).toBe(true);
        const deeper = tabled(1, tables);
        expect(
            edited(start, (held) => {
                held.put(['a'], deeper);
            }),
        ).toEqual(['too_deep', undefined, ['a']]);
        // A table written in braces is as deep as any other.
        const inline = TomlValue.inline([['k', lists]]);
        expect(
            edited(start, (held) => {
                held.put(['a'], inline);
            }),
        ).toEqual(['too_deep', undefined, ['a']]);
        // A list pushed where the file has none is one deeper than its item.
        expect(
            edited(start, (held) => {
                held.push(['a'], lists);
            }),
        ).toEqual(['too_deep', undefined, ['a']]);
        // The file's own table names no setting.
        const past = listed(1, lists);
        expect(
            edited(start, (held) => {
                held.put([], past);
            }),
        ).toEqual(['too_deep', undefined, []]);
    });
});

describe('tables written under a long header', () => {
    test('stop at the bytes', () => {
        // The file's header is half its bytes long, and each table written within it names that
        // header again: what is written stops once it passes the bytes, and is refused for them.
        const long = 'a'.repeat(500_000);
        const inner = TomlValue.table([['v', TomlValue.bool(true)]]);
        const entries = Array.from({ length: 60 }, (_, name): [string, TomlValue] => [
            `c${name}`,
            inner,
        ]);
        const value = TomlValue.table(entries);
        const error = thrown(() => {
            Toml.read(`[${long}]\nx = 1\n`).put([long, 'b'], value);
        });
        const limit = new Limits().mostBytes();
        expect([error.kind, error.at]).toEqual(['too_large', limit]);
    });
});
