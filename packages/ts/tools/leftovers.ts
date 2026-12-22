// What a piece of work leaves in memory: the buffers it made that are not all zeros once it is done.

import { hex } from '@nightworksio/lunarlight-encoding';
import { vi } from 'vitest';

/**
 * The bytes of each buffer `run` makes that are not all zeros once it returns, in the order they
 * were made: what it leaves for the collector to find. Each typed array it makes, and so each one
 * made by slicing one of those, is a `Uint8Array` of the kind made here while it runs.
 */
export function leftovers(run: () => void): string[] {
    const made: Uint8Array[] = [];
    class Watched extends Uint8Array {
        constructor(...given: [ArrayBuffer, number?, number?]) {
            super(...given);
            made.push(this);
        }
    }
    vi.stubGlobal('Uint8Array', Watched);
    try {
        run();
    } finally {
        vi.unstubAllGlobals();
    }
    return [...new Set(made.map(({ buffer }) => buffer))]
        .map((buffer) => new Uint8Array(buffer))
        .filter((held) => held.some((byte) => byte !== 0))
        .map((held) => hex(held));
}
