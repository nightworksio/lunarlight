import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { CARRIED, cases } from './cases.ts';

test('every vector of id-token/ and json/ is answered', async () => {
    const all = cases();
    for (const part of CARRIED) {
        expect(
            all.some((vector) => vector.path.startsWith(part)),
            part,
        ).toBe(true);
    }
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'workflow' })).toThrow('no kind of case workflow');
    expect(() => answer({ kind: 'id-token', variables: {}, more: 1 })).toThrow();
});
