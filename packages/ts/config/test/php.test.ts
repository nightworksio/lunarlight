// A PHP file that returns an array, as the Rust crate's `Php` reads and edits one. Each case here is
// one of the crate's own tests; what every language answers alike is in the vectors.
import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

import {
    ConfigError,
    get,
    Limits,
    Php,
    PHP_MOST_DEPTH,
    type PhpReason,
    PhpValue,
    set,
} from '../src/index.ts';
import { Edit } from '../src/php-edit.ts';
import { Layout } from '../src/php-layout.ts';
import { changed, quoted, said } from '../src/php-literal.ts';
import { readArray } from '../src/php-read.ts';
import { tables } from '../../tools/files.ts';

const text = (value: string): PhpValue => PhpValue.text(value);
const array = (...entries: [string | undefined, PhpValue][]): PhpValue => PhpValue.array(entries);
/** `inner` within `levels` arrays, each its one element under the key `k`. */
const nested = (levels: number, inner: PhpValue): PhpValue =>
    Array.from({ length: levels }).reduce<PhpValue>((held) => array(['k', held]), inner);

const CONFIG = [
    '<?php',
    '',
    'use App\\Support\\Str;',
    '',
    'return [',
    '',
    '    /*',
    '    |----',
    '    | Name',
    '    |----',
    '    */',
    '',
    "    'name' => env('APP_NAME', 'Shop'),",
    '',
    "    'env'      => 'production',",
    "    'debug'    => (bool) env('APP_DEBUG', false),",
    '    \'url\'      => "http://localhost",',
    '',
    "    'providers' => [",
    '        App\\Providers\\AppServiceProvider::class,',
    '    ],',
    '',
    '    // The locale.',
    "    'locale' => 'en',",
    '',
    '];',
    '',
].join('\n');

/** What `edit` of `text` is refused for: its kind, its byte and its path, the file as it was. */
function refusal(
    text: string,
    edit: (file: Php) => void,
): [string, number | undefined, readonly string[] | undefined] {
    const file = Php.read(text);
    try {
        edit(file);
    } catch (error) {
        expect(file.text).toBe(text);
        if (error instanceof ConfigError) {
            return [error.kind, error.at, error.path];
        }
        throw error;
    }
    throw new Error('the edit was made');
}

describe('a PHP file', () => {
    test('of settings is edited as its author writes it', () => {
        const file = Php.read(CONFIG);
        expect(file.get(['env'])?.equals(text('production'))).toBe(true);
        expect(file.get(['name'])?.kind).toBe('expression');
        expect(file.get(['providers'])?.equals(array(['0', PhpValue.expression()]))).toBe(true);
        file.set(['env'], text('local'));
        file.insertAt([], 2, 'timezone', text('UTC'));
        file.insert([], 'cipher', text('AES-256-CBC'));
        file.put(['mail', 'from', 'address'], text('a@b'));
        file.remove(['locale']);
        file.rename(['url'], 'app_url');
        file.insert(['providers'], '1', text('x'));
        expect(file.text).toBe(
            CONFIG.replace("'production',", "'local',\n    'timezone' => 'UTC',")
                .replace("'url'      ", "'app_url'  ")
                .replace('::class,\n', "::class,\n        'x',\n")
                .replace(
                    "\n    // The locale.\n    'locale' => 'en',\n",
                    "\n    'cipher' => 'AES-256-CBC',\n    'mail' => [\n        'from' => [\n            'address' => 'a@b',\n        ],\n    ],\n",
                ),
        );
        expect(file.original).toBe(CONFIG);
    });

    test('shows nothing it holds', () => {
        const file = Php.read("<?php return ['secret' => 'hunter2', 'list' => [], 'call' => f()];");
        for (const shown of [inspect(file), inspect(file.get([])), JSON.stringify(file.get([]))]) {
            expect(shown).not.toContain('hunter2');
        }
        expect(['secret', 'list', 'call'].map((key) => file.get([key])?.kind)).toEqual([
            'text',
            'array',
            'expression',
        ]);
    });

    test('is refused for each reason with a name, and says what is wrong', () => {
        const reasons: [string, PhpReason | 'too_deep'][] = [
            ['<?php return [;', 'php'],
            [`<?php return ${'['.repeat(PHP_MOST_DEPTH + 1)}`, 'too_deep'],
            ['<?php return 1;', 'php_no_array'],
        ];
        const said = reasons.map(([written]) => {
            try {
                Php.read(written);
            } catch (error) {
                return error instanceof ConfigError
                    ? [error.kind, error.reason, error.message]
                    : [];
            }
            return [];
        });
        expect(said).toEqual([
            ['php', 'php', 'line 1, column 15: the file is not PHP as it is read here'],
            [
                'too_deep',
                'too_deep',
                'line 1, column 94: the file is nested more than 80 levels deep',
            ],
            ['php_no_array', 'php', 'line 1, column 14: the file returns no array written in it'],
        ]);
        expect(tables('config')['PHP']).toEqual({ depth: PHP_MOST_DEPTH });
    });

    test('is read within its lines', () => {
        expect(() => Php.read('<?php\nreturn [];\n', new Limits().lines(1))).toThrow(
            expect.objectContaining({ kind: 'too_many_lines' }),
        );
    });

    test("a refusal of the file's own array names no path, and one of a key names its path", () => {
        const file = "<?php return ['a' => 'b'];";
        const own = refusal(file, (php) => {
            php.set([], array());
        });
        const key = refusal(file, (php) => {
            php.set(['x'], text('y'));
        });
        expect([own, key]).toEqual([
            ['no_path', 13, undefined],
            ['no_path', 13, ['x']],
        ]);
    });

    test('an edit makes too large is refused about the path', () => {
        const file = Php.read("<?php return ['a' => 'b'];", new Limits().bytes(30));
        expect(() => {
            file.set(['a'], text('a long text'));
        }).toThrow(expect.objectContaining({ kind: 'too_large', path: ['a'] }));
        expect(file.text).toBe("<?php return ['a' => 'b'];");
    });

    test('refuses to write an expression, and writes nothing', () => {
        const value = array(['x', PhpValue.expression()]);
        expect(
            refusal("<?php return ['a' => 'b'];", (file) => {
                file.put(['c'], value);
            }),
        ).toEqual(['php_expression', undefined, ['c']]);
        let message = '';
        try {
            Php.read('<?php return [];').put(['k'], value);
        } catch (error) {
            message = error instanceof Error ? error.message : '';
        }
        expect(message).toBe('an expression is kept, and never written');
    });

    test('refuses a path far past the depth before anything is written', () => {
        const path = Array.from({ length: 100_000 }, () => 'k');
        const [kind, at, about] = refusal("<?php return ['a' => 'b'];", (file) => {
            file.put(path, text('v'));
        });
        expect([kind, at, about?.length]).toEqual(['too_deep', undefined, 100_000]);
    });

    test('refuses a value far past the depth before anything is written', () => {
        const value = nested(100_000, text('v'));
        const file = "<?php return ['a' => 'b'];";
        const refusals = [
            refusal(file, (php) => {
                php.set(['a'], value);
            }),
            refusal(file, (php) => {
                php.put(['c'], value);
            }),
            refusal(file, (php) => {
                php.insert([], 'c', value);
            }),
            refusal(file, (php) => {
                php.insertAt([], 0, 'c', value);
            }),
        ];
        expect(refusals).toEqual([
            ['too_deep', undefined, ['a']],
            ['too_deep', undefined, ['c']],
            ['too_deep', undefined, ['c']],
            ['too_deep', undefined, ['c']],
        ]);
    });

    test('counts the path and the value together against the depth', () => {
        const start = '<?php return [];';
        // The file's own array is one deep, so a text at a path of the depth is in the deepest
        // array a file may have.
        const deepest = Array.from({ length: PHP_MOST_DEPTH }, () => 'k');
        const file = Php.read(start);
        file.put(deepest, text('v'));
        expect(file.get(deepest)).toEqual(text('v'));
        const past = refusal(start, (php) => {
            php.put([...deepest, 'k'], text('v'));
        });
        expect(past[0]).toBe('too_deep');
        // A key inserted is a step of the path, and an empty array is as deep as any other.
        const value = nested(PHP_MOST_DEPTH - 2, array());
        Php.read(start).insert([], 'k', value);
        const deeper = refusal(start, (php) => {
            php.insert([], 'k', nested(1, value));
        });
        // The file's own array names no setting.
        const own = refusal(start, (php) => {
            php.set([], nested(PHP_MOST_DEPTH + 1, text('v')));
        });
        expect([deeper, own]).toEqual([
            ['too_deep', undefined, ['k']],
            ['too_deep', undefined, undefined],
        ]);
    });

    test('pads an aligned group only until the pads pass the bytes', () => {
        // A key as wide as the column moves it out, and each element of the group is padded to it:
        // a pad is written while those before it are no longer than the bytes, as long as them
        // included, and the elements past it are left as they were.
        const file = "<?php return [\n    'a'  => 'x',\n    'bb' => 'y',\n];";
        const put = (most: number): string | undefined =>
            new Edit(new Layout(file), readArray(file), most).put(['ccc'], text('z'));
        expect(put(2)).toBe(
            "<?php return [\n    'a'   => 'x',\n    'bb' => 'y',\n    'ccc' => 'z',\n];",
        );
        expect(put(3)).toBe(
            "<?php return [\n    'a'   => 'x',\n    'bb'  => 'y',\n    'ccc' => 'z',\n];",
        );
    });

    test('writes a value only until it passes the bytes', () => {
        // An element is written while what is written of the value is no longer than the bytes,
        // as long as them included.
        const file = "<?php return [\n    'a' => 'b',\n];";
        const value = array(['x', text('1')], ['y', text('2')]);
        const put = (most: number): string | undefined =>
            new Edit(new Layout(file), readArray(file), most).put(['k'], value);
        const start = "<?php return [\n    'a' => 'b',\n    'k' => [\n";
        expect(put(1)).toBe(`${start},\n];`);
        expect(put(2)).toBe(`${start}        'x' => '1',\n,\n];`);
        expect(put(22)).toBe(`${start}        'x' => '1',\n        'y' => '2',\n    ],\n];`);
    });

    test('writes arrays under a wide indentation only until they pass the bytes', () => {
        // The file indents by half its bytes, so each array written within it is indented as wide
        // as the file, and wider: what is written stops once it passes the bytes, and is refused
        // for them.
        const start = `<?php\n\nreturn [\n${' '.repeat(500_000)}'a' => 'b',\n];\n`;
        const limit = new Limits().mostBytes();
        const file = Php.read(start);
        let error: unknown;
        try {
            file.set(['a'], nested(60, text('v')));
        } catch (thrown) {
            error = thrown;
        }
        expect(error).toBeInstanceOf(ConfigError);
        const { kind, at, path } = error as ConfigError;
        expect([kind, at, path]).toEqual(['too_large', limit, ['a']]);
        // An expression past where it would stop is refused all the same.
        const value = array(['k', nested(60, text('v'))], ['x', PhpValue.expression()]);
        expect(
            refusal(start, (php) => {
                php.set(['a'], value);
            }),
        ).toEqual(['php_expression', undefined, ['a']]);
    });

    test('writes an element with no key with none', () => {
        const file = Php.read('<?php return [];');
        file.insert([], 'a', array([undefined, text('x')], ['k', text('y')]));
        expect(file.text).toBe("<?php return ['a' => ['x', 'k' => 'y']];");
        expect(file.get(['a'])?.equals(array(['0', text('x')], ['k', text('y')]))).toBe(true);
    });

    test('edits the last of a key written twice', () => {
        const file = Php.read("<?php return ['a' => 'x', 'b' => 'y', 'a' => 'z'];");
        file.set(['a'], text('w'));
        expect(file.text).toBe("<?php return ['a' => 'x', 'b' => 'y', 'a' => 'w'];");
        file.rename(['a'], 'c');
        expect(file.text).toBe("<?php return ['a' => 'x', 'b' => 'y', 'c' => 'w'];");
        expect(file.get(['a'])?.said()).toBe('x');
    });

    test('steps past a spread, which nothing names', () => {
        const file = Php.read("<?php return [...$more, 'a' => 'b'];");
        file.set(['a'], text('c'));
        file.remove(['a']);
        expect(file.text).toBe('<?php return [...$more];');
        expect(
            refusal(file.text, (php) => {
                php.rename(['0'], 'x');
            })[0],
        ).toBe('no_path');
    });

    test('is reached by a path as the other formats are', () => {
        const written = "<?php return ['' => ['a' => 'b'], 'c' => [], 'd' => f()];";
        expect(get('php', written, ['', 'a'])).toBe('b');
        expect(get('php', written, ['c'])).toBeUndefined();
        expect(get('php', written, ['d'])).toBeUndefined();
        expect(set('php', written, ['', 'e', 'f'], 'g')).toBe(
            "<?php return ['' => ['a' => 'b', 'e' => ['f' => 'g']], 'c' => [], 'd' => f()];",
        );
    });

    test('is indented as its first element on a line of its own', () => {
        const unit = (file: string): string => new Layout(file).style(readArray(file)).unit;
        expect(unit('<?php return [\n  1,\n      2,\n];')).toBe('  ');
        // A blank line before it, and a comment.
        expect(unit('<?php return [\n\n  1,\n];')).toBe('  ');
        expect(unit('<?php return [\n  /* a */ 1,\n];')).toBe('  ');
        // The array's elements are not on lines of their own.
        expect(unit('<?php return [1,\n  2];')).toBe('    ');
        // A comma heads the line, not the element.
        expect(unit('<?php return [\n1\n  , 2,\n];')).toBe('    ');
        // Past the indent of the array's own line.
        expect(unit("<?php return [1,\n    'a' => [\n        'b',\n    ]];")).toBe('    ');
    });

    test('is edited with many elements on one line by reading the line once', () => {
        // Each element on a line shared by many, under a long indent: read back over for each
        // element, this is some 10^11 characters of work.
        const indent = ' '.repeat(400_000);
        const file = Php.read(`<?php return [\n${indent}${'1,'.repeat(300_000)}];`);
        file.set(['0'], text('x'));
        expect(file.text).toBe(`<?php return [\n${indent}'x',${'1,'.repeat(299_999)}];`);
    });
});

describe('a value of a PHP file', () => {
    test('is one of three kinds, each with what it holds', () => {
        const list = array(['0', text('a')], [undefined, PhpValue.expression()]);
        expect([text('a').said(), list.said(), PhpValue.expression().said()]).toEqual([
            'a',
            undefined,
            undefined,
        ]);
        expect([text('a').entries(), PhpValue.expression().entries()]).toEqual([[], []]);
        expect(list.entries().map(([key, value]) => [key, value.kind])).toEqual([
            ['0', 'text'],
            [undefined, 'expression'],
        ]);
    });

    test('is equal to one of its kind that holds the same', () => {
        const one = array(['a', text('x')], ['b', array()]);
        expect(one.equals(array(['a', text('x')], ['b', array()]))).toBe(true);
        expect(one.equals(array(['a', text('x')]))).toBe(false);
        expect(one.equals(array(['a', text('x')], ['c', array()]))).toBe(false);
        expect(one.equals(array(['a', text('y')], ['b', array()]))).toBe(false);
        expect(text('').equals(array())).toBe(false);
        expect(text('a').equals(text('b'))).toBe(false);
        expect(PhpValue.expression().equals(PhpValue.expression())).toBe(true);
    });
});

/** A small, fixed source of numbers, so that a failure is found again. */
function random(seed: number): (bound: number) => number {
    let state = BigInt(seed);
    const mask = (1n << 64n) - 1n;
    return (bound) => {
        state ^= (state << 13n) & mask;
        state ^= state >> 7n;
        state ^= (state << 17n) & mask;
        return Number(state % BigInt(bound));
    };
}

/** What can be written between quotes, each escape PHP has among them. */
const WRITTEN = [
    'a',
    'Z',
    '_',
    ' ',
    '$',
    '{',
    '}',
    'é',
    '\u{1f600}',
    '\\\\',
    '\\$',
    '\\"',
    "\\'",
    '\\n',
    '\\t',
    '\\r',
    '\\v',
    '\\e',
    '\\f',
    '\\q',
    '\\x41',
    '\\x4',
    '\\xg',
    '\\101',
    '\\0',
    '\\400',
    '\\7',
    '\\u{e9}',
    '\\u{1F600}',
    '\\u{}',
    '\\u{d800}',
    '\\u{110000}',
    '\\u',
    '\\u{41',
    '\\xff',
    "'",
    '"',
    '\\',
    '$a',
    '${',
    '{$',
    '$1',
    '\t',
    '\n',
];

/** What a text may say. */
const SAID = [
    'a',
    '_',
    ' ',
    '$',
    '{',
    '}',
    'é',
    '\\',
    '"',
    "'",
    '\n',
    '\r',
    '\t',
    '\u{7}',
    '\u{1b}',
    '1',
    'x',
    'q',
    '$a',
    '{$',
];

describe('a PHP string', () => {
    test('changed says the new text and nothing else', () => {
        const roll = random(0x0dd_ba11);
        const pick = (from: readonly string[]): string =>
            Array.from({ length: roll(9) }, () => from[roll(from.length)]).join('');
        let tried = 0;
        while (tried < 5000) {
            const mark = roll(2) === 0 ? "'" : '"';
            const written = `${mark}${pick(WRITTEN)}${mark}`;
            if (said(written) === undefined) {
                continue;
            }
            tried += 1;
            const fresh = pick(SAID);
            const made = changed(written, fresh);
            expect(said(made ?? ''), `${written} to ${JSON.stringify(fresh)}`).toEqual({
                quote: mark,
                said: fresh,
            });
        }
    });

    test('changed keeps its start and its end', () => {
        expect(changed('"a\\tb\\tc"', 'a\tb\td')).toBe('"a\\tb\\td"');
        expect(changed("'it\\'s'", "it's")).toBe("'it\\'s'");
        expect(changed("b'x'", 'y')).toBe("b'y'");
        expect(changed('"\\x41\\x42"', 'AxB')).toBe('"\\x41x\\x42"');
        // A `$` kept beside a letter written again would be read with it.
        expect(changed('"$"', '$a')).toBe('"\\$a"');
        expect(changed('"a"', 'a\u{7}')).toBe('"a\\u{7}"');
        expect(changed('a', 'b')).toBeUndefined();
        // What is written again would be part of a character that is kept.
        expect(changed('"\\xc3\\xa9"', 'è')).toBeUndefined();
    });

    test('says nothing where it is no string closed by its quote', () => {
        // A quote alone opens what nothing closes.
        expect(said("'")).toBeUndefined();
        expect(said('b"')).toBeUndefined();
        // A backslash before the last quote escapes it.
        expect(said("'a\\'")).toBeUndefined();
        expect(said('"a\\"')).toBeUndefined();
    });

    test('is written in its quotes with their escapes', () => {
        expect(quoted("it's \\ $a", "'")).toBe("'it\\'s \\\\ $a'");
        expect(quoted('"$a"\n\r\t\u{0}', '"')).toBe('"\\"\\$a\\"\\n\\r\\t\\u{0}"');
    });
});
