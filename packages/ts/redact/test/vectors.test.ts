import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures, list } from '../../tools/vectors.ts';
import { answer } from './answer.ts';

const vectors = vectorsOf('redact');

test('every vector is answered', async () => {
    expect(await failures(vectors, answer)).toEqual([]);
});

test('at least two hundred ordinary lines are left alone', () => {
    const ordinary = vectors.flatMap(({ input }) => list(input['lines']));
    expect(ordinary.length).toBeGreaterThanOrEqual(200);
});
