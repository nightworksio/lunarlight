import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of parse/, edit/, session/, canonical/, number/, quoted/, pointer/, compact/, indented/, where/, duration/, itemised/ and rpc/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(268);
    expect(vectors.filter(({ path }) => path.startsWith('rpc/'))).toHaveLength(73);
    expect(vectors.filter(({ path }) => path.startsWith('where/'))).toHaveLength(17);
    expect(vectors.filter(({ path }) => path.startsWith('itemised/'))).toHaveLength(19);
    expect(vectors.filter(({ path }) => path.startsWith('edit/'))).toHaveLength(104);
    expect(vectors.filter(({ path }) => path.startsWith('session/'))).toHaveLength(38);
    expect(vectors.filter(({ path }) => path.startsWith('canonical/'))).toHaveLength(16);
    expect(await failures(vectors, answer)).toEqual([]);
});
