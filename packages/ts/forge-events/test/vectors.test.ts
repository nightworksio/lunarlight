import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of a webhook delivery is answered', async () => {
    expect(await failures(cases(), answer, places)).toEqual([]);
});
