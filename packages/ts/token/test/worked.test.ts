// The HMAC a TOTP code is worked out from is wiped once the code is read from it: what is kept of
// it, past the code, is no more than the code.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { hmac } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { expect, test, vi } from 'vitest';

import { Totp } from '../src/index.ts';

vi.mock('@nightworksio/lunarlight-crypto-rustcrypto', async (original) => {
    const own = await original<typeof import('@nightworksio/lunarlight-crypto-rustcrypto')>();
    return { ...own, hmac: vi.fn(own.hmac) };
});

test('the tag of each step is wiped once its code is read', async () => {
    const totp = Totp.fromBase32('GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ').digits(8);
    expect((await totp.code(1)).expose()).toBe('94287082');
    expect(await totp.check(new StoppedClock(new Date(59_000)), '94287082')).toBe(1);
    const tags = await Promise.all(
        vi.mocked(hmac).mock.results.map(({ value }) => value as Promise<Uint8Array>),
    );
    expect(tags).toHaveLength(4);
    for (const tag of tags) {
        expect([...tag]).toEqual(new Array<number>(20).fill(0));
    }
});
