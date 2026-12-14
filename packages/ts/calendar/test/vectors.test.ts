import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of days/, civil/, days_in/ and weekday/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(14);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'days', dates: [[2000, 1]] })).toThrow('is not 3 numbers');
    expect(() => answer({ kind: 'days_in', months: [[2000, 1, 1]] })).toThrow('is not 2 numbers');
    expect(() => answer({ kind: 'civil', days: [0], more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
