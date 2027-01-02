// What a file answers of a path, the string writer, a bare word, the limits and the error, each
// held to what the Rust crate answers.
import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

import { bare, BYTES, LINES, Limits, quoted, Toml, TomlError, Value } from '../src/index.ts';

import { thrown } from './edits.ts';

/** A file with a value of every way TOML writes one. */
const FILE =
    'title = "a"\nports = [80, 443]\nowner = { name = "b", since = 1979-05-27 }\n' +
    'site.url = "c"\n[hero]\nname = \'Kelp\'\n[[items]]\nid = 1\n[[items]]\nid = 2\n';

describe('the keys of a table', () => {
    test('are named in the order the file names them', () => {
        const file = Toml.read(FILE);
        expect(file.keys([])).toEqual(['title', 'ports', 'owner', 'site', 'hero', 'items']);
        expect(file.keys(['owner'])).toEqual(['name', 'since']);
        expect(file.keys(['site'])).toEqual(['url']);
        expect(file.keys(['hero'])).toEqual(['name']);
        expect(file.keys(['items', '1'])).toEqual(['id']);
        expect(Toml.read('').keys([])).toEqual([]);
        // A table a header only names on the way holds the table it leads to.
        expect(Toml.read('[a.b]\nc = 1\n').keys(['a'])).toEqual(['b']);
    });

    test('are none where the path names no table', () => {
        const file = Toml.read(FILE);
        for (const path of [
            ['title'],
            ['ports'],
            ['ports', '0'],
            ['items'],
            ['owner', 'since'],
            ['missing'],
            ['hero', 'missing'],
            ['items', '2'],
        ]) {
            expect(file.keys(path), path.join('.')).toBeUndefined();
        }
    });

    test('are a list of the caller’s own', () => {
        const file = Toml.read(FILE);
        file.keys(['hero'])?.push('more');
        expect(file.keys(['hero'])).toEqual(['name']);
    });
});

describe('the length of an array', () => {
    test('is how many items it holds, an array of tables as an array', () => {
        const file = Toml.read(FILE);
        expect(file.len(['ports'])).toBe(2);
        expect(file.len(['items'])).toBe(2);
        expect(Toml.read('a = []\n').len(['a'])).toBe(0);
        expect(Toml.read('a = [[1, 2, 3]]\n').len(['a', '0'])).toBe(3);
        expect(Toml.read('[[t]]\n').len(['t'])).toBe(1);
    });

    test('is none where the path names neither', () => {
        const file = Toml.read(FILE);
        for (const path of [
            ['title'],
            [],
            ['owner'],
            ['hero'],
            ['items', '0'],
            ['ports', '0'],
            ['missing'],
        ]) {
            expect(file.len(path), path.join('.')).toBeUndefined();
        }
    });
});

describe('the span of a value', () => {
    const written = (file: Toml, path: readonly string[]): string | undefined => {
        const span = file.span(path);
        return span === undefined ? undefined : file.text.slice(span.start, span.end);
    };

    test('is where it is written, with its quotes and brackets', () => {
        const file = Toml.read(FILE);
        expect(written(file, ['title'])).toBe('"a"');
        expect(written(file, ['ports'])).toBe('[80, 443]');
        expect(written(file, ['ports', '0'])).toBe('80');
        expect(written(file, ['ports', '1'])).toBe('443');
        expect(written(file, ['owner'])).toBe('{ name = "b", since = 1979-05-27 }');
        expect(written(file, ['owner', 'name'])).toBe('"b"');
        expect(written(file, ['owner', 'since'])).toBe('1979-05-27');
        expect(written(file, ['site', 'url'])).toBe('"c"');
        expect(written(file, ['hero', 'name'])).toBe("'Kelp'");
        expect(written(file, ['items', '1', 'id'])).toBe('2');
        expect(file.span(['title'])).toEqual({ start: 8, end: 11 });
        expect(file.span(['missing'])).toBeUndefined();
        expect(file.span(['ports', '2'])).toBeUndefined();
        // A date with its time, and a string of several lines, are one value.
        const more = Toml.read('at = 1979-05-27 07:32:00Z # then\ntext = """\na\nb"""\n');
        expect(more.span(['at'])).toEqual({ start: 5, end: 25 });
        expect(more.span(['text'])).toEqual({ start: 40, end: 50 });
    });

    test('is in bytes of the file’s UTF-8, at its start and at its end', () => {
        const file = Toml.read('"é" = "ü"\nb = 1\n');
        expect(file.span(['é'])).toEqual({ start: 7, end: 11 });
        expect(file.span(['b'])).toEqual({ start: 16, end: 17 });
    });

    test('is empty where a table no value writes is first named', () => {
        const file = Toml.read(FILE);
        expect(file.span([])).toEqual({ start: 0, end: 0 });
        expect(file.span(['site'])).toEqual({ start: 73, end: 73 });
        expect(file.span(['hero'])).toEqual({ start: 89, end: 89 });
        expect(file.span(['items'])).toEqual({ start: 111, end: 111 });
        expect(file.span(['items', '0'])).toEqual({ start: 111, end: 111 });
        expect(file.span(['items', '1'])).toEqual({ start: 128, end: 128 });
        // After a byte order mark, the file's own table is where the file starts.
        expect(Toml.read('\uFEFFa = 1\n').span([])).toEqual({ start: 3, end: 3 });
    });

    test('follows the file as it is edited', () => {
        const file = Toml.read(FILE);
        file.set(['title'], Value.text('abc'));
        expect(file.span(['title'])).toEqual({ start: 8, end: 13 });
        expect(file.span(['ports'])).toEqual({ start: 22, end: 31 });
        expect(written(file, ['ports'])).toBe('[80, 443]');
    });
});

describe('a text written as a string', () => {
    test('is between double quotes, a quote and a backslash behind a backslash', () => {
        expect(quoted('')).toBe('""');
        expect(quoted('plain text')).toBe('"plain text"');
        expect(quoted(String.raw`a"b\c"`)).toBe(String.raw`"a\"b\\c\""`);
    });

    test('writes a control character by its short escape where TOML has one', () => {
        expect(quoted('\b\t\n\f\r')).toBe(String.raw`"\b\t\n\f\r"`);
    });

    test('writes every other control character by its code, in capitals', () => {
        expect(quoted('\u0000\u0001\u0007\u000B\u000E\u001F\u007F')).toBe(
            String.raw`"\u0000\u0001\u0007\u000B\u000E\u001F\u007F"`,
        );
        // Each of several, not the first alone.
        expect(quoted('\u0001a\u0001')).toBe(String.raw`"\u0001a\u0001"`);
    });

    test('writes every other character as it is, those past ASCII among them', () => {
        const kept = " ~\u0080\u0085\u009F\u00A0é\u2028😀'#";
        expect(quoted(kept)).toBe(`"${kept}"`);
    });

    test('holds half a character as the U+FFFD its UTF-8 holds in its place', () => {
        expect(quoted('a\uD800b\uDC00')).toBe('"a\uFFFDb\uFFFD"');
        // A pair is one character, and kept.
        expect(quoted('\uD83D\uDE00')).toBe('"\uD83D\uDE00"');
        expect(Value.text('\uD800').said()).toBe('\uFFFD');
        const one = Value.integer(1n);
        expect(Value.table([['\uDC00', one]]).equals(Value.table([['\uFFFD', one]]))).toBe(true);
        expect(Value.inline([['\uDC00', one]]).entries()).toEqual([['\uFFFD', one]]);
    });

    test('reads back as the text it was written from', () => {
        const text = 'a"\\\b\t\n\f\r\u0000\u001F\u007F\u0085é😀';
        const file = Toml.read(`k = ${quoted(text)}\n`);
        expect(file.get(['k'])?.said()).toBe(text);
    });
});

describe('half a character in a step, a key or a comment', () => {
    /** A file with a key, an array and a table whose names hold U+FFFD. */
    const TEXT = '"a\uFFFD" = [1]\n\n["t\uFFFD"]\n"k\uFFFD" = 1\n';
    /** Each way a file is asked about or edited by a name holding `half`, and what it answers. */
    const asked: ((file: Toml, half: string) => unknown)[] = [
        (file, half) => file.get([`a${half}`])?.items().length,
        (file, half) => file.keys([`t${half}`]),
        (file, half) => file.len([`a${half}`]),
        (file, half) => file.span([`t${half}`, `k${half}`]),
        (file, half) => file.sectioned([`t${half}`]),
        (file, half) => {
            file.set([`t${half}`, `k${half}`], Value.text(`v${half}`));
            return file.text;
        },
        (file, half) => {
            file.put([`t${half}`, `n${half}`], Value.integer(2n));
            return file.text;
        },
        (file, half) => {
            file.insert([`t${half}`], `i${half}`, Value.table([[`x${half}`, Value.bool(true)]]));
            return file.text;
        },
        (file, half) => {
            file.insertAt(
                [`t${half}`],
                0,
                `i${half}`,
                Value.inline([[`x${half}`, Value.bool(true)]]),
            );
            return file.text;
        },
        (file, half) => {
            file.remove([`t${half}`, `k${half}`]);
            return file.text;
        },
        (file, half) => {
            file.rename([`t${half}`, `k${half}`], `r${half}`);
            return file.text;
        },
        (file, half) => {
            file.clear([`t${half}`]);
            return file.text;
        },
        (file, half) => {
            file.push([`a${half}`], Value.integer(2n));
            return file.text;
        },
        (file, half) => {
            file.comment([`t${half}`, `k${half}`], `c${half}`);
            return file.text;
        },
        (file, half) => {
            file.splice([`s${half}`], Toml.read(TEXT), [`t${half}`]);
            return file.text;
        },
    ];

    test.each(asked.map((ask, index) => [index, ask] as const))(
        'is the U+FFFD the file holds in its place, as #%i asks',
        (_, ask) => {
            const whole = ask(Toml.read(TEXT), '\uFFFD');
            expect(whole).toBeDefined();
            expect(ask(Toml.read(TEXT), '\uD800')).toEqual(whole);
            expect(ask(Toml.read(TEXT), '\uDC00')).toEqual(whole);
        },
    );

    test('names a key the file holds as U+FFFD, which is there already', () => {
        const file = Toml.read(TEXT);
        const two = Value.integer(2n);
        const refused = [
            thrown(() => {
                file.insert(['t\uD800'], 'k\uDC00', two);
            }),
            thrown(() => {
                file.insertAt(['t\uD800'], 0, 'k\uDC00', two);
            }),
            thrown(() => {
                file.rename(['a\uD800'], 't\uDC00');
            }),
        ];
        expect(refused.map(({ kind }) => kind)).toEqual(['key_exists', 'key_exists', 'key_exists']);
        expect(file.text).toBe(TEXT);
    });

    test('is written as U+FFFD where a step names nothing yet', () => {
        const file = Toml.read('');
        file.put(['k\uD800'], Value.text('v\uDC00'));
        expect(file.text).toBe('"k\uFFFD" = "v\uFFFD"\n');
        file.comment(['k\uD800'], 'c\uD800');
        expect(file.text).toBe('# c\uFFFD\n"k\uFFFD" = "v\uFFFD"\n');
    });
});

describe('a word written without quotes', () => {
    test('is the boolean or the integer it holds', () => {
        expect(bare('true')?.equals(Value.bool(true))).toBe(true);
        expect(bare('false')?.equals(Value.bool(false))).toBe(true);
        expect(bare('42')?.equals(Value.integer(42n))).toBe(true);
        expect(bare('-1')?.equals(Value.integer(-1n))).toBe(true);
        expect(bare('0x50')?.equals(Value.integer(80n))).toBe(true);
        expect(bare('8_080')?.equals(Value.integer(8080n))).toBe(true);
    });

    test('is nothing where it is any other word', () => {
        for (const word of ['True', 'FALSE', 'eighty', '', '1.5', '1979-05-27', '"1"', ' 1']) {
            expect(bare(word), word).toBeUndefined();
        }
    });
});

describe('the limits', () => {
    test('are a mebibyte and a hundred thousand lines where none is set', () => {
        const limits = new Limits();
        expect([limits.mostBytes(), limits.mostLines()]).toEqual([BYTES, LINES]);
        expect([BYTES, LINES]).toEqual([1_048_576, 100_000]);
    });

    test('are set one at a time, each answering new limits', () => {
        const limits = new Limits();
        const set = limits.bytes(3).lines(2);
        expect([set.mostBytes(), set.mostLines()]).toEqual([3, 2]);
        expect([limits.mostBytes(), limits.mostLines()]).toEqual([BYTES, LINES]);
        expect(limits.lines(7).mostBytes()).toBe(BYTES);
        expect(limits.bytes(7).mostLines()).toBe(LINES);
        const given = new Limits(5, 4);
        expect([given.mostBytes(), given.mostLines()]).toEqual([5, 4]);
        expect([new Limits(0, 0).mostBytes(), new Limits(0, 0).mostLines()]).toEqual([0, 0]);
    });

    test('refuse a bound that is no count', () => {
        for (const bound of [-1, 1.5, Number.NaN, Infinity]) {
            expect(() => new Limits(bound), String(bound)).toThrow(RangeError);
            expect(() => new Limits(1, bound), String(bound)).toThrow(RangeError);
            expect(() => new Limits().bytes(bound), String(bound)).toThrow(RangeError);
            expect(() => new Limits().lines(bound), String(bound)).toThrow(RangeError);
        }
    });
});

describe('a file past its bounds', () => {
    test('is refused at the byte the bound is, and read at the bound', () => {
        expect(Toml.read('a = 1\n', new Limits().bytes(6)).text).toBe('a = 1\n');
        expect(Toml.read('a = 1\n', new Limits().bytes(7)).text).toBe('a = 1\n');
        const error = thrown(() => Toml.read('a = 1\n', new Limits().bytes(5)));
        expect([error.reason, error.kind, error.at, error.line, error.column, error.most]).toEqual([
            'too_large',
            'too_large',
            5,
            1,
            6,
            5,
        ]);
        expect(error.message).toBe('line 1, column 6: the file is longer than 5 bytes');
        expect([error.path, error.fix]).toEqual([undefined, undefined]);
        expect(thrown(() => Toml.read('ab', new Limits().bytes(1))).message).toBe(
            'line 1, column 2: the file is longer than 1 byte',
        );
    });

    test('is measured in bytes of UTF-8, and placed in characters', () => {
        expect(Toml.read('"é" = 1\n', new Limits().bytes(9)).text).toBe('"é" = 1\n');
        const error = thrown(() => Toml.read('"é" = 1\n', new Limits().bytes(8)));
        expect([error.kind, error.at, error.line, error.column]).toEqual(['too_large', 8, 1, 8]);
    });

    test('is refused at the first line past its lines', () => {
        expect(Toml.read('a = 1\nb = 2\n', new Limits().lines(2)).text).toBe('a = 1\nb = 2\n');
        expect(Toml.read('a = 1\nb = 2', new Limits().lines(2)).text).toBe('a = 1\nb = 2');
        const error = thrown(() => Toml.read('a = 1\nb = 2\n', new Limits().lines(1)));
        expect([error.reason, error.kind, error.at, error.line, error.column, error.most]).toEqual([
            'too_many_lines',
            'too_many_lines',
            6,
            2,
            1,
            1,
        ]);
        expect(error.message).toBe('line 2, column 1: the file has more than 1 line');
        // A last line with no line end is a line, and a line end alone is one too.
        expect(thrown(() => Toml.read('a = 1\nb = 2', new Limits().lines(1))).at).toBe(6);
        expect(thrown(() => Toml.read('\n\n', new Limits().lines(1))).at).toBe(1);
        expect(Toml.read('\n\n', new Limits().lines(2)).text).toBe('\n\n');
    });

    test('holds no line where it holds no character', () => {
        expect(Toml.read('', new Limits().lines(0).bytes(0)).text).toBe('');
        const error = thrown(() => Toml.read('é\n', new Limits().lines(0)));
        expect([error.kind, error.at, error.line, error.column, error.most]).toEqual([
            'too_many_lines',
            0,
            1,
            1,
            0,
        ]);
        expect(error.message).toBe('line 1, column 1: the file has more than 0 lines');
        // The line after a character past ASCII starts at its byte.
        expect(thrown(() => Toml.read('"é" = 1\nb = 2\n', new Limits().lines(1))).at).toBe(9);
    });

    test('is held to the bounds of anything that says them', () => {
        const bounds = { mostBytes: () => 5, mostLines: () => 9 };
        const error = thrown(() => Toml.read('a = 1\n', bounds));
        expect([error.kind, error.most]).toEqual(['too_large', 5]);
        const file = Toml.read('a = 1', bounds);
        const grown = thrown(() => {
            file.set(['a'], Value.integer(10n));
        });
        expect(grown.kind).toBe('too_large');
        expect(file.text).toBe('a = 1');
    });
});

describe('a refusal', () => {
    test('of a path that names nothing says so, at what is in the way', () => {
        const file = Toml.read('x = 0\nKEYNAME = 1\n');
        const missing = thrown(() => {
            file.remove(['KEYNAME', 'b']);
        });
        expect([missing.reason, missing.kind, missing.at, missing.line, missing.column]).toEqual([
            'mismatch',
            'mismatch',
            6,
            2,
            1,
        ]);
        expect(missing.message).toBe(
            'line 2, column 1: the path steps into a value of another kind',
        );
        expect(missing.path).toEqual(['KEYNAME', 'b']);
        expect([missing.fix, missing.most]).toEqual([undefined, undefined]);
        expect(missing.withPath().english).toBe(
            'line 2, column 1, setting KEYNAME.b: the path steps into a value of another kind',
        );
        const none = thrown(() => {
            file.remove(['other']);
        });
        expect([none.reason, none.kind, none.message]).toEqual([
            'no_path',
            'no_path',
            'line 1, column 1: the path names no value',
        ]);
        const held = thrown(() => {
            file.insert([], 'KEYNAME', Value.bool(true));
        });
        expect([held.reason, held.kind, held.at, held.message]).toEqual([
            'key_exists',
            'key_exists',
            6,
            'line 2, column 1: the table has that key already',
        ]);
    });

    test('of a path of the file a section is taken from says which file it is about', () => {
        const file = Toml.read('a = 1\n');
        const missing = thrown(() => {
            file.splice(['t'], Toml.read('[t]\nk = 1\n'), ['t', 'u']);
        });
        expect([missing.reason, missing.kind, missing.at, missing.line, missing.column]).toEqual([
            'no_source',
            'no_source',
            1,
            1,
            2,
        ]);
        expect(missing.message).toBe(
            'line 1, column 2: the path in the file to take from names no value',
        );
        const into = thrown(() => {
            file.splice(['t'], Toml.read('x = 1\n'), ['x', 'y']);
        });
        expect([into.reason, into.kind, into.message]).toEqual([
            'source_mismatch',
            'source_mismatch',
            'line 1, column 1: the path in the file to take from steps into a value of another kind',
        ]);
        expect(file.text).toBe('a = 1\n');
    });

    test('of a file a TOML reader refuses carries its reason and its fix', () => {
        const error = thrown(() => Toml.read('a = 1\na = 2\n'));
        expect([error.reason, error.kind, error.at, error.line, error.column]).toEqual([
            'refused',
            'duplicate_key',
            6,
            2,
            1,
        ]);
        expect(error.message).toBe('line 2, column 1: a key is written twice');
        expect(error.fix?.english).toBe(
            'Keep one of the two, or move one into the table it belongs in.',
        );
        expect(error.path).toEqual(['a']);
        expect(error.name).toBe('TomlError');
        expect(error).toBeInstanceOf(Error);
    });

    test('with no place and no setting says what is wrong and nothing more', () => {
        const error = new TomlError('no_path');
        expect([error.at, error.line, error.column, error.most, error.path]).toEqual([
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
        ]);
        expect(error.message).toBe('the path names no value');
        expect(error.withPath().english).toBe('the path names no value');
        expect(new TomlError('key_exists', undefined, []).path).toBeUndefined();
        expect(new TomlError('no_path', undefined, ['a', 'b.c']).withPath().english).toBe(
            String.raw`setting a.b\.c: the path names no value`,
        );
    });

    test('never shows the key path of its setting', () => {
        const steps = ['KEYNAME', 'inner'];
        const error = TomlError.setting('[KEYNAME]\ninner = 1\n', steps);
        expect(error.path).toEqual(['KEYNAME', 'inner']);
        expect(inspect(error)).not.toContain('KEYNAME');
        expect(JSON.stringify(error)).not.toContain('KEYNAME');
        expect(error.message).not.toContain('KEYNAME');
        // The path is the error's own: what the caller does to its steps changes nothing.
        steps.push('more');
        expect(error.path).toEqual(['KEYNAME', 'inner']);
    });
});

describe('the spelling of a file', () => {
    test('holds where every value written without quotes is spelt as TOML spells one', () => {
        for (const text of [
            '',
            FILE,
            'a = 1_000\nb = -0.5e3\nc = true\nd = 1979-05-27 07:32:00Z\ne = 07:32\nf = +inf\n',
            'a = [1, 2.5, { b = 0x1F }]\n[[t]]\nu.v = 1979-05-27T07:32:00\n',
            // What is between quotes is text, whatever it says.
            'a = "012"\nb = \'1979-13-01\'\nc = """\n1__0"""\n',
        ]) {
            expect(() => {
                Toml.read(text).spelling();
            }, text).not.toThrow();
        }
    });

    test('refuses a value spelt as none where it is written, about its setting', () => {
        const cases: readonly (readonly [string, number, readonly string[]])[] = [
            ['a = 012\n', 4, ['a']],
            ['a = 1\nb = 1979-13-01 # x\n', 10, ['b']],
            ['[t]\nu = 1__0\n', 8, ['t', 'u']],
            ['a = [1, 2., 3]\n', 8, ['a', '1']],
            ['a = { b = +-inf }\n', 10, ['a', 'b']],
            ['[[t]]\nu = 1\n[[t]]\nu = 07:60\n', 22, ['t', '1', 'u']],
            ['a = 1e\n', 4, ['a']],
            // The place is a byte of the file's UTF-8.
            ['"é" = "ü"\nb = 7:32:00\n', 16, ['b']],
        ];
        for (const [text, at, path] of cases) {
            const error = thrown(() => {
                Toml.read(text).spelling();
            });
            expect([error.reason, error.kind, error.at], text).toEqual(['refused', 'toml', at]);
            expect(error.path, text).toEqual(path);
        }
    });

    test('refuses the first of several, by where it is written', () => {
        const error = thrown(() => {
            Toml.read('a = 1\nb = 02\nc = 03\n[t]\nd = 1.\n').spelling();
        });
        expect([error.at, error.line, error.column]).toEqual([10, 2, 5]);
        expect(error.fix?.english).toBe('Correct the file at that place, as TOML writes it.');
        expect(error.message).toBe('line 2, column 5: the TOML reader refuses the file');
        const second = thrown(() => {
            Toml.read('[t]\na = 1.\n[u]\nb = 02\n').spelling();
        });
        expect(second.at).toBe(8);
        // An edit that mends it leaves the file well spelt.
        const file = Toml.read('a = 012\n');
        file.set(['a'], Value.integer(12n));
        expect(() => {
            file.spelling();
        }).not.toThrow();
    });
});
