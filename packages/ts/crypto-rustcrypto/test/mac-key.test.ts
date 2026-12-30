// The copies of a password the key of a bundle is derived from are wiped once they are hashed: each
// one written is watched here, through the shared package's `joined` and `sha256`.
import { expect, test, vi } from 'vitest';

import type * as bytes from '@nightworksio/lunarlight-shared';

const seen = vi.hoisted(() => ({ joined: [] as Uint8Array[], hashed: [] as Uint8Array[] }));

vi.mock(import('@nightworksio/lunarlight-shared'), async (original): Promise<typeof bytes> => {
    const real = await original();
    return {
        ...real,
        joined: (parts) => {
            const whole = real.joined(parts);
            seen.joined.push(...parts, whole);
            return whole;
        },
        sha256: (given) => {
            seen.hashed.push(given);
            return real.sha256(given);
        },
    };
});

const { derived } = await import('../src/pkcs12/derive.ts');

test('every copy of the password, and every key but the last, is wiped once it is hashed', async () => {
    // What the packages join and hash as they are loaded is none of it.
    seen.joined.length = 0;
    seen.hashed.length = 0;
    const key = await derived('SHA-256', 'mac', 'hunter2 é', Uint8Array.of(1, 2, 3), 3, 32);
    expect(key).toHaveLength(32);
    expect(key.some((byte) => byte !== 0)).toBe(true);
    // The password with its two zero bytes; the salt and the password repeated; the block of the
    // identifier before both; and the hashes, one here. The salt and the identifier are no secret.
    const [salt, identifier] = [3, 6];
    expect(seen.joined).toHaveLength(3 + 3 + 3 + 2);
    // The block, then the two keys hashed again: three rounds in all.
    expect(seen.hashed).toHaveLength(3);
    const secret = seen.joined.filter((_, at) => at !== salt && at !== identifier);
    for (const copy of [...secret, ...seen.hashed]) {
        expect(copy.length).toBeGreaterThan(0);
        expect(copy.every((byte) => byte === 0)).toBe(true);
    }
});
