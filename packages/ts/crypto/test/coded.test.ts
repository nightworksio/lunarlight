// A coded body's header is read as the Rust crate's `Coded::read` reads it, each bound the crate's
// as its tables write them.
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { readCoded } from '../src/index.ts';

const SALT = tables('crypto')['SALT_LENGTH'] as number;
const FEWEST = tables('crypto')['FEWEST_RECORD_BYTES'] as number;

/** A body of `salt`, the record size `size`, the key id `a1` and the records `9, 9`. */
function body(size: number): Uint8Array<ArrayBuffer> {
    const sealed = new Uint8Array(SALT + 4 + 1 + 2 + 2).fill(7, 0, SALT);
    new DataView(sealed.buffer).setUint32(SALT, size);
    sealed.set([2, 0x61, 0x31, 9, 9], SALT + 4);
    return sealed;
}

test('a coded body is read from its header, and one cut short is not', () => {
    const sealed = body(FEWEST);
    expect(readCoded(sealed)).toEqual({
        salt: new Uint8Array(SALT).fill(7),
        coding: { recordSize: FEWEST, keyId: Uint8Array.of(0x61, 0x31) },
        records: Uint8Array.of(9, 9),
    });
    const header = SALT + 4 + 1 + 2;
    expect(readCoded(sealed.subarray(0, header))?.records).toEqual(new Uint8Array());
    for (let cut = 0; cut < header; cut += 1) {
        expect(readCoded(sealed.subarray(0, cut)), `cut at ${String(cut)}`).toBeUndefined();
    }
});

test('a record size is read whole up to 2^32 - 1, and one below the fewest bytes is refused', () => {
    expect(readCoded(body(FEWEST - 1))).toBeUndefined();
    expect(readCoded(body(0))).toBeUndefined();
    expect(readCoded(body(0xff_ff_ff_ff))?.coding.recordSize).toBe(0xff_ff_ff_ff);
});

test('what is read is a copy, which a change to the body afterwards does not reach', () => {
    const sealed = body(FEWEST);
    const read = readCoded(sealed);
    sealed.fill(0);
    expect(read?.salt).toEqual(new Uint8Array(SALT).fill(7));
    expect(read?.coding.keyId).toEqual(Uint8Array.of(0x61, 0x31));
    expect(read?.records).toEqual(Uint8Array.of(9, 9));
});
