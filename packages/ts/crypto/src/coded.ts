// A body coded in RFC 8188's `aes128gcm` as its header reads, beside the bounds of the coding: read
// here, as the Rust crate reads it beside `Coding`, so that every implementation of the ports reads
// the same header the same way.

import { ByteReader } from '@nightworksio/lunarlight-bytes';
import type { Bytes } from '@nightworksio/lunarlight-shared';

import { FEWEST_RECORD_BYTES, SALT_LENGTH } from './agreement.ts';

/**
 * How a body is coded in `aes128gcm`, beside its key: the size of each record and the id of the key,
 * both written in its header.
 */
export interface Coding {
    /** The bytes of each record, the last of which may be shorter. */
    readonly recordSize: number;
    /** What the header names the key by, at most 255 bytes. */
    readonly keyId: Bytes;
}

/**
 * A coded body as its header reads (RFC 8188, section 2.1): the salt, the record size as four bytes
 * big-endian, the length of the key id as one byte and the key id, then the records.
 */
export interface Coded {
    /** The salt its keys are derived under, {@link SALT_LENGTH} bytes. */
    readonly salt: Bytes;
    /** Its record size and the id of its key. */
    readonly coding: Coding;
    /** The records, each of the record size but the last. */
    readonly records: Bytes;
}

/** What the reader of a header throws where it is cut short, which is caught where it is read. */
class CutShort extends Error {}

/**
 * The coded body `sealed`, read from its header: nothing where the header is cut short or names a
 * record size below {@link FEWEST_RECORD_BYTES}. Whether the records open is the implementation's to
 * say. It is read from a copy, so a caller that changes `sealed` afterwards, or while it is opened,
 * changes nothing that was read.
 */
export function readCoded(sealed: Bytes): Coded | undefined {
    const reader = new ByteReader(sealed.slice(), () => {
        throw new CutShort();
    });
    try {
        const salt = reader.take(SALT_LENGTH);
        const recordSize = reader.u32();
        const keyId = reader.countedU8();
        return recordSize < FEWEST_RECORD_BYTES
            ? undefined
            : { salt, coding: { recordSize, keyId }, records: reader.left() };
    } catch {
        // The reader refuses only a header cut short, and nothing else here throws.
        return undefined;
    }
}
