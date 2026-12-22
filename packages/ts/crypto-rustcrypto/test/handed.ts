// What the package hands WebCrypto to import, read by watching `crypto.subtle.importKey` while
// something runs: whether any key can be exported again, and whether the bytes of a secret it was
// handed were wiped once it was done.

import { hex } from '@nightworksio/lunarlight-encoding';
import { vi } from 'vitest';

/** One key handed to WebCrypto: its format and algorithm, and whether it can be exported again. */
export interface Imported {
    readonly format: string;
    readonly algorithm: string;
    readonly extractable: boolean;
    /** The bytes it was handed, as they are once the run is done, in hex. */
    readonly bytes: string;
}

/** What `run` hands WebCrypto and is handed by it. */
export interface Handed {
    /** Each key it imports, in the order it imports them. */
    readonly imported: Imported[];
    /** Each run of bits it derives, as they are once the run is done, in hex. */
    readonly derived: string[];
}

/** What `run` hands WebCrypto to import, and the bits WebCrypto derives for it, whether it ends or throws. */
export async function handed(run: () => Promise<unknown>): Promise<Handed> {
    const importKey = vi.spyOn(crypto.subtle, 'importKey');
    const deriveBits = vi.spyOn(crypto.subtle, 'deriveBits');
    try {
        await run().catch(() => undefined);
        const imported = importKey.mock.calls.map(([format, data, algorithm, extractable]) => {
            const view = data as ArrayBufferView;
            return {
                format,
                algorithm: typeof algorithm === 'string' ? algorithm : algorithm.name,
                extractable,
                bytes: hex(new Uint8Array(view.buffer, view.byteOffset, view.byteLength)),
            };
        });
        const bits = await Promise.all(
            deriveBits.mock.results.map(({ value }) => value as Promise<ArrayBuffer>),
        );
        return { imported, derived: bits.map((buffer) => hex(new Uint8Array(buffer))) };
    } finally {
        importKey.mockRestore();
        deriveBits.mockRestore();
    }
}

/** Whether `bytes`, in hex, are all zeros: wiped. */
export function wiped(bytes: string): boolean {
    return /^(?:00)*$/u.test(bytes);
}
