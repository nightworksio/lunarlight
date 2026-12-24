import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(120);
    expect(await failures(all, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'edits', one: 'a', other: 'b', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'words', text: 'a', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'casing', text: 1 })).toThrow('1 is no text');
    expect(() => answer({ kind: 'budget', name: 'a', budget: { fewest: '1' } })).toThrow(
        '"1" is no number',
    );
});
