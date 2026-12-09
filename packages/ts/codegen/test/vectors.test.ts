import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(190);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'words', text: 'a', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'reserved', language: 'go', place: 'type' })).toThrow(
        'no language go',
    );
    expect(() => answer({ kind: 'reserved', language: 'rust', place: 'module' })).toThrow(
        'no place module',
    );
    expect(() =>
        answer({ kind: 'identifier', language: 'rust', place: 'type', casing: 'title', text: 'a' }),
    ).toThrow('no casing title');
    expect(() => answer({ kind: 'literal', language: 'rust', text: 'a', quote: 'back' })).toThrow(
        'no quote back',
    );
    expect(() =>
        answer({ kind: 'writer', language: 'rust', steps: [{ line: 'a', blank: null }] }),
    ).toThrow('a step is one call');
    expect(() => answer({ kind: 'writer', language: 'rust', steps: [{ print: 'a' }] })).toThrow(
        'no step print',
    );
});
