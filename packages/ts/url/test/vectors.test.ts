import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(47);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'shown', urls: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
    const runs = [{ from: 'the_host', to: null }];
    expect(() => answer({ kind: 'slice', url: 'a:b', runs })).toThrow('the_host is no place');
    expect(() => answer({ kind: 'origin', pairs: [['a:b']] })).toThrow('a pair holds two URLs');
});
