import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './cases.ts';

test('every vector of the parts this package carries is answered', async () => {
    const all = cases();
    const kinds = new Set(all.map((vector) => vector.path.split('/')[0]));
    expect(kinds).toEqual(
        new Set([
            'id-token',
            'json',
            'annotation',
            'mask',
            'output',
            'inert',
            'continuing',
            'log',
            'inline',
            'summary',
        ]),
    );
    expect(await failures(all, answer, places)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'workflow' })).toThrow('no kind of case workflow');
    expect(() => answer({ kind: 'id-token', variables: {}, more: 1 })).toThrow(
        'this runner does not know how to answer more',
    );
});
