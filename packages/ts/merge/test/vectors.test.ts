import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of keyed/ and text/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(117);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'keyed', base: {}, ours: {}, theirs: {}, more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'keyed', base: {}, ours: {}, theirs: {}, judge: 'whim' })).toThrow(
        'no judge whim',
    );
    expect(() =>
        answer({ kind: 'text', base: '', ours: '', theirs: '', limits: { lines: '1' } }),
    ).toThrow('"1" is no number');
});
