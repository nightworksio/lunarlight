import { inspect } from 'node:util';

import { Options as YamlOptions } from '@nightworksio/lunarlight-yaml';
import { describe, expect, test, vi } from 'vitest';

import { linesOf } from '../src/lines.ts';
import {
    BYTES,
    dotted,
    Dotenv,
    get,
    Ini,
    IniValue,
    LINES,
    Limits,
    Marker,
    Regions,
    set,
} from '../src/index.ts';
import { refusal } from './refusal.ts';
import { quick } from '../../tools/quick.ts';

describe('an error', () => {
    test('says where the file is the reason, in bytes, and nothing where it is not', () => {
        const lines = refusal(() => Dotenv.read('é=1\nb=2\n', new Limits().lines(1)));
        expect([lines.kind, lines.at, lines.line, lines.most]).toEqual(['too_many_lines', 5, 2, 1]);
        expect(lines.message).toBe('line 2, column 1: the file has more than 1 line');
        expect(refusal(() => Dotenv.read('a=1\nb=2\nc=3\n', new Limits().lines(2))).message).toBe(
            'line 3, column 1: the file has more than 2 lines',
        );
        expect([lines.column, lines.path]).toEqual([1, undefined]);
        const large = refusal(() => Ini.read('a\nbc', new Limits().bytes(3)));
        expect([large.kind, large.at, large.line]).toEqual(['too_large', 3, 2]);
        const wide = refusal(() => Ini.read('\u00e9\n', new Limits().bytes(2)));
        expect([wide.kind, wide.at, wide.line, wide.column]).toEqual(['too_large', 2, 1, 2]);
        // A byte inside a character is that character's.
        const inside = refusal(() => Ini.read('a\u00e9\n', new Limits().bytes(2)));
        expect([inside.at, inside.column]).toEqual([2, 2]);
        expect(large.message).toBe('line 2, column 2: the file is longer than 3 bytes');
        expect(refusal(() => Ini.read('ab', new Limits().bytes(1))).message).toBe(
            'line 1, column 2: the file is longer than 1 byte',
        );
        const asked = refusal(() => new Marker(''));
        expect([asked.kind, asked.reason, asked.at, asked.line, asked.column, asked.path]).toEqual([
            'marks',
            'marks',
            undefined,
            undefined,
            undefined,
            undefined,
        ]);
        expect(asked.message).toBe('the marks could be read as each other or as nothing');
        const open = refusal(() => {
            Dotenv.read('# a\nA="open\n').put('B', 'a b');
        });
        expect([open.kind, open.at, open.line, open.most]).toEqual(['unclosed', 4, 2, undefined]);
        expect([open.column, open.path]).toEqual([1, ['A']]);
        expect(open.message).not.toContain('A');
        // It names the setting that opens a quote nothing closes, and not one whose value, read,
        // starts with a quote.
        const quoted = refusal(() => {
            Dotenv.read('K="\'"\nQ=\'"\'\nA="never closed\nB=1\n').put('B', 'a b');
        });
        expect([quoted.at, quoted.path]).toEqual([12, ['A']]);
        // The line a quote left open takes the value into is a setting's, or one of words that is
        // no setting's.
        const taken = refusal(() => {
            Ini.read('k=1\njust "words\n').put('s', 'b', IniValue.text('2'));
        });
        expect([taken.kind, taken.at, taken.path]).toEqual(['unclosed', 4, undefined]);
        const named = refusal(() => {
            Ini.read('[s]\na=x\\\n').put('s', 'b', IniValue.text('2'));
        });
        expect([named.kind, named.at, named.path]).toEqual(['unclosed', 4, ['s', 'a']]);
        expect(asked.name).toBe('ConfigError');
    });

    test("of the YAML carries the yaml package's kind, byte and line", () => {
        const yaml = refusal(() => get('yaml', 'a: 1\na: 2\n', ['a']));
        expect([yaml.kind, yaml.reason, yaml.at, yaml.line]).toEqual([
            'duplicate_key',
            'yaml',
            5,
            2,
        ]);
        expect(yaml.message).toBe('line 2, column 1: a mapping has a key twice');
        expect([yaml.column, yaml.path]).toEqual([1, undefined]);
        expect(yaml.cause).toBeDefined();
        // YAML's lines end at a lone `\r` too, and `\r\n` is one end.
        const flow = refusal(() => set('yaml', 'n: \u00e9\rm: {k: 1}\r\n', ['m', 'y'], '2'));
        expect([flow.kind, flow.line, flow.column, flow.path]).toEqual(['flow', 2, 4, ['m', 'y']]);
        // A key longer than a YAML reader takes on its line is refused, about the path.
        const long = refusal(() => set('yaml', 'a: 1\n', ['k'.repeat(1025)], 'x'));
        expect([long.kind, long.path?.length]).toEqual(['long_key', 1]);
        // The path names the setting at the place first, then what was asked.
        const named = refusal(() => set('dotenv', 'A="open\nB=1\n', ['B'], 'a b'));
        expect(named.path).toEqual(['A']);
        expect(refusal(() => get('dotenv', 'A=1\n', ['A', 'B'])).path).toEqual(['A', 'B']);
        expect(
            refusal(() => get('dotenv', 'A=1\n', ['A'], new Limits().bytes(2))).path,
        ).toBeUndefined();
        expect(refusal(() => set('yaml', '[', ['a'], 'x')).path).toBeUndefined();
        expect(refusal(() => set('yaml', '[', ['a'], 'x')).kind).toBe('syntax');
    });

    test('with its path names the setting as a dotted path reads it', () => {
        const open = refusal(() => {
            Dotenv.read('# a\nA="open\n').put('B', 'a b');
        });
        expect(open.withPath().english).toBe(
            'line 2, column 1, setting A: a quote nothing closes would take the value written',
        );
        const steps = ['a.b', 'c\\d', 'e'];
        const asked = refusal(() => get('dotenv', 'A=1\n', steps));
        const written = asked.withPath().english;
        expect(written).toBe('setting a\\.b.c\\\\d.e: the format cannot name the path');
        expect(dotted(written.slice('setting '.length, written.indexOf(': ')))).toEqual(steps);
        const yaml = refusal(() => set('yaml', 'n: \u00e9\rm: {k: 1}\r\n', ['m', 'y'], '2'));
        expect(yaml.withPath().english).toBe(
            `line 2, column 4, setting m.y${yaml.message.slice(yaml.message.indexOf(': '))}`,
        );
        // About no one setting, it says what its message says.
        const lines = refusal(() => Dotenv.read('a=1\nb=2\n', new Limits().lines(1)));
        expect(lines.withPath().english).toBe(lines.message);
        expect(JSON.parse(JSON.stringify(open.withPath().said))).toEqual({
            id: 'config.placed_setting',
            arguments: {
                line: 2,
                column: 1,
                setting: null,
                fault: { id: 'config.kind.unclosed', arguments: {} },
            },
        });
        expect(JSON.parse(JSON.stringify([asked.withPath().said, asked.said]))).toEqual([
            {
                id: 'config.setting',
                arguments: { setting: null, fault: { id: 'config.kind.path', arguments: {} } },
            },
            { id: 'config.kind.path', arguments: {} },
        ]);
        // The message and what inspection shows keep it unwritten.
        expect(asked.message).toBe('the format cannot name the path');
        expect(open.message).not.toContain('setting');
        for (const shown of [inspect(asked), JSON.stringify(asked), Object.keys(asked).join()]) {
            expect(shown).not.toMatch(/["']a\.b["']/u);
        }
        expect(Object.keys(open)).not.toContain('path');
    });

    test('says every reason in its own words', () => {
        const said = [
            refusal(() => {
                Dotenv.read('A=1\n').set('A B', '1');
            }),
            refusal(() => dotted('a..b')),
            refusal(() => new Regions('# >', '# <').put('', 'x', '# < x')),
            refusal(() => {
                Dotenv.read('A="open\n').put('B', 'a b');
            }),
            refusal(() => new Regions('# >', '# <').put('', 'a\nb', '')),
            refusal(() => {
                Ini.read('').put(undefined, 'k', IniValue.list([IniValue.list([])]));
            }),
        ].map((error) => error.message);
        expect(said).toEqual([
            'the format cannot write the key or the section',
            'the format cannot name the path',
            "the region's body holds a line that starts as a mark",
            'line 1, column 1: a quote nothing closes would take the value written',
            'what is written into one line holds a line end',
            'a list within a list has no place in an INI file',
        ]);
    });
});

describe('the lines of a file', () => {
    test('end at a line feed', () => {
        expect(
            linesOf('a\r\nb\rc\n\nd', new Limits()).map((line) => [
                line.start,
                line.content,
                line.end,
            ]),
        ).toEqual([
            [0, 1, 3],
            [3, 6, 7],
            [7, 7, 8],
            [8, 9, 9],
        ]);
        expect([BYTES, LINES]).toEqual([1_048_576, 100_000]);
    });

    test('limits are a mebibyte, a hundred thousand lines and the YAML defaults, each set apart', () => {
        const limits = new Limits();
        expect([limits.mostBytes(), limits.mostLines(), limits.yamlOptions()]).toEqual([
            BYTES,
            LINES,
            new YamlOptions(),
        ]);
        const yaml = new YamlOptions({ tags: true });
        const set = limits.bytes(3).lines(2).yaml(yaml);
        expect([set.mostBytes(), set.mostLines(), set.yamlOptions()]).toEqual([3, 2, yaml]);
        expect(set.bytes(4).lines(5).yamlOptions()).toBe(yaml);
        const plain = set.yaml(new YamlOptions());
        expect([plain.mostBytes(), plain.mostLines()]).toEqual([3, 2]);
        for (const bound of [-1, 0.5, Number.NaN]) {
            expect(() => limits.bytes(bound)).toThrow(RangeError);
            expect(() => limits.lines(bound)).toThrow(RangeError);
        }
    });
});

describe('a file of settings', () => {
    test('answers its keys and settings, and shows nothing of what they say', () => {
        const file = Dotenv.read('A=1\nB="two"\nA=3\n');
        expect(file.keys()).toEqual(['A', 'B', 'A']);
        expect(file.get('A')?.text).toBe('3');
        expect(file.get('C')).toBeUndefined();
        expect(
            refusal(() => {
                file.remove('C');
            }).kind,
        ).toBe('no_path');
        expect(JSON.stringify(file.get('B'))).not.toContain('two');
        expect(inspect(file)).not.toContain('two');
        const ini = Ini.read('[a]\nk=secret\n');
        expect(ini.sections()).toEqual(['a']);
        expect(ini.get('a', 'k')?.said()).toBe('secret');
        expect(
            refusal(() => {
                ini.remove('b', 'k');
            }).kind,
        ).toBe('no_path');
        expect(inspect(ini)).not.toContain('secret');
    });

    test('keeps the comment after a value it sets, and quotes one that would run on', () => {
        const env = Dotenv.read('KEY=old # was\nA=\'x\'junk\nB="x" # note\n');
        env.set('KEY', 'new');
        env.set('A', 'y');
        env.set('B', '');
        expect(env.text).toBe('KEY=new # was\nA="y"junk\nB="" # note\n');
        expect([env.get('A')?.text, env.get('B')?.text]).toEqual(['y', '']);
        env.set('B', 'z');
        expect(env.text).toBe('KEY=new # was\nA="y"junk\nB=z # note\n');
    });

    test("is edited with json's edits, every line of a key at once", () => {
        const env = Dotenv.read('# a\nexport A = 1 # one\nB=2\nA=3\n');
        const missing = refusal(() => {
            env.set('C', '1');
        });
        const there = refusal(() => {
            env.insert('B', '1');
        });
        expect([missing.kind, there.kind, there.at]).toEqual(['no_path', 'key_exists', 23]);
        env.rename('A', 'C');
        expect(env.text).toBe('# a\nexport C = 1 # one\nB=2\nC=3\n');
        env.remove('C');
        expect(env.text).toBe('# a\nB=2\n');
        const ini = Ini.read('[s]\nk=1\n[t]\nk=0\n[s]\nk=2\n');
        const elsewhere = refusal(() => {
            ini.set(undefined, 'k', IniValue.text('1'));
        });
        const held = refusal(() => {
            ini.insert('s', 'k', IniValue.text('1'));
        });
        expect([elsewhere.kind, held.kind, held.path]).toEqual([
            'no_path',
            'key_exists',
            ['s', 'k'],
        ]);
        ini.rename('s', 'k', 'Web UI/Port');
        expect(ini.text).toBe('[s]\nWeb%20UI\\Port=1\n[t]\nk=0\n[s]\nWeb%20UI\\Port=2\n');
        ini.remove('s', 'Web UI/Port');
        expect(ini.text).toBe('[s]\n[t]\nk=0\n[s]\n');
    });

    test('takes the last setting of a key out, which brings back the one it hid', () => {
        const env = Dotenv.read('# é\nA=1\nB=2\nA="3\n4" # é\nC=5');
        env.removeLast('A');
        expect(env.text).toBe('# é\nA=1\nB=2\nC=5');
        expect(env.get('A')?.text).toBe('1');
        env.removeLast('A');
        env.removeLast('C');
        expect(env.text).toBe('# é\nB=2');
        const missing = refusal(() => {
            env.removeLast('A');
        });
        const unread = refusal(() => {
            env.removeLast('A B');
        });
        expect([missing.kind, unread.kind, env.text]).toEqual(['no_path', 'key', '# é\nB=2']);
    });

    test('takes lines out by their bytes, and the line end before the last with them', () => {
        const env = Dotenv.read('# é€😀\nA=1\nB=2 # é\nA=3');
        env.remove('A');
        expect(env.text).toBe('# é€😀\nB=2 # é');
        const ini = Ini.read('b=é€😀\na=1\nc=2\na=3');
        ini.remove(undefined, 'a');
        expect(ini.text).toBe('b=é€😀\nc=2');
        // A lone `\r` ends no line, so a file that ends in one has no line end after its last.
        const lone = Dotenv.read('A=1\nB=2\r');
        lone.remove('B');
        expect(lone.text).toBe('A=1');
    });

    test('reads a long run of space inside a key or a value once', () => {
        const run = ' \t'.repeat(40_000);
        const file = Dotenv.read(`A${run}B=1\nC=1${run}2${run}\n`);
        expect(file.keys()).toEqual(['C']);
        expect(file.get('C')?.text).toBe(`1${run}2`);
    });

    test('reads a long run of `$` as referring where its length is odd, as a short one', () => {
        const run = '$$'.repeat(2_000_000);
        const text = `A=${run}$HOME\nB=${run}HOME\nC="${run}$$HOME"\nD=$\nE=a$_\n`;
        const file = Dotenv.read(text, new Limits().bytes(text.length));
        expect(['A', 'B', 'C', 'D', 'E'].map((key) => file.get(key)?.refers)).toEqual([
            true,
            false,
            false,
            false,
            true,
        ]);
        expect(file.get('A')?.text).toBe(`${'$'.repeat(2_000_000)}$HOME`);
    });

    test('answers an INI value as its kind, and shows nothing else of it', () => {
        const ini = Ini.read('k=a, @Rect(1 2 3 4)\nb=@ByteArray(hunter2)\n');
        const listed = ini.get(undefined, 'k');
        expect(listed?.kind).toBe('list');
        const [text, rect] = listed?.items() ?? [];
        expect([text?.said(), text?.items(), text?.numbers(), text?.bytes()]).toEqual([
            'a',
            [],
            [],
            undefined,
        ]);
        expect([rect?.said(), rect?.numbers()]).toEqual([undefined, [1, 2, 3, 4]]);
        expect([listed?.said(), listed?.numbers()]).toEqual([undefined, []]);
        const bytes = ini.get(undefined, 'b');
        expect(new TextDecoder().decode(bytes?.bytes())).toBe('hunter2');
        expect([bytes?.said(), bytes?.items(), bytes?.numbers()]).toEqual([undefined, [], []]);
        expect(inspect(bytes)).not.toContain('hunter2');
        expect(JSON.stringify(bytes)).not.toContain('hunter2');
        expect([IniValue.size(3, 4).numbers(), IniValue.point(5, 6).numbers()]).toEqual([
            [3, 4],
            [5, 6],
        ]);
        expect([IniValue.invalid().said(), IniValue.invalid().items()]).toEqual([undefined, []]);
    });

    test('holds a geometry in 32 bits, with no sign on nothing', () => {
        const point = Ini.read('p=@Point(-0 1)\n').get(undefined, 'p')?.numbers() ?? [];
        expect(Object.is(point[0], 0)).toBe(true);
        expect(Object.is(IniValue.size(-0, 1).numbers()[0], 0)).toBe(true);
        expect(IniValue.point(2_147_483_647, -2_147_483_648).numbers()).toEqual([
            2_147_483_647, -2_147_483_648,
        ]);
        for (const made of [
            () => IniValue.rect(0, 0, 0, 2_147_483_648),
            () => IniValue.size(0.5, 1),
            () => IniValue.point(Number.NaN, 1),
        ]) {
            expect(made).toThrow('a number of a geometry is a whole number held in 32 bits');
        }
    });

    test('writes a byte array longer than a call takes arguments', () => {
        const file = Ini.read('');
        file.put(undefined, 'k', IniValue.bytes(new Uint8Array(200_000).fill(0x61)));
        expect(file.text).toBe(`k=@ByteArray(${'a'.repeat(200_000)})\n`);
    });
});

describe('a marker', () => {
    test('shows nothing of a file of ours, and has no rest for any other', () => {
        const marker = new Marker('# app wrote this; sha256 ');
        const ours = marker.check(marker.mark('token: hunter2\n'));
        expect([ours.standing, ours.rest]).toEqual(['ours', 'token: hunter2\n']);
        expect(inspect(ours)).not.toContain('hunter2');
        expect(marker.check('token: hunter2').rest).toBeUndefined();
        expect(marker.prefix).toBe('# app wrote this; sha256 ');
    });
});

describe('regions', () => {
    test('answer their marks and refuse what would break them', () => {
        const regions = new Regions('# >>> ', '# <<< ', ' (ours)');
        expect([regions.opening('x'), regions.closing('x')]).toEqual(['# >>> x (ours)', '# <<< x']);
        expect([regions.opens, regions.closes, regions.note]).toEqual([
            '# >>> ',
            '# <<< ',
            ' (ours)',
        ]);
        expect(refusal(() => regions.put('', 'a\nb', '')).kind).toBe('line_break');
        expect(refusal(() => regions.put('', '', '')).kind).toBe('key');
        expect(refusal(() => new Regions('a', 'b', 'c\n')).kind).toBe('marks');
        expect(new Regions('a', 'b').note).toBe('');
        expect(new Regions('a', 'b').limits.mostLines()).toBe(LINES);
    });

    test('take out every region in one pass as taking them out one by one would', () => {
        const regions = new Regions('> ', '< ');
        const pieces = ['> a', '> b', '< a', '< b', '', 'x', '\r'];
        let arrangements = [''];
        for (let round = 0; round < 4; round++) {
            arrangements = [
                ...new Set([
                    ...arrangements,
                    ...arrangements.flatMap((text) => pieces.map((piece) => `${text}${piece}\n`)),
                ]),
            ];
        }
        for (const arrangement of arrangements) {
            for (const ended of [arrangement, arrangement.replace(/\n$/u, '')]) {
                // A first line no region holds keeps the line end a region is written with.
                const text = `top\n${ended}`;
                let again = text;
                for (let without = regions.without(again, 'a'); without !== undefined;) {
                    again = without;
                    without = regions.without(again, 'a');
                }
                expect(regions.put(text, 'a', ''), text).toBe(regions.put(again, 'a', ''));
            }
        }
    });
});

describe('a dotted path', () => {
    test('is refused where the format has no place for it', () => {
        expect(refusal(() => get('dotenv', '', ['A', 'B'])).kind).toBe('path');
        expect(refusal(() => get('dotenv', '', [])).kind).toBe('path');
        expect(refusal(() => get('ini', '', [])).kind).toBe('path');
        expect(refusal(() => get('yaml', '', ['a', ''])).kind).toBe('path');
        expect(refusal(() => set('ini', '', ['', 'a'], 'v')).kind).toBe('path');
        expect(dotted('a')).toEqual(['a']);
    });

    test('reads past what YAML holds there, and keeps the kind of what it sets', () => {
        expect(get('yaml', 'a: [1]\n', ['a', '9', 'b'])).toBeUndefined();
        expect(get('yaml', 'a: 1\n', ['a'])).toBe('1');
        expect(set('yaml', 'a: 1.5\n', ['a'], '2')).toBe("a: '2'\n");
        expect(set('yaml', 'a: true\n', ['a'], 'no')).toBe('a: no\n');
    });

    test('hands on what is no refusal of the file', () => {
        const limits = new Limits();
        const failure = new RangeError('no');
        vi.spyOn(limits, 'yamlOptions').mockImplementation(() => {
            throw failure;
        });
        expect(() => get('yaml', 'a: 1\n', ['a'], limits)).toThrow(failure);
        expect(() => set('yaml', 'a: 1\n', ['a'], 'b', limits)).toThrow(failure);
        expect(() => new YamlOptions({ values: -1 })).toThrow(RangeError);
    });
});

test('a key of a dotenv file is read whole, however long and in whichever script', () => {
    const key = '\u4e00'.repeat(quick(10_000_000, 100_000));
    const limits = new Limits().bytes(100_000_000);
    expect(Dotenv.read(`${key}=1\nexport ${key}2=2\n`, limits).get(`${key}2`)?.text).toBe('2');
});
