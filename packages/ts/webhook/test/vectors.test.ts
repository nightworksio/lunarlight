import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { vendors } from '../src/index.ts';
import { answer } from './answer.ts';

const vectors = vectorsOf('webhook');

test('every vector is answered', async () => {
    expect(await failures(vectors, answer)).toEqual([]);
});

test.each(vendors)('%s has a vector it accepts and one it refuses', (vendor) => {
    const answers = vectors
        .filter(({ input }) => input['vendor'] === vendor)
        .flatMap(({ expect }) => Object.keys(expect as object));
    expect(new Set(answers)).toEqual(new Set(['ok', 'error']));
});
