// A value nested past the depth, refused before anything is written, and one as deep as it,
// written, as the Rust crate's own tests have them; and tables written under a long header, which
// stop at the bytes.
import { describe, expect, test } from 'vitest';

import { Limits, MOST_DEPTH, Toml, Value as TomlValue } from '../src/index.ts';

import { refusal as edited, thrown } from './edits.ts';

const txt = (value: string): TomlValue => TomlValue.text(value);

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
