import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of parse/, edit/, session/, quoted/, pointer/, compact/, indented/, where/ and duration/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(181);
    expect(vectors.filter(({ path }) => path.startsWith('where/'))).toHaveLength(6);
    expect(vectors.filter(({ path }) => path.startsWith('edit/'))).toHaveLength(95);
    expect(vectors.filter(({ path }) => path.startsWith('session/'))).toHaveLength(20);
    expect(await failures(vectors, answer)).toEqual([]);
});
