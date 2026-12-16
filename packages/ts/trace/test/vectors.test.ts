import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of vectors/trace/ is answered', async () => {
    const all = cases();
    expect(all).toHaveLength(131);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'spans' })).toThrow('no kind of case spans');
    expect(() => answer({ kind: 'traceparent', traceparent: '', more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
