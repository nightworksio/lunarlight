import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    const all = cases();
    expect(all.length).toBeGreaterThan(50);
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'line', text: 'a', offset: 0, more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'map', text: 'a', ends: 'some' })).toThrow('some is no line end');
    expect(places(new Error('no place'))).toEqual({});
});
