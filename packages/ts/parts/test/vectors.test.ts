import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(84);
    expect(await failures(vectors, answer, places)).toEqual([]);
});

test('a vector this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'id', of: 'l', keys: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
    const leaving = { kind: 'leaving', steps: [{ jump: 1 }] };
    expect(() => answer(leaving)).toThrow('no step jump');
});
