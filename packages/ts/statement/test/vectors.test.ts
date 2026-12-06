// Every vector, answered by this package's own reader.
import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { held } from './files.ts';

test('every vector is answered by the reader of this package', async () => {
    expect(await failures(held().vectors, answer)).toEqual([]);
});
