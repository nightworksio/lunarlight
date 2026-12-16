// How a TOML table is written, in braces or as sections, as the Rust crate's `Toml` takes them.
// Each case here is one of the crate's own tests.
import { describe, expect, test } from 'vitest';

import { ConfigError, Toml, TomlValue } from '../src/index.ts';

const int = (value: number): TomlValue => TomlValue.integer(BigInt(value));
const txt = (value: string): TomlValue => TomlValue.text(value);
const table = (...entries: [string, TomlValue][]): TomlValue => TomlValue.table(entries);
const inline = (...entries: [string, TomlValue][]): TomlValue => TomlValue.inline(entries);
const list = (...items: TomlValue[]): TomlValue => TomlValue.list(items);
const secret = (name: string): TomlValue => inline(['secret', txt(name)]);

/** `text` with `value` put at `path`, which reads back as `value`; set there, the same or refused. */
function put(text: string, path: readonly string[], value: TomlValue): string {
    const file = Toml.read(text);
    file.put(path, value);
    expect(file.get(path)?.equals(value)).toBe(true);
    const set = Toml.read(text);
    try {
        set.set(path, value);
        expect(set.text).toBe(file.text);
    } catch (error) {
        expect(error instanceof ConfigError && error.kind).toBe('no_path');
    }
    return file.text;
}

/** What `edit` of `text` is refused for: its kind, its byte and its path, the file as it was. */
function refusal(
    text: string,
    edit: (file: Toml) => void,
): [string, number | undefined, readonly string[]] {
    const file = Toml.read(text);
    try {
        edit(file);
    } catch (error) {
        expect(file.text).toBe(text);
        if (error instanceof ConfigError) {
            return [error.kind, error.at, error.path ?? []];
        }
        throw error;
    }
    throw new Error('the edit was made');
}

describe('an inline TOML table', () => {
    test("is written in braces on its key's line", () => {
        expect(put('', ['token'], secret('NAME'))).toBe('token = { secret = "NAME" }\n');
        expect(put('', ['t'], inline())).toBe('t = {}\n');
        expect(put('a = 1\n', ['store', 'token'], secret('NAME'))).toBe(
            'a = 1\n\n[store]\ntoken = { secret = "NAME" }\n',
        );
        expect(put('', ['store'], table(['kind', txt('s3')], ['token', secret('NAME')]))).toBe(
            '[store]\nkind = "s3"\ntoken = { secret = "NAME" }\n',
        );
        expect(put('t = { a = 1 }\n', ['t', 'b'], secret('N'))).toBe(
            't = { a = 1, b = { secret = "N" } }\n',
        );
        expect(put('d.a = 1\n', ['d', 'b'], secret('N'))).toBe('d.a = 1\nd.b = { secret = "N" }\n');
        const file = Toml.read('[q]\n');
        file.insert(['q'], 'write', inline(['token', int(1)]));
        expect(file.text).toBe('[q]\nwrite = { token = 1 }\n');
    });

    test('set over a section takes its place', () => {
        expect(put('[t]\nk = 1\n\n[u]\n', ['t'], inline(['k', int(2)]))).toBe(
            't = { k = 2 }\n\n[u]\n',
        );
        expect(put('[a]\nx = 0\n[a.t]\nk = 1\n', ['a', 't'], inline(['k', int(2)]))).toBe(
            '[a]\nx = 0\nt = { k = 2 }\n',
        );
        expect(put('t.k = 1\n', ['t'], inline(['k', int(2)]))).toBe('t = { k = 2 }\n');
        for (const text of ['[t]\nk = 1\n', 't.k = 1\n', 't = { k = 1 }\n']) {
            const file = Toml.read(text);
            file.set(['t'], inline(['k', int(1)]));
            expect(file.text).toBe(text);
        }
        expect(
            refusal('[[p]]\nk = 1\n', (file) => {
                file.set(['p', '0'], inline());
            }),
        ).toEqual(['mismatch', 2, ['p', '0']]);
    });

    test('in a list is an item of an array in brackets', () => {
        expect(put('', ['routes'], list(inline(['id', txt('a')])))).toBe(
            'routes = [{ id = "a" }]\n',
        );
        const file = Toml.read('routes = [{ id = "a" }]\n');
        file.push(['routes'], inline(['id', txt('b')]));
        expect(file.text).toBe('routes = [{ id = "a" }, { id = "b" }]\n');
        const empty = Toml.read('');
        empty.push(['routes'], inline(['id', txt('b')]));
        expect(empty.text).toBe('routes = [{ id = "b" }]\n');
        expect(
            refusal('[[routes]]\nid = "a"\n', (held) => {
                held.push(['routes'], inline());
            }),
        ).toEqual(['mismatch', 2, ['routes', '1']]);
    });

    test('is written in braces wherever it goes', () => {
        const one = int(1);
        expect(inline().written(false)).toBe('{}');
        expect(secret('NAME').written(true)).toBe('{ secret = "NAME" }');
        for (const value of [inline(['k', one]), list(inline()), list(table(), inline())]) {
            expect(value.sectioned()).toBe(false);
            expect(value.sections(['a'], '\n')).toBe('');
        }
        const held = table(
            ['write', inline(['token', one])],
            ['routes', list(inline(['id', one]))],
        );
        expect(held.sections(['a'], '\n')).toBe(
            '[a]\nwrite = { token = 1 }\nroutes = [{ id = 1 }]\n',
        );
        expect(list(inline(['k', one], ['k', one])).repeated()).toEqual(['0', 'k']);
        expect(inline(['k', one]).repeated()).toBeUndefined();
        expect(inline(['k', one]).kind).toBe('inline');
        expect(inline(['k', one]).entries()).toEqual([['k', one]]);
    });

    test('says what a table of its keys says', () => {
        const one = int(1);
        const entries: [string, TomlValue][] = [
            ['a', one],
            ['b', table(['c', one])],
        ];
        expect(inline(...entries).equals(table(...entries))).toBe(true);
        expect(table(...entries).equals(inline(...entries))).toBe(true);
        expect(inline(...entries).equals(inline(...entries))).toBe(true);
        expect(inline(...entries).equals(inline(...entries.slice(0, 1)))).toBe(false);
        expect(inline(...entries).equals(table(...entries.slice(1)))).toBe(false);
        expect(inline().equals(list())).toBe(false);
        const kinds = [txt('1'), one, TomlValue.bool(true), list(one), table()];
        kinds.forEach((mine, index) => {
            kinds.forEach((theirs, other) => {
                expect(mine.equals(theirs)).toBe(index === other);
            });
        });
        expect(txt('1').equals(txt('2'))).toBe(false);
        expect(int(1).equals(int(2))).toBe(false);
        expect(TomlValue.bool(true).equals(TomlValue.bool(false))).toBe(false);
        expect(list().equals(list(TomlValue.bool(true)))).toBe(false);
    });
});
