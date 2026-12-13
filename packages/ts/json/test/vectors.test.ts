import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of parse/, quoted/, pointer/, compact/, indented/, where/ and duration/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(66);
    expect(vectors.filter(({ path }) => path.startsWith('where/'))).toHaveLength(6);
    expect(await failures(vectors, answer)).toEqual([]);
});
