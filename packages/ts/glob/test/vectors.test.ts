import { expect, test } from 'vitest';

import { quick } from '../../tools/quick.ts';
import { type Vector, failures } from '../../tools/vectors.ts';
import { MOST_BYTES } from '../src/index.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

const all = cases();

/**
 * Whether `vector` is of a glob past a quarter of the longest. Where every mutant runs the tests,
 * instrumented, one of the longest takes a minute against its paths, near a test's time: the plain
 * run answers it, and glob.test.ts reads and refuses globs at the bound there.
 */
function costly({ input }: Vector): boolean {
    const glob = input['glob'];
    return quick(false, typeof glob === 'string' && glob.length > MOST_BYTES / 4);
}

/** The directories of vectors/glob/, each the vectors of a test of its own. */
const DIRECTORIES = [...new Set(all.map(({ path }) => path.slice(0, path.indexOf('/'))))];

test('the vectors of match/, characters/, overlap/, begins/, below/, kept/, captures/, fill/ and word/ are read', () => {
    expect(all.length).toBeGreaterThanOrEqual(170);
    expect([...DIRECTORIES].sort()).toEqual([
        'begins',
        'below',
        'captures',
        'characters',
        'fill',
        'kept',
        'match',
        'overlap',
        'word',
    ]);
});

test.each(DIRECTORIES)('every vector of %s/ is answered', async (directory) => {
    const vectors = all.filter(
        (vector) => vector.path.startsWith(`${directory}/`) && !costly(vector),
    );
    expect(vectors.length).toBeGreaterThan(0);
    expect(await failures(vectors, answer)).toEqual([]);
});

test('an input this runner does not know is refused', () => {
    expect(() => answer({ kind: 'guess' })).toThrow('no kind of case guess');
    expect(() => answer({ kind: 'match', glob: '*', paths: [], more: 1 })).toThrow(
        'does not know how to answer more',
    );
    expect(() => answer({ kind: 'match', glob: '*', paths: [], deep: 'yes' })).toThrow(
        '"yes" is no yes or no',
    );
    expect(() => answer({ kind: 'overlap', globs: ['*'] })).toThrow('an overlap is of two globs');
    expect(() =>
        answer({
            kind: 'captures',
            glob: '{s}',
            slots: true,
            paths: ['a'],
            accepts: { s: { more: 1 } },
        }),
    ).toThrow('does not know how to answer more');
});
