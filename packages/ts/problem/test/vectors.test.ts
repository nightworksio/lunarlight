import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';

test('every vector is answered', async () => {
    const vectors = vectorsOf('problem');
    expect(vectors.length).toBeGreaterThan(0);
    expect(await failures(vectors, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ code: 'A', status: 400, title: 't', docs: 'd', more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
