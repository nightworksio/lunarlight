// Every vector, answered by this package.
import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    expect(await failures(cases(), answer)).toEqual([]);
});

test('a vector that asks nothing that is known is refused', () => {
    expect(() => answer({ guess: [] })).toThrow('does not know how to answer guess');
    expect(() => answer({})).toThrow('the vector asks nothing');
});
