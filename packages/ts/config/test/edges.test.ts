// The edges of the readers and writers that the vectors do not reach: each answered as the Rust
// crate answers it.
import { YamlError } from '@nightworksio/lunarlight-yaml';
import { utf8 } from '@nightworksio/lunarlight-bytes';
import { describe, expect, test } from 'vitest';

import { ConfigError, type Reason } from '../src/error.ts';
import {
    dotted,
    Dotenv,
    Ini,
    IniValue,
    Limits,
    Marker,
    Regions,
    set,
    Toml,
    TomlValue,
} from '../src/index.ts';
import { lineEnd, linesOf, lineStart, taken } from '../src/lines.ts';
import { escapedKey, unescapedKey } from '../src/qt.ts';
import { integer } from '../src/toml-value.ts';
import { type Node, nodeAt, tableAt } from '../src/toml-document.ts';

/** The kind, line and column of the error `edit` is refused with, or what it answers. */
function said(edit: () => unknown): unknown {
    try {
        return edit();
    } catch (error) {
        if (error instanceof ConfigError) {
            return [error.kind, error.line, error.column];
        }
        throw error;
    }
}

describe('lines', () => {
    test('a line that starts with its line end is empty', () => {
        expect(linesOf('\nab', new Limits())).toEqual([
            { start: 0, content: 0, end: 1 },
            { start: 1, content: 3, end: 3 },
        ]);
        expect(linesOf('a\r', new Limits())).toEqual([{ start: 0, content: 2, end: 2 }]);
    });

    test('a file past its bytes is refused at the character the bound is in', () => {
        expect(said(() => linesOf('a\rbcd', new Limits().bytes(3)))).toEqual(['too_large', 1, 4]);
        expect(said(() => linesOf('ab\u00e9', new Limits().bytes(3)))).toEqual(['too_large', 1, 3]);
        expect(said(() => linesOf('abcdefgh', new Limits().bytes(3)))).toEqual(['too_large', 1, 4]);
    });

    test('the first line end is the one a text keeps', () => {
        expect([lineEnd('\r\nx'), lineEnd('\nx'), lineEnd('x\r\n'), lineEnd('x')]).toEqual([
            '\r\n',
            '\n',
            '\r\n',
            '\n',
        ]);
        // A text of two line ends keeps its first, and a lone `\r` ends no line.
        expect([lineEnd('a\nb\r\n'), lineEnd('a\rb\n')]).toEqual(['\n', '\n']);
        expect([lineEnd('a\rb\r\n'), lineEnd('a\r')]).toEqual(['\r\n', '\n']);
    });

    test('a line starts past a `\\r` as past a `\\n`', () => {
        expect([lineStart('ab\rcd', 4), lineStart('ab\ncd', 4), lineStart('abcd', 3)]).toEqual([
            3, 3, 0,
        ]);
    });

    test('what is taken out keeps the line end before what is left', () => {
        expect(taken('a\nb\nc', [[2, 4]])).toBe('a\nc');
        expect(taken('a\nb\nc', [[4, 5]])).toBe('a\nb');
        expect(
            taken('abcdef', [
                [0, 4],
                [1, 2],
            ]),
        ).toBe('ef');
    });
});

describe('an error', () => {
    test('says what each reason means', () => {
        const reasons: Reason[] = [
            'line_break',
            'key',
            'path',
            'no_path',
            'mismatch',
            'key_exists',
            'marks',
            'body',
            'nested',
            'unclosed',
        ];
        expect(reasons.map((reason) => new ConfigError(reason).message)).toEqual([
            'what is written into one line holds a line end',
            'the format cannot write the key or the section',
            'the format cannot name the path',
            'the path names no value',
            'the path steps into a value of another kind',
            'the table has that key already',
            'the marks could be read as each other or as nothing',
            "the region's body holds a line that starts as a mark",
            'a list within a list has no place in an INI file',
            'a quote nothing closes would take the value written',
        ]);
    });

    test('of the YAML is placed on its lines, a `\\r\\n` one end', () => {
        const text = 'ab\r\nc';
        const refused = ConfigError.yaml(new YamlError('mismatch', utf8(text), 3), text);
        expect([refused.kind, refused.line, refused.column, refused.message]).toEqual([
            'mismatch',
            1,
            4,
            'line 1, column 4: the path steps into a value of another kind',
        ]);
        const later = 'a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl';
        const twelfth = ConfigError.yaml(new YamlError('no_path', utf8(later), 22), later);
        expect(twelfth.message).toBe('line 12, column 1: the path names no value');
        // A lone `\r` ends a line of YAML.
        const lone = 'ab\rcd';
        expect(ConfigError.yaml(new YamlError('no_path', utf8(lone), 4), lone).column).toBe(2);
    });

    test('names the node a TOML document lacks', () => {
        expect(() => nodeAt([], 3)).toThrow(new RangeError('the TOML document has no node 3'));
        const root = Toml.read('a = 1\n');
        expect(root.get(['a'])?.number()).toBe(1n);
        expect(() => tableAt([{ table: undefined }] as unknown as Node[], 0)).toThrow(
            new RangeError('the node 0 of the TOML document is no table'),
        );
    });
});

describe('a YAML edit', () => {
    test('names the path where what it reaches is shared', () => {
        const refused = (text: string): unknown => {
            try {
                return set('yaml', text, ['a'], '2');
            } catch (error) {
                return error instanceof ConfigError ? [error.kind, error.path] : error;
            }
        };
        expect(refused('a: &x 1\n')).toEqual(['shared', ['a']]);
        expect(refused('b: &x 1\na: *x\n')).toEqual(['shared', ['a']]);
    });

    test('writes a value that does not read as YAML as text', () => {
        expect(set('yaml', 'a: 1\n', ['a'], '[')).toBe("a: '['\n");
    });
});

describe('a marker', () => {
    test('marks only a line that ends', () => {
        const marker = new Marker('# made: ');
        const marked = marker.mark('');
        expect(marker.check(marked).standing).toBe('ours');
        expect(marker.check(marked.slice(0, -1)).standing).toBe('changed');
        expect(marker.check('# made: ').standing).toBe('changed');
        expect(marker.check('# made').standing).toBe('unmarked');
    });
});

describe('a dotted path', () => {
    test('escapes a `.` and a `\\`, and nothing else', () => {
        expect(dotted(String.raw`a\.b.c\\`)).toEqual(['a.b', 'c\\']);
        expect(() => dotted('a\\')).toThrow(new ConfigError('path'));
        expect(() => dotted(String.raw`a\b`)).toThrow(new ConfigError('path'));
        expect(dotted('a\u{1F600}.b')).toEqual(['a\u{1F600}', 'b']);
    });
});

describe('a .env file', () => {
    const edited = (text: string, edit: (file: Dotenv) => void): unknown =>
        said(() => {
            const file = Dotenv.read(text);
            edit(file);
            return file.text;
        });

    test('reads a quote over lines as one setting', () => {
        expect(Dotenv.read('A="x\nB=y"\n').get('B')).toBeUndefined();
        expect(Dotenv.read('A="x\nB=y"\n').get('A')?.text).toBe('x\nB=y');
        expect(
            edited('A="x\n"\nB=1', (file) => {
                file.remove('A');
            }),
        ).toBe('B=1');
    });

    test('reads a key after `export` and its blanks', () => {
        expect(Dotenv.read('xexport B=1').get('B')).toBeUndefined();
        expect(Dotenv.read('export  BC=1').get('BC')?.text).toBe('1');
        expect(Dotenv.read('export=1').get('export')?.text).toBe('1');
        expect(Dotenv.read('=1\nA=2').get('A')?.text).toBe('2');
    });

    test('reads an open quote as written, and blanks before a value as none', () => {
        expect(Dotenv.read('A="x # c').get('A')?.text).toBe('"x # c');
        expect(Dotenv.read('A="$$').get('A')?.text).toBe('"$$');
        expect(Dotenv.read("A='x # c").get('A')?.text).toBe("'x # c");
        expect(Dotenv.read('A=  "x').get('A')?.text).toBe('"x');
        expect(Dotenv.read('A=  x').get('A')?.text).toBe('x');
        expect(Dotenv.read('A=$$a').get('A')?.refers).toBe(false);
        expect(Dotenv.read('A=$a').get('A')?.refers).toBe(true);
        expect(Dotenv.read('A=$$$a').get('A')?.refers).toBe(true);
        expect(Dotenv.read(String.raw`A="x\ y"`).get('A')?.text).toBe(String.raw`x\ y`);
    });

    test('writes a value where it was, quoted where a comment would be read as it', () => {
        expect(
            edited('A=  x', (file) => {
                file.set('A', 'y');
            }),
        ).toBe('A=  y');
        expect(
            edited('A=x  # c', (file) => {
                file.set('A', '');
            }),
        ).toBe('A=""  # c');
        expect(
            edited('A=x ', (file) => {
                file.set('A', '');
            }),
        ).toBe('A= ');
        expect(
            edited('A=x #', (file) => {
                file.set('A', '');
            }),
        ).toBe('A="" #');
        expect(
            edited('A=1 # note', (file) => {
                file.set('A', '2');
            }),
        ).toBe('A=2 # note');
    });

    test('renames every setting of a key, and only those', () => {
        expect(
            edited('A=1\nB=2\nA=3', (file) => {
                file.rename('A', 'CC');
            }),
        ).toBe('CC=1\nB=2\nCC=3');
    });

    test('refuses what a quote left open would take', () => {
        expect(
            edited('A="x\nB=1', (file) => {
                file.set('B', 'a"b');
            }),
        ).toEqual(['unclosed', 1, 1]);
        expect(
            edited('B=\nA="x\nB=1 # c', (file) => {
                file.set('B', '');
            }),
        ).toEqual(['unclosed', 2, 1]);
        expect(
            edited('A="x', (file) => {
                file.insert('B', '1');
            }),
        ).toBe('A="x\nB=1\n');
        expect(
            edited('A="x\nB=1', (file) => {
                file.set('B', '2');
            }),
        ).toBe('A="x\nB=2');
    });
});

describe('an INI file', () => {
    const read = (text: string, section?: string, key = 'k') => Ini.read(text).get(section, key);
    const edited = (text: string, edit: (file: Ini) => void): unknown =>
        said(() => {
            const file = Ini.read(text);
            edit(file);
            return file.text;
        });

    test('reads a header nothing closes, and a comment a lone `\\r` ends', () => {
        expect(read('[s\nk=1', 's')?.said()).toBe('1');
        expect(read(';c\rk=1')?.said()).toBe('1');
        expect(read(';say "hi\nk=1')?.said()).toBe('1');
        expect(read(';c\n\v\f k=1')?.said()).toBe('1');
        expect(read(';c\n\x0e k=1')).toBeUndefined();
        expect(read(';c\n\b k=1')).toBeUndefined();
    });

    test('reads each escape', () => {
        expect(read(String.raw`k=\a\b\f\n\r\t\v\"\?\'\\`)?.said()).toBe('\x07\b\f\n\r\t\v"?\'\\');
        expect(read('k="a\\\n\nb"')?.said()).toBe('a\nb');
        expect(read(String.raw`k=a\!b`)?.said()).toBe('ab');
        expect(read(String.raw`k=a\7b`)?.said()).toBe('a\x07b');
        expect(read(String.raw`k=a\qab`)?.said()).toBe('aab');
        expect(read(String.raw`k=a\18`)?.said()).toBe('a\x018');
        expect(read(String.raw`k=a\x41g`)?.said()).toBe('aAg');
        expect(read('k=a\\')?.said()).toBe('a');
        expect(read('k=a\\ ')?.said()).toBe('a');
    });

    test('passes the tabs around a list and its quotes', () => {
        const items = (text: string) =>
            read(text)
                ?.items()
                .map((item) => item.said());
        expect(items('k=a,\t"b" ,c')).toEqual(['a', 'b', 'c']);
        expect(items('k="a"\t,b')).toEqual(['a', 'b']);
        expect(read('k=\t a')?.said()).toBe('a');
    });

    test('reads a geometry of whole numbers in 32 bits, and any other number as 0', () => {
        expect(read('k=@Rect(-2147483649 0 0 0)')?.numbers()).toEqual([0, 0, 0, 0]);
        expect(read('k=@Rect(-2147483648 +5 5x 0)')?.numbers()).toEqual([-2147483648, 5, 0, 0]);
        expect(read('k=@Size(1.5 0x10)')?.numbers()).toEqual([0, 0]);
        expect(Object.is(read('k=@Point(-0 1)')?.numbers()[0], 0)).toBe(true);
        expect(read('k=@Rect(1 2 3 4')?.said()).toBe('@Rect(1 2 3 4');
        expect(read('k=@ByteArray(abc')?.said()).toBe('@ByteArray(abc');
        expect(read('k=x)')?.said()).toBe('x)');
        expect(() => IniValue.rect(-2_147_483_649, 0, 0, 0)).toThrow(RangeError);
        expect(Object.is(IniValue.point(-0, 0).numbers()[0], 0)).toBe(true);
    });

    test('names a key as Qt escapes it', () => {
        expect([escapedKey('\u00ff'), escapedKey('\n'), escapedKey('\u0100a/b')]).toEqual([
            '%FF',
            '%0A',
            '%U0100a\\b',
        ]);
        expect(unescapedKey('%41%U0042%U00x%4\\%')).toBe('AB%U00x%4/%');
        expect(read('%FF=1', undefined, '\u00ff')?.said()).toBe('1');
        expect(read('%U00FF=1', undefined, '\u00ff')?.said()).toBe('1');
        expect(
            edited('k=1', (file) => {
                file.insert(undefined, '\u00ff\n', IniValue.text('1'));
            }),
        ).toBe('k=1\n%FF%0A=1\n');
    });

    test('writes a value as Qt does', () => {
        const written = (value: IniValue) =>
            edited('k=1', (file) => {
                file.set(undefined, 'k', value);
            });
        expect(written(IniValue.text('a '))).toBe('k="a "');
        expect(written(IniValue.text('\x1f\x7f'))).toBe(String.raw`k=\x1f` + '\x7f');
        expect(written(IniValue.bytes(Uint8Array.of(0x7f, 0x1f, 0xe9)))).toBe(
            String.raw`k=@ByteArray(\x7f\x1f\xe9)`,
        );
        expect(written(IniValue.text('\u00ff'))).toBe('k=\u00ff');
        expect(
            said(() => {
                Ini.read('').put(
                    undefined,
                    'k',
                    IniValue.list([IniValue.text('a'), IniValue.list([])]),
                );
            }),
        ).toEqual(['nested', undefined, undefined]);
    });

    test('writes where the value was, after its blanks, and after a header its line end', () => {
        expect(
            edited('k=  v', (file) => {
                file.set(undefined, 'k', IniValue.text('x'));
            }),
        ).toBe('k=  x');
        expect(
            edited('k=v w', (file) => {
                file.set(undefined, 'k', IniValue.text('x'));
            }),
        ).toBe('k=x');
        expect(
            edited('[s]\r\n', (file) => {
                file.insert('s', 'k', IniValue.text('1'));
            }),
        ).toBe('[s]\r\nk=1\r\n');
    });
});

describe('regions', () => {
    test('need marks that say something and do not start one another', () => {
        expect(() => new Regions('#>> a', '#>>')).toThrow(new ConfigError('marks'));
        expect(() => new Regions('#>', '  ')).toThrow(new ConfigError('marks'));
    });

    test('are found by their owner', () => {
        const regions = new Regions('# >', '# <');
        const text = '# >a\n1\n# <a\n# >b\n2\n# <b\n';
        expect([regions.within(text, 'a'), regions.within(text, 'b')]).toEqual(['1\n', '2\n']);
    });

    test('are set apart by the blank line before them, but at the start of the file', () => {
        const regions = new Regions('# >', '# <');
        expect(regions.without('\n\n# >a\n1\n# <a\n', 'a')).toBe('\n');
        expect(regions.without('x\r\n\r\n# >a\r\n1\r\n# <a\r\n', 'a')).toBe('x\r\n');
    });

    test('carried are held to the limits of both files', () => {
        const regions = new Regions('# >', '# <', '', new Limits().bytes(30));
        const small = '# >a\n1\n# <a\n';
        const large = `# >a\n${'1'.repeat(30)}\n# <a\n`;
        expect(said(() => regions.carried(large, ''))).toEqual(['too_large', 2, 26]);
        expect(said(() => regions.carried(small, large))).toEqual(['too_large', 2, 26]);
        expect(said(() => regions.carried(small, `${'x'.repeat(20)}\n`))).toEqual([
            'too_large',
            5,
            2,
        ]);
    });

    test('carried passes a closing mark nothing opened', () => {
        const regions = new Regions('# >', '# <');
        expect(regions.carried('# >a\n1\n# <a\n', 'x\n# <a\ny\n# <a\n')).toBe(
            'x\n# <a\ny\n# <a\n\n# >a\n1\n# <a\n',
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
