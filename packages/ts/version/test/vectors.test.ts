import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of bump/, pattern/ and message/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(160);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'bump', title: 'Bump a from 1 to 2', more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
