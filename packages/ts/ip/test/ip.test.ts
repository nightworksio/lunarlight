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
    expect(kinds).toEqual(KINDS.map((kind) => [kind, says(kind)]));
    expect(SPECIAL).toBe(source('crates/lunarlight-ip/data/special.txt'));
});

test('an address is its bytes', () => {
    const address = Address.read('192.0.2.1');
    expect([...address.bytes()]).toEqual([192, 0, 2, 1]);
    expect(address.same(Address.ofBytes(Uint8Array.of(192, 0, 2, 1)))).toBe(true);
    expect(address.same(Address.read('::ffff:192.0.2.1'))).toBe(false);
    expect(address.same(Address.read('::ffff:192.0.2.1').unmapped())).toBe(true);
    expect(address.unmapped()).toBe(address);
    // Two addresses of two families differ, whatever their first bytes.
    expect(Address.read('1.2.3.4').same(Address.read('102:304::'))).toBe(false);
    // Mapped is `::ffff:0:0/96`, and its two bytes of ones are both asked.
    expect(Address.read('::ff:102:304').unmapped().version()).toBe(6);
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
    expect((refused as IpError).name).toBe('IpError');
    // A zone is told apart where all before it is an address, and nothing after it is read.
    expect(() => Address.read('1::2%eth0')).toThrow(new IpError('zone'));
    expect(() => Address.read('1::2x%eth0')).toThrow(new IpError('address'));
    expect(() => Address.read('%eth0')).toThrow(new IpError('address'));
    // A digit of IPv4 is decimal.
    expect(() => Address.read('a.0.0.1')).toThrow(new IpError('address'));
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
    // An IPv4 address carries none, though its bytes start as 6to4's prefix.
    expect(Address.read('32.2.0.1').carried()).toBeUndefined();
    // Translated is `::ffff:0:0:0/96` and NAT64 `64:ff9b::/96`, each group of the prefix asked.
    const form = (written: string) => Address.read(written).carried()?.form;
    expect(['::ffff:0:102:304', '64:ff9b::102:304'].map(form)).toEqual(['translated', 'nat64']);
    expect(['::1:0:102:304', '64:1::102:304'].map(form)).toEqual([undefined, undefined]);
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
    // Each block is its range, its name of one word or more, and the five flags in their order.
    expect(Address.read('100.64.0.1').special()).toEqual([
        {
            range: '100.64.0.0/10',
            name: 'Shared Address Space',
            source: true,
            destination: true,
            forwardable: true,
            globallyReachable: false,
            reservedByProtocol: false,
        },
    ]);
    expect(Address.read('192.88.99.1').special()[0]).toMatchObject({
        name: 'Deprecated (6to4 Relay Anycast)',
        source: undefined,
        reservedByProtocol: undefined,
    });
    expect(
        Address.read('0.0.0.0')
            .special()
            .map(({ name }) => name),
    ).toEqual(['"This network"', '"This host on this network"']);
});

test('an address is public where no registry says otherwise and what it carries is public too', () => {
    const answer = (written: string): boolean => Address.read(written).public();
    // The widest block that refuses decides, whatever a narrower one says.
    expect(['192.0.0.9', '2001:1::1', '192.88.99.2'].map(answer)).toEqual([false, false, false]);
    expect(['192.88.99.10', '2620:4f:8000::1', '8.8.8.8'].map(answer)).toEqual([true, true, true]);
    // Multicast, and IPv6 outside 2000::/3 or within 3ff0::/12.
    expect(['224.0.0.1', '4000::1', '3ffe::1', '2000::7'].map(answer)).toEqual([
        false,
        false,
        false,
        true,
    ]);
    // A carried address decides; Teredo and IPv4-compatible never are; ISATAP is judged by both.
    expect(['::ffff:10.0.0.1', '::ffff:8.8.8.8', '2002:808:808::1'].map(answer)).toEqual([
        false,
        true,
        true,
    ]);
    expect(answer('2001:0:c058:630a::3fa7:9cf5')).toBe(false);
    expect(['::8.8.8.8', '::1.2.3.4', '::127.0.0.1', '::2', '::1:0'].map(answer)).toEqual([
        false,
        false,
        false,
        false,
        false,
    ]);
    expect(
        ['2000::5efe:192.168.0.1', '2000::5efe:192.88.99.10', 'fd00::5efe:192.88.99.10'].map(
            answer,
        ),
    ).toEqual([false, true, false]);
});

test('the ranges that are not public are listed once, in order, and are what an address is judged by', () => {
    const ranges = Range.notPublic();
    expect(ranges.map((range) => range.toString())).toEqual([
        '0.0.0.0/8',
        '10.0.0.0/8',
        '100.64.0.0/10',
        '127.0.0.0/8',
        '169.254.0.0/16',
        '172.16.0.0/12',
        '192.0.0.0/24',
        '192.0.2.0/24',
        '192.88.99.2/32',
        '192.168.0.0/16',
        '198.18.0.0/15',
        '198.51.100.0/24',
        '203.0.113.0/24',
        '224.0.0.0/4',
        '240.0.0.0/4',
        '::/3',
        '2001::/23',
        '2001:db8::/32',
        '3ff0::/12',
        '4000::/2',
        '8000::/1',
    ]);
    const ends = ranges.flatMap((range) => [range.first(), range.last()]);
    expect(ends.filter((address) => address.public())).toEqual([]);
    // A list handed out is the caller's own.
    ranges.length = 0;
    expect(Range.notPublic()).toHaveLength(21);
});

test('a text longer than any address is refused by its length in UTF-8', () => {
    expect(() => Address.read('é'.repeat(23))).toThrow(new IpError('too_long'));
    expect(() => Address.read('é'.repeat(22))).toThrow(new IpError('address'));
    expect(() => Range.read('x'.repeat(1 << 20))).toThrow(new IpError('too_long'));
});
