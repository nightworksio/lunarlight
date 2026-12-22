// A UUID written and read as the Rust crate's `uuid_text` and `uuid_bytes` write and read one.

import { expect, test } from 'vitest';

import { uuidBytes, uuidText } from '../src/index.ts';

const BYTES = Uint8Array.of(
    0x8e,
    0x03,
    0x97,
    0x8e,
    0x40,
    0xd5,
    0x43,
    0xe8,
    0xbc,
    0x93,
    0x68,
    0x94,
    0xa5,
    0x7f,
    0x93,
    0x24,
);

test('a UUID is written in lower case and read in either', () => {
    expect(uuidText(BYTES)).toBe('8e03978e-40d5-43e8-bc93-6894a57f9324');
    expect(uuidText(new Uint8Array(16))).toBe('00000000-0000-0000-0000-000000000000');
    expect(uuidText(new Uint8Array(16).fill(0xff))).toBe('ffffffff-ffff-ffff-ffff-ffffffffffff');
    expect(uuidBytes('8e03978e-40d5-43e8-bc93-6894a57f9324')).toEqual(BYTES);
    expect(uuidBytes('8E03978E-40D5-43E8-BC93-6894A57F9324')).toEqual(BYTES);
});

test('a text that is no UUID reads as nothing, and bytes that are none are refused', () => {
    for (const text of [
        '',
        '8e03978e40d543e8bc936894a57f9324',
        '8e03978e-40d5-43e8-bc93-6894a57f932g',
        '8e03978-e40d5-43e8-bc93-6894a57f9324',
        ' 8e03978e-40d5-43e8-bc93-6894a57f9324',
        '008e03978e-40d5-43e8-bc93-6894a57f9324',
        '8e03978e-40d5-43e8-bc93-6894a57f9324\n',
    ]) {
        expect(uuidBytes(text), text).toBeUndefined();
    }
    expect(() => uuidText(new Uint8Array(15))).toThrow(RangeError);
    expect(() => uuidText(new Uint8Array(17))).toThrow('a UUID is 16 bytes, and 17 are none');
});
