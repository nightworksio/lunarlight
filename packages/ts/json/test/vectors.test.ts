import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of parse/, edit/, session/, canonical/, number/, quoted/, pointer/, compact/, indented/, where/, duration/ and rpc/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(268);
    expect(vectors.filter(({ path }) => path.startsWith('rpc/'))).toHaveLength(72);
    expect(vectors.filter(({ path }) => path.startsWith('where/'))).toHaveLength(17);
    expect(vectors.filter(({ path }) => path.startsWith('edit/'))).toHaveLength(103);
    expect(vectors.filter(({ path }) => path.startsWith('session/'))).toHaveLength(37);
    expect(vectors.filter(({ path }) => path.startsWith('canonical/'))).toHaveLength(16);
    expect(await failures(vectors, answer)).toEqual([]);
});
