// Where a type a dict is made of holds a secret, in what the paths leave out: the members an object
// names beside the others it takes, and a type whose paths are too long to list again.
import { Limits, Schema } from '@nightworksio/lunarlight-schema';
import { expect, test } from 'vitest';

import { type File, Generator, type Language } from '../src/index.ts';

/** The text of each file `language` writes the types of `schema` in, and its path. */
function files(language: Language, schema: object, shapes = false): readonly File[] {
    const model = Schema.readAll(
        '',
        [['', JSON.stringify(schema)]],
        new Limits(),
        'x-secret',
    ).model();
    return new Generator(language, { shapes, shapesWithSecrets: shapes }).files(model);
}

/** The paths Python's table holds for the type `name` of `schema`. */
function paths(schema: object, name: string): string[] {
    const written = files('python', schema, true)
        .map(({ text }) => text)
        .join('\n');
    const [, line = ''] = new RegExp(`"${name}": frozenset\\(([^)]*)\\)`, 'u').exec(written) ?? [];
    return [...line.matchAll(/"(\/[^"]*)"/gu)].map(([, path = '']) => path);
}

const SECRET = { type: 'string', 'x-secret': true };

test('the members beside those an object names are any but each of them', () => {
    const open = {
        type: 'object',
        properties: { name: { type: 'string' }, note: { type: 'string' } },
        additionalProperties: SECRET,
    };
    expect(paths({ $defs: { Open: open } }, 'Open')).toEqual(['/*!name!note']);
});

test('one path too long to list again is enough for a type to be named in its place', () => {
    const long = {
        type: 'object',
        properties: { key: SECRET, ['a'.repeat(300)]: SECRET },
        additionalProperties: false,
    };
    const held = {
        type: 'object',
        properties: { long: { $ref: '#/$defs/Long' } },
        additionalProperties: false,
    };
    expect(paths({ $defs: { Held: held, Long: long } }, 'Held')).toEqual(['/long/@Long']);
});

test('php hides every member of an object that is a secret whole, those it does not name too', () => {
    const [{ text } = { text: '' }] = files('php', {
        $defs: {
            Account: {
                type: 'object',
                properties: {
                    login: {
                        type: 'object',
                        properties: { user: { type: 'string' } },
                        additionalProperties: { type: 'integer' },
                        'x-secret': true,
                    },
                },
            },
        },
    }).filter(({ path }) => path.includes('Login'));
    expect(text).toContain("'user' => '[REDACTED]'");
    expect(text).toContain("'rest' => '[REDACTED]'");
    expect(text.match(/SensitiveParameter/gu)?.length).toBeGreaterThanOrEqual(2);
});

test('php writes what stands for no value only where a field may be left out with none', () => {
    const settings = (...fields: object[]): string[] =>
        files('php', {
            $defs: {
                Settings: {
                    type: 'object',
                    properties: Object.fromEntries(fields.map((field, at) => [`f${at}`, field])),
                },
            },
        }).map(({ path }) => path);
    expect(settings({ type: 'string' })).toContain('_Unset.php');
    expect(settings()).not.toContain('_Unset.php');
});
