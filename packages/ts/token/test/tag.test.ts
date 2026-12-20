// An HMAC that comes back of another length than a SHA-256 digest keeps nothing: the code is refused
// as `crypto`, and no tag is made up in its place.
import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { Codes } from '../src/index.ts';

vi.mock('@nightworksio/lunarlight-crypto-rustcrypto', async (original) => ({
    ...(await original<object>()),
    hmac: () => Promise.resolve(new Uint8Array(31)),
}));

const key = SharedKey.of(new SecretBytes(new Uint8Array(32).fill(7), 'CODE_KEY'));

test('a tag one byte short of a digest is refused as crypto', async () => {
    const keeping = Codes.of(key).kept('sign-in', 'ada@example.test', '000042');
    await expect(keeping).rejects.toMatchObject({ kind: 'crypto' });
});
