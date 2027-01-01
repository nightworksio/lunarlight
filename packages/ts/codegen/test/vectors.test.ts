import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(520);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'reserved', language: 'rust', place: 'type', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'reserved', language: 'kotlin', place: 'type' })).toThrow(
        'no language kotlin',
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
    expect(() => answer({ kind: 'property', name: 'a', quote: 'back' })).toThrow('no quote back');
    expect(() => answer({ kind: 'property', text: 'a' })).toThrow(
        'does not know how to answer text',
    );
    expect(() => answer({ kind: 'doc', language: 'rust' })).toThrow('a doc is of inert or of span');
    expect(() => answer({ kind: 'doc', language: 'rust', inert: 'a', span: 'a' })).toThrow(
        'a doc is of inert or of span',
    );
    expect(() => answer({ kind: 'doc', language: 'rust', code: 'a' })).toThrow(
        'does not know how to answer code',
    );
    const scope = { kind: 'scope', language: 'rust', place: 'type' };
    expect(() => answer({ ...scope, steps: [{ numbered: {}, reported: {} }] })).toThrow(
        'a step is one call',
    );
    expect(() => answer({ ...scope, steps: [{}] })).toThrow('a step is one call');
    expect(() => answer({ ...scope, steps: [{ taken: {} }] })).toThrow(
        'does not know how to answer taken',
    );
    expect(() => answer({ ...scope, names: -1, steps: [] })).toThrow(RangeError);
    expect(() => answer({ kind: 'opened', documents: [], language: 'rust' })).toThrow(
        'does not know how to answer language',
    );
    expect(() => answer({ kind: 'names', language: 'perl', documents: [['', '{}']] })).toThrow(
        'no language perl',
    );
});
