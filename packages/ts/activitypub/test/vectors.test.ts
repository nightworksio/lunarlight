// Every vector, answered by this package.
import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';

test('every vector is answered', async () => {
    expect(await failures(cases(), answer)).toEqual([]);
});
