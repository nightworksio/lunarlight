import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of address/, carried/, range/, key/, special/ and public/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(250);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'key', address: '::', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'range/around', address: '::', prefix: '1' })).toThrow(
        '"1" is no number',
    );
});
