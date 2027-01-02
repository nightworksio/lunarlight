// The vectors of `vectors/unicode/`: where the grapheme clusters of a text end, and how many
// columns of a terminal it takes.
import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, graphemes, width } from './answer.ts';
import { cases } from './workerd.ts';

const all = cases();

test('every vector is answered', async () => {
    expect(await failures(all, answer)).toEqual([]);
    expect(() => answer({ kind: 'guess', text: 'a' })).toThrow('no kind of case guess');
});

test('no vector is lost', () => {
    const counted = (kind: string): number =>
        all.filter(({ input }) => input['kind'] === kind).length;
    expect(counted('graphemes')).toBeGreaterThanOrEqual(50);
    expect(counted('columns')).toBe(5);
});

test('a vector that holds more than its text is refused', () => {
    expect(() => graphemes({ text: 'a', more: 1 })).toThrow('does not know how to answer more');
    expect(() => width({ text: 1 })).toThrow('1 is no text');
});
