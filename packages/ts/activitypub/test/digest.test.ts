import { utf8 } from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';
import { expect, test } from 'vitest';

import { checkContentDigest, checkDigest, digest, digestField } from '../src/digest.ts';

// Held to how each digest of a body is checked; the shared vectors hold the rest.

const BODY = utf8('{"type":"Follow"}');
const WRONG = base64(new Uint8Array(32));

test('every digest of the Digest header is checked, each trimmed of its space', async () => {
    const right = await digestField('sha-256', BODY);
    const wide = await digestField('sha-512', BODY);
    const check = async (field: string): Promise<unknown> =>
        (await checkDigest(field, BODY, 4096))?.reason;
    expect(await check(`x=1,  ${right}`)).toBeUndefined();
    expect(await check(`=abc, ${right}`)).toBeUndefined();
    expect(await check(`x=1, SHA-256=${WRONG}`)).toBe('digest_mismatch');
    expect(await check(`${right}, SHA-512=${WRONG}`)).toBe('digest_mismatch');
    expect(await check(`${right}, ${wide}`)).toBeUndefined();
    expect(await check('abc')).toBe('digest_malformed');
});

test('every digest of the Content-Digest header is checked', async () => {
    const right = base64(await digest('sha-256', BODY));
    const check = async (field: string): Promise<unknown> =>
        (await checkContentDigest(field, BODY, 4096))?.reason;
    expect(await check(`sha-256=:${right}:`)).toBeUndefined();
    expect(await check(`sha-256=:${right}:, sha-512=:${WRONG}:`)).toBe('digest_mismatch');
});
