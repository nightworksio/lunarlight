// How bytes are written as text, and read back as strictly as they were written.

import type { Bytes } from '@nightworksio/lunarlight-bytes';

export function unhex(written: string): Bytes | undefined {
    if (written.length % 2 !== 0 || /[^0-9a-fA-F]/.test(written)) {
        return undefined;
    }
    return Uint8Array.from({ length: written.length / 2 }, (_, at) =>
        Number.parseInt(written.slice(2 * at, 2 * at + 2), 16),
    );
}
