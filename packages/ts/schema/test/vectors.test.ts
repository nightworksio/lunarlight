import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of suite/, read/, check/, format/, model/ and compare/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(253);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'read', documents: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'read', documents: [['', '{}']], limits: { work: '1' } })).toThrow(
        '"1" is no number',
    );
    expect(places(new Error('not a refusal'))).toEqual({});
});
