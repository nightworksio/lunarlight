// The vectors of `vectors/unicode/`: where the grapheme clusters of a text end, and how many
// columns of a terminal it takes.
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { graphemes, width } from './answer.ts';

/** What answers each kind of case, by the directory its place begins with. */
const ANSWERS: Readonly<Record<string, typeof graphemes | typeof width>> = {
    graphemes,
    columns: width,
};

const all = vectorsOf('unicode');
const kindOf = ({ path }: { readonly path: string }): string => path.slice(0, path.indexOf('/'));

test('every vector is of a kind that is answered', () => {
    expect(new Set(all.map(kindOf))).toEqual(new Set(Object.keys(ANSWERS)));
});

test.each(Object.entries(ANSWERS))('every vector of %s is answered', async (kind, answer) => {
    const asked = all.filter((vector) => kindOf(vector) === kind);
    expect(await failures(asked, answer)).toEqual([]);
});

test('no vector is lost', () => {
    const counted = (kind: string): number =>
        all.filter((vector) => kindOf(vector) === kind).length;
    expect(counted('graphemes')).toBeGreaterThanOrEqual(50);
    expect(counted('columns')).toBe(5);
});

test('a vector that holds more than its text is refused', () => {
    expect(() => graphemes({ text: 'a', more: 1 })).toThrow('does not know how to answer more');
    expect(() => width({ text: 1 })).toThrow('1 is no text');
});
