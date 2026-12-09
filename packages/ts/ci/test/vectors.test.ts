import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { CARRIED, cases } from './cases.ts';

test('every vector of id-token/ is answered', async () => {
    const all = cases();
    for (const part of CARRIED) {
        expect(
            all.some((vector) => vector.path.startsWith(part)),
            part,
        ).toBe(true);
    }
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'workflow' })).toThrow('no kind of case workflow');
    expect(() => answer({ kind: 'id-token', variables: {}, more: 1 })).toThrow();
});
