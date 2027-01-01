import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer, places } from './answer.ts';
import { cases } from './workerd.ts';

test('every vector of date/, date-write/, mail-date/, retry-after/, structured/dictionary/, host/, resolve/, base/, rate-limit/, refusal/, announced/, link/, next/, percent/, media/, cookie/, idempotency/, unanswered/, call/, authorization/, credential/, target/, form/, multipart/, poll/read/, proxy/, range/, received/, local/, session/, token/, segment/, coding/, bound/, quota/, retirement/, security/, cache-control/, entity-tag/ and conditions/ is answered', async () => {
    const vectors = cases();
    expect(vectors.length).toBeGreaterThanOrEqual(200);
    expect(await failures(vectors, answer, places)).toEqual([]);
});
