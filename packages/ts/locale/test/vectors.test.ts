import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';

test('every vector is answered', async () => {
    expect(await failures(vectorsOf('locale'), answer)).toEqual([]);
});

test('a vector that asks nothing that is known is refused', () => {
    expect(() => answer({ guess: [] })).toThrow('does not know how to answer guess');
});
