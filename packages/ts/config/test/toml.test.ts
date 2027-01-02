// What this package makes of the toml package's file: a value reached by a dotted path, and a
// refusal of the TOML as this package's error.
import { TomlError, Value as TomlValue } from '@nightworksio/lunarlight-toml';
import { describe, expect, test } from 'vitest';

import { thrown as raised } from '../../tools/thrown.ts';
import { ConfigError, get, Limits, set, Toml } from '../src/index.ts';

/** What `run` throws, as the `ConfigError` it is. */
function thrown(run: () => unknown): ConfigError {
    try {
        run();
    } catch (error) {
        if (error instanceof ConfigError) {
            return error;
        }
        throw error;
    }
    throw new Error('nothing was refused');
}

describe('a TOML value reached by a dotted path', () => {
    const text =
        '[server]\nport = 0x50\nname = \'a\'\non = true\nratio = 0.5\nlist = [1]\n\n[[vendor]]\nid = "v"\n';

    test('is answered as text', () => {
        expect(get('toml', text, ['server', 'port'])).toBe('80');
        expect(get('toml', text, ['server', 'name'])).toBe('a');
        expect(get('toml', text, ['server', 'on'])).toBe('true');
        expect(get('toml', text, ['vendor', '0', 'id'])).toBe('v');
        for (const nothing of [['server', 'ratio'], ['server', 'list'], ['server'], ['missing']]) {
            expect(get('toml', text, nothing)).toBeUndefined();
        }
        // A table every value of which is read, in braces or not, is none as one that is not.
        const tables = '[t]\nport = 80\n\n[u]\nv = { on = true }\nw = []\n';
        for (const nothing of [['t'], ['u'], ['u', 'v'], ['u', 'w'], []]) {
            expect(get('toml', tables, nothing), nothing.join('.')).toBeUndefined();
        }
        // TOML's empty key is a step like any other.
        expect(get('toml', '"" = 1\n[t]\n"" = \'a\'\n', ['t', ''])).toBe('a');
        expect(set('toml', '"" = 1\n', [''], '2')).toBe('"" = 2\n');
        const duplicate = thrown(() => get('toml', 'a = 1\na = 2\n', ['a']));
        expect([duplicate.kind, duplicate.line]).toEqual(['duplicate_key', 2]);
    });

    test('keeps its kind where the new text, read as a bare value, is of it', () => {
        expect(set('toml', 'port = 80\n', ['port'], '8_080')).toBe('port = 8080\n');
        expect(set('toml', 'on = true # x\n', ['on'], 'false')).toBe('on = false # x\n');
        expect(set('toml', 'port = 80\n', ['port'], 'eighty')).toBe('port = "eighty"\n');
        expect(set('toml', 'port = 80\n', ['port'], 'true')).toBe('port = "true"\n');
        expect(set('toml', "name = 'x'\n", ['name'], '8080')).toBe("name = '8080'\n");
        expect(set('toml', 'on = true\n', ['on'], '1')).toBe('on = "1"\n');
        expect(set('toml', 'a = 1\n', ['b'], '2')).toBe('a = 1\nb = "2"\n');
        expect(set('toml', 'a = 1\n', ['s', 't'], 'x')).toBe('a = 1\n\n[s]\nt = "x"\n');
        expect(set('toml', '[t]\nx = 1\n', ['t'], 'x')).toBe('t = "x"\n');
        const error = thrown(() => set('toml', '[[t]]\n', ['t', '0'], 'x'));
        expect([error.kind, error.at, error.path]).toEqual(['mismatch', 2, ['t', '0']]);
        expect(thrown(() => set('toml', 'a = \n', ['a'], 'x')).kind).toBe('toml');
    });
});

describe('a refusal of the TOML', () => {
    test('is this package’s by a dotted path, and the toml package’s its cause', () => {
        const error = thrown(() => get('toml', 'a = 1\na = 2\n', ['a']));
        expect([error.reason, error.kind, error.at, error.line, error.column]).toEqual([
            'toml',
            'duplicate_key',
            6,
            2,
            1,
        ]);
        expect(error.message).toBe('line 2, column 1: a key is written twice');
        expect(JSON.parse(JSON.stringify(error.said))).toEqual({
            id: 'said.joined.at_line',
            arguments: {
                line: 2,
                column: 1,
                what: { id: 'toml.reason.duplicate_key', arguments: {} },
            },
        });
        expect(error.fix?.english).toBe(
            'Keep one of the two, or move one into the table it belongs in.',
        );
        expect(error.path).toEqual(['a']);
        expect(error.withPath().english).toBe(
            'line 2, column 1, setting a: a key is written twice',
        );
        expect(error.cause).toBeInstanceOf(TomlError);
        expect(thrown(() => set('toml', 'a = 1\na = 2\n', ['a'], '3')).cause).toBeInstanceOf(
            TomlError,
        );
    });

    test('carries the bound a file passed', () => {
        const error = thrown(() => get('toml', 'a = 1\n', ['a'], new Limits().bytes(5)));
        expect([error.reason, error.kind, error.at, error.line, error.column, error.most]).toEqual([
            'too_large',
            'too_large',
            5,
            1,
            6,
            5,
        ]);
        expect(error.isBound()).toBe(true);
        expect(error.message).toBe('line 1, column 6: the file is longer than 5 bytes');
        expect([error.fix, error.path]).toEqual([undefined, undefined]);
        expect(error.withPath().english).toBe(error.message);
        const lines = thrown(() =>
            set('toml', 'a = 1\nb = 2\n', ['a'], '3', new Limits().lines(1)),
        );
        expect([lines.kind, lines.at, lines.most]).toEqual(['too_many_lines', 6, 1]);
    });

    test('with no place names its setting before what it says', () => {
        const refused = new TomlError('no_path', undefined, ['a', 'b']);
        const error = ConfigError.fromToml(refused);
        expect([error.at, error.line, error.column, error.most, error.fix]).toEqual([
            undefined,
            undefined,
            undefined,
            undefined,
            undefined,
        ]);
        expect([error.reason, error.kind, error.message]).toEqual([
            'toml',
            'no_path',
            'the path names no value',
        ]);
        expect(error.withPath().english).toBe('setting a.b: the path names no value');
        expect(error.cause).toBe(refused);
    });

    test('is the toml package’s own where its file is read and edited', () => {
        const refused = raised(() => Toml.read('a = 1\n', new Limits().bytes(5)));
        expect(refused).toBeInstanceOf(TomlError);
        expect(refused).not.toBeInstanceOf(ConfigError);
        const file = Toml.read('a = 1\n', new Limits());
        const missing = raised(() => {
            file.set(['b'], TomlValue.bool(true));
        });
        expect(missing).toBeInstanceOf(TomlError);
        expect(ConfigError.fromToml(missing as TomlError).kind).toBe('no_path');
    });

    test('of a reader and of a program is read as the toml package reads it', () => {
        const text = '[server]\nport = "eighty"\n';
        const said = 'invalid type: string "eighty", expected u16';
        const error = ConfigError.toml(text, { start: 16, end: 24 }, said);
        const read = TomlError.refused(text, { start: 16, end: 24 }, said);
        expect([error.reason, error.kind, error.at, error.line, error.column, error.path]).toEqual([
            'toml',
            'invalid_type',
            16,
            2,
            8,
            ['server', 'port'],
        ]);
        expect(error.message).toBe(read.message);
        expect(error.fix?.english).toBe(read.fix?.english);
        expect(error.fix).not.toBeUndefined();
        const unplaced = ConfigError.toml(text, undefined, 'missing field `b`');
        expect([unplaced.kind, unplaced.at, unplaced.path]).toEqual([
            'missing_field',
            undefined,
            undefined,
        ]);
        const setting = ConfigError.tomlSetting(text, ['server', 'port']);
        expect([setting.reason, setting.kind, setting.at, setting.line, setting.path]).toEqual([
            'toml',
            'refused_setting',
            9,
            2,
            ['server', 'port'],
        ]);
        expect(setting).toBeInstanceOf(ConfigError);
        expect(setting.cause).toBeInstanceOf(TomlError);
    });

    test('is none where something else is thrown', () => {
        const broken = {
            mostBytes: (): number => {
                throw new RangeError('no bound');
            },
            mostLines: (): number => 1,
        } as unknown as Limits;
        for (const error of [
            raised(() => get('toml', 'a = 1\n', ['a'], broken)),
            raised(() => set('toml', 'a = 1\n', ['a'], '2', broken)),
        ]) {
            expect(error).toBeInstanceOf(RangeError);
            expect(error).not.toBeInstanceOf(ConfigError);
        }
    });
});
