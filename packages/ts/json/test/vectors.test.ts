import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of parse/, quoted/, pointer/, compact/, indented/ and duration/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(60);
    expect(await failures(vectors, answer)).toEqual([]);
});
