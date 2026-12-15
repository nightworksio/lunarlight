import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './workerd.ts';

test("every vector of a caller's own GraphQL queries, connections and batches is answered", async () => {
    expect(await failures(cases(), answer, places)).toEqual([]);
});
