import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of the calls of pull requests and the merge queue is answered', async () => {
    expect(await failures(cases(), answer, places)).toEqual([]);
});
