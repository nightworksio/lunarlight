// How bytes are written as text, and read back as strictly as they were written.

import type { Bytes } from '@nightworksio/lunarlight-bytes';

export function hex(bytes: Uint8Array): string {
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

export function unhex(written: string): Bytes | undefined {
    if (written.length % 2 !== 0 || /[^0-9a-fA-F]/.test(written)) {
        return undefined;
    }
    return Uint8Array.from({ length: written.length / 2 }, (_, at) =>
        Number.parseInt(written.slice(2 * at, 2 * at + 2), 16),
    );
}

/** What is before and after the first `separator` in `written`, if it has one. */
export function cut(written: string, separator: string): [string, string] | undefined {
    const at = written.indexOf(separator);
    return at < 0 ? undefined : [written.slice(0, at), written.slice(at + separator.length)];
}
