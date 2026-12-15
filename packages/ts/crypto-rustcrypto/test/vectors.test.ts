import { expect, test } from 'vitest';

import { failures } from '../../tools/vectors.ts';
import { SIGNATURES, answer } from './answer.ts';
import { cases } from './workerd.ts';

test('every case of sign/, verify/, vapid/token/, x509/chain/, x509/make/, pkcs12/, drawn/, x5c/, hmac/ and hmac-holds/ and every case of the agreement, the sealed values, the push messages and the coding is answered', async () => {
    const vectors = cases();
    for (const part of [
        ...SIGNATURES,
        'agree/',
        'agreement-public/',
        'seal/',
        'open/',
        'push-seal/',
        'push-open/',
        'coded-seal/',
        'coded-open/',
        'x509/make/',
        'pkcs12/',
        'drawn/',
        'hmac/',
        'hmac-holds/',
    ]) {
        expect(vectors.some(({ path }) => path.startsWith(part))).toBe(true);
    }
    expect(await failures(vectors, answer)).toEqual([]);
});

test('a case of a kind this package does not answer is refused', async () => {
    for (const path of ['box-seal/a-value', 'box-open/a-value', 'key/takes/of-1024-bits']) {
        await expect(answer({ case: path })).rejects.toThrow(RangeError);
    }
});
