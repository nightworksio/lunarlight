import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';

const vectors = vectorsOf('openid');

test('every vector is answered', async () => {
    expect(await failures(vectors, answer, places)).toEqual([]);
});

test('every vector is of a check, and some are accepted and some refused', () => {
    expect(vectors.every(({ path }) => path.startsWith('check/'))).toBe(true);
    const answers = new Set(vectors.flatMap(({ expect }) => Object.keys(expect as object)));
    expect(answers).toEqual(new Set(['ok', 'error', 'timing']));
});
