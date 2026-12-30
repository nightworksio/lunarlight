// The vectors of `vectors/unicode/`: where the grapheme clusters of a text end, and how many
// columns of a terminal it takes.
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { graphemes, width } from './answer.ts';

const all = vectorsOf('unicode');

test('every vector of the clusters is answered', async () => {
    const asked = all.filter(({ path }) => path.startsWith('graphemes/'));
    expect(asked.length).toBeGreaterThanOrEqual(50);
    expect(await failures(asked, graphemes)).toEqual([]);
});

test('every vector of the columns is answered', async () => {
    const asked = all.filter(({ path }) => path.startsWith('columns/'));
    expect(asked).toHaveLength(5);
    expect(await failures(asked, width)).toEqual([]);
});

test('every vector is of one of the two', () => {
    expect(
        all.filter(({ path }) => !path.startsWith('graphemes/') && !path.startsWith('columns/')),
    ).toEqual([]);
});

test('a vector that holds more than its text is refused', () => {
    expect(() => graphemes({ text: 'a', more: 1 })).toThrow('does not know how to answer more');
    expect(() => width({ text: 1 })).toThrow('1 is no text');
});
