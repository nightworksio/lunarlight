import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of socket is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(140);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'frames', side: 'middle', hex: '' })).toThrow('no side middle');
    expect(() => answer({ kind: 'close', code: 1000, more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
