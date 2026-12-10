// An AAGUID written as the text of a UUID, in lower case.

import { hex } from '@nightworksio/lunarlight-bytes';

/** Where the text of a UUID has its hyphens. */
const UUID = /^([0-9a-f]{8})-([0-9a-f]{4})-([0-9a-f]{4})-([0-9a-f]{4})-([0-9a-f]{12})$/u;

/** The AAGUID `bytes` as the text of a UUID, in lower case. */
export function uuid(bytes: Uint8Array): string {
    const digits = hex(bytes);
    return `${digits.slice(0, 8)}-${digits.slice(8, 12)}-${digits.slice(12, 16)}-${digits.slice(16, 20)}-${digits.slice(20)}`;
}

/** The AAGUID the text of a UUID in lower case writes, or nothing where it is not one. */
export function fromUuid(text: string): Uint8Array<ArrayBuffer> | undefined {
    const parts = UUID.exec(text);
    if (parts === null) {
        return undefined;
    }
    const digits = parts.slice(1).join('');
    return Uint8Array.from({ length: 16 }, (_, at) =>
        Number.parseInt(digits.slice(at * 2, at * 2 + 2), 16),
    );
}
