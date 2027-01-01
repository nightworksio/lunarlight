import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of dotenv/, ini/, path/, region/, ours/ and php/ is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThanOrEqual(660);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess/what' })).toThrow('no kind of case guess/what');
    expect(() => answer({ kind: 'dotenv/read', text: 1 })).toThrow('is no text');
    expect(() => answer({ kind: 'dotenv/read', text: '', more: 1 })).toThrow(
        'does not know how to answer more',
    );
});
