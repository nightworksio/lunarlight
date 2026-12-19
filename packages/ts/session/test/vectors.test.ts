import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of id/, key/, standing/ and site/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(56);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'id', drawn: 1 })).toThrow('is no text');
    expect(() => answer({ kind: 'key', presented: '', more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
