import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(74);
    expect(await failures(vectors, answer, places)).toEqual([]);
});

test('a vector this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'read', keys: 'a', more: 1 })).toThrow(
        'does not know how to answer more',
    );
    const steps = [{ press: { key: 'a', code: 'KeyA', is: ['loud'] }, at_ms: 0 }];
    expect(() => answer({ kind: 'press', steps })).toThrow('loud is nothing of a press');
});
