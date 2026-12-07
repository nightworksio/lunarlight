import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every Ed25519 case of verify/ is answered', async () => {
    const vectors = cases();
    for (const part of ['verify/ed25519/', 'verify/eddsa']) {
        expect(vectors.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(vectors, answer)).toEqual([]);
});
