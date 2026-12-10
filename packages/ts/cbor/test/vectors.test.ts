import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of read/ and prefix/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(180);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess', hex: '00' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'read', hex: '00', more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
