import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';

test('every vector is answered', async () => {
    const vectors = vectorsOf('shown');
    expect(vectors.length).toBeGreaterThanOrEqual(25);
    expect(await failures(vectors, answer)).toEqual([]);
});

test('a vector that asks for both, or for something else, is refused', () => {
    expect(() => answer({ shown: ['a'], shown_lines: ['b'] })).toThrow(
        'does not know how to answer shown_lines',
    );
    expect(() => answer({ shownlines: ['a'] })).toThrow('does not know how to answer shownlines');
    expect(() => answer({ within: { columns: 1 }, shown: [] })).toThrow(
        'does not know how to answer shown',
    );
    expect(() => answer({ shown: [1] })).toThrow('1 is no text');
});
