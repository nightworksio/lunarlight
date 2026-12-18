// The copies of a password the MAC key of a bundle is derived from are wiped once they are hashed:
// each one written is watched here, through the bytes package's `joined` and `sha256`.
import { expect, test, vi } from 'vitest';

import type * as bytes from '@nightworksio/lunarlight-bytes';

const seen = vi.hoisted(() => ({ joined: [] as Uint8Array[], hashed: [] as Uint8Array[] }));

vi.mock(import('@nightworksio/lunarlight-bytes'), async (original): Promise<typeof bytes> => {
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

const { macKeyOf } = await import('../src/pkcs12.ts');

test('every copy of the password, and every key but the last, is wiped once it is hashed', () => {
    // What the packages join and hash as they are loaded is none of it.
    seen.joined.length = 0;
    seen.hashed.length = 0;
    const key = macKeyOf('hunter2 é', Uint8Array.of(1, 2, 3), 3);
    expect(key).toHaveLength(32);
    expect(key.some((byte) => byte !== 0)).toBe(true);
    // The password with its two zero bytes, and the block it is hashed in: each part, and the whole.
    expect(seen.joined).toHaveLength(2 + 1 + 3 + 1);
    // The block, then the two keys hashed again: three rounds in all.
    expect(seen.hashed).toHaveLength(3);
    for (const copy of [...seen.joined, ...seen.hashed]) {
        expect(copy.length).toBeGreaterThan(0);
        expect(copy.every((byte) => byte === 0)).toBe(true);
    }
});
