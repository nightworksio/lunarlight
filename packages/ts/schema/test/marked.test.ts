// The keyword a secret is marked by: one of the caller's own says that and no more, and one that is
// a keyword of JSON Schema too still asks what it asks.
import { expect, test } from 'vitest';

import { Limits, Schema } from '../src/index.ts';

/** The schema `written` in the document `types.json`, its secrets marked by `marker`. */
function read(written: object, marker: string): Schema {
    return Schema.readAll(
        'types.json',
        [['types.json', JSON.stringify(written)]],
        new Limits(),
        marker,
    );
}

test('a mark of its own makes no type of a document that only holds definitions', () => {
    const definitions = { $defs: { Name: { type: 'string' } } };
    const names = (written: object): string[] =>
        read(written, 'x-secret')
            .model()
            .definitions()
            .map(({ name }) => name);
    expect(names({ ...definitions, 'x-secret': true })).toEqual(['Name']);
    expect(names({ ...definitions, type: 'string' })).toEqual(['Name', 'types']);
});

test('a keyword that marks a secret still asks what it asks', () => {
    const list = { type: 'array', uniqueItems: true };
    for (const marker of ['x-secret', 'uniqueItems']) {
        expect(read(list, marker).check('[1,2]')).toBeUndefined();
        expect(read(list, marker).check('[1,1]')).toBeDefined();
    }
});
