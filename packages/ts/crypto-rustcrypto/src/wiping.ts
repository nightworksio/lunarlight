// The copies of a secret's bytes that are handed out to be used once, and wiped once they are.

import type { Bytes } from '@nightworksio/lunarlight-shared';

/** What `use` makes of the copy of a secret `bytes`, which is wiped once it is done. */
export async function withBytes<T>(
    bytes: Bytes,
    use: (bytes: Bytes) => T | Promise<T>,
): Promise<T> {
    try {
        return await use(bytes);
    } finally {
        bytes.fill(0);
    }
}
