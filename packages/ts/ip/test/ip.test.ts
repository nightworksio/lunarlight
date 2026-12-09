// What the vectors do not ask: the API around the answers, the edges between them, and that the
// bounds, the words and the registries are the Rust crate's.
import { expect, test } from 'vitest';

import { source, tables } from '../../tools/files.ts';
import {
    Address,
    IpError,
    KEY_PREFIX_V6,
    KINDS,
    MOST_ADDRESS_BYTES,
    MOST_RANGE_BYTES,
    Range,
    SPECIAL,
    says,
} from '../src/index.ts';

test("the bounds, the kinds and the registries are the crate's own", () => {
    const { KINDS: kinds, ...bounds } = tables('ip');
    expect(bounds).toEqual({
        KEY_PREFIX_V6,
        MOST_ADDRESS_BYTES,
        MOST_RANGE_BYTES,
    });
    expect(kinds).toEqual(KINDS);
    expect(SPECIAL).toBe(source('crates/lunarlight-ip/data/special.txt'));
});

test('an address is its bytes', () => {
    const address = Address.read('192.0.2.1');
    expect([...address.bytes()]).toEqual([192, 0, 2, 1]);
    expect(address.same(Address.ofBytes(Uint8Array.of(192, 0, 2, 1)))).toBe(true);
    expect(address.same(Address.read('::ffff:192.0.2.1'))).toBe(false);
    expect(address.same(Address.read('::ffff:192.0.2.1').unmapped())).toBe(true);
    expect(address.unmapped()).toBe(address);
    expect(Address.ofBytes(new Uint8Array(16)).toString()).toBe('::');
    expect(() => Address.ofBytes(new Uint8Array(3))).toThrow(new IpError('address'));
});

test('a refusal says its kind and nothing of the text', () => {
    const refused = (() => {
        try {
            Address.read('fe80::1%secret');
        } catch (error) {
            return error;
        }
        return undefined;
    })();
    expect(refused).toBeInstanceOf(IpError);
    expect((refused as IpError).kind).toBe('zone');
    expect((refused as IpError).message).toBe(says('zone'));
    expect((refused as IpError).message).not.toContain('secret');
});

test('a range is around an address', () => {
    const range = Range.around(Address.read('2001:db8:1:2:3:4:5:6'), 64);
    expect([range.first().toString(), range.last().toString(), range.prefix()]).toEqual([
        '2001:db8:1:2::',
        '2001:db8:1:2:ffff:ffff:ffff:ffff',
        64,
    ]);
    expect(() => Range.around(Address.read('192.0.2.1'), -1)).toThrow(new IpError('prefix'));
    expect(() => Range.around(Address.read('192.0.2.1'), 1.5)).toThrow(new IpError('prefix'));
});

test('an address says what it carries and which blocks hold it', () => {
    expect(Address.read('192.0.2.1').carried()).toBeUndefined();
    const teredo = Address.read('2001:0:4136:e378:8000:63bf:3fff:fdd2').carried();
    expect([teredo?.form, teredo?.ipv4.toString(), teredo?.server?.toString()]).toEqual([
        'teredo',
        '192.0.2.45',
        '65.54.227.120',
    ]);
    const blocks = Address.read('192.0.0.9').special();
    expect(blocks.map(({ range }) => range)).toEqual(['192.0.0.0/24', '192.0.0.9/32']);
    expect(blocks[1]?.globallyReachable).toBe(true);
    expect(Address.read('8.8.8.8').special()).toEqual([]);
});

test('a text longer than any address is refused by its length in UTF-8', () => {
    expect(() => Address.read('é'.repeat(23))).toThrow(new IpError('too_long'));
    expect(() => Address.read('é'.repeat(22))).toThrow(new IpError('address'));
    expect(() => Range.read('x'.repeat(1 << 20))).toThrow(new IpError('too_long'));
});
