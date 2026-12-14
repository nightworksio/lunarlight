import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { quick } from '../../tools/quick.ts';
import { type Vector, failures, list } from '../../tools/vectors.ts';
import { answer } from './answer.ts';

const vectors = vectorsOf('redact');

/**
 * The vectors of size/, each up to a million values at the bound. Each is a test of its own, so
 * that each has the whole of a test's time where every mutant runs the tests, instrumented.
 */
const sized = vectors.filter(({ path }) => path.startsWith('size/'));

/**
 * Whether `vector` holds a third of a million objects at the bound and is answered. Where every
 * mutant runs the tests, instrumented, each of those takes minutes, past a test's time: the plain
 * run answers them, and there redactor.test.ts asks the same bound of a million numbers, and that
 * what a key removes is not read. A vector past the bound is refused before it is read through, and
 * is answered in both.
 */
function costly({ input, expect: expected }: Vector): boolean {
    const repeated = input['repeated'] as { value?: unknown } | undefined;
    const objects = typeof repeated?.value === 'object' && repeated.value !== null;
    const answered = typeof expected === 'object' && expected !== null && 'ok' in expected;
    return quick(false, objects && answered);
}

test('every vector but those of size/ is answered', async () => {
    expect(sized.length).toBeGreaterThan(0);
    const rest = vectors.filter((vector) => !sized.includes(vector));
    expect(rest.length + sized.length).toBe(vectors.length);
    expect(await failures(rest, answer)).toEqual([]);
});

test.each(
    sized.filter((vector) => !costly(vector)).map((vector) => [vector.path, vector] as const),
)('the vector %s is answered', async (_, vector) => {
    expect(await failures([vector], answer)).toEqual([]);
});

test('at least two hundred ordinary lines are left alone', () => {
    const ordinary = vectors.flatMap(({ input }) => list(input['lines']));
    expect(ordinary.length).toBeGreaterThanOrEqual(200);
});
