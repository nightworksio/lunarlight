import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer, places, withCases } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector is answered', async () => {
    const vectors = withCases(vectorsOf('oauth'));
    expect(vectors.length).toBeGreaterThanOrEqual(150);
    expect(await failures(vectors, answer, places)).toEqual([]);
});

test('workerd is handed every vector, with its case', () => {
    expect(cases()).toEqual(withCases(vectorsOf('oauth')));
});

test('a case of no kind, and a key no runner knows, are refused', () => {
    expect(() => answer({ case: 'other/case.json' })).toThrow('no kind of case other/case.json');
    expect(() => answer({ case: 'pkce/a.json', bytes: [], guess: 1 })).toThrow(
        'does not know how to answer guess',
    );
});
