import { joined, sha256, utf8 } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import { expect, test } from 'vitest';

import { DIGEST_LENGTH, Digest, type Framing, Parts, bucket, rollout } from '../src/index.ts';

// Held to the answers the Rust crate's unit tests hold it to; the shared vectors hold the rest.

const FRAMINGS: readonly Framing[] = ['netstring', 'little_endian', 'big_endian'];

function digest(framing: Framing, tag: string, parts: readonly string[]): Digest {
    const digest = new Parts(framing, tag);
    for (const part of parts) {
        digest.part(part);
    }
    return digest.digest();
}

function bytes(...values: number[]): Uint8Array {
    return Uint8Array.from(values);
}

test('a netstring is its length in decimal, its bytes and a comma', () => {
    expect(
        digest('netstring', 'lunarlight-doctor/fingerprint/1', [
            'doctor',
            'a',
            '',
            'fine',
            '0',
        ]).hex(),
    ).toBe('a719384987db054d7d47384ad0be46af75965c1437f72fc114a07481f5d2c3ed');
    expect(new Parts('netstring', 'tag').part(bytes(0xff)).part('é').digest().bytes()).toEqual(
        sha256(joined([utf8('3:tag,1:'), bytes(0xff), utf8(',2:é,')])),
    );
});

test('a fixed length is eight bytes in the order its framing names', () => {
    const part = joined([bytes(0xff), utf8('bytes')]);
    expect(new Parts('little_endian', 'tag').part(part).digest().bytes()).toEqual(
        sha256(
            joined([
                bytes(3, 0, 0, 0, 0, 0, 0, 0),
                utf8('tag'),
                bytes(6, 0, 0, 0, 0, 0, 0, 0),
                part,
            ]),
        ),
    );
    expect(new Parts('big_endian', 'tag').part(part).digest().bytes()).toEqual(
        sha256(
            joined([
                bytes(0, 0, 0, 0, 0, 0, 0, 3),
                utf8('tag'),
                bytes(0, 0, 0, 0, 0, 0, 0, 6),
                part,
            ]),
        ),
    );
    // A length past one byte is written in both its bytes.
    const long = new Uint8Array(300);
    expect(new Parts('little_endian', '').part(long).digest().bytes()).toEqual(
        sha256(joined([new Uint8Array(8), bytes(44, 1, 0, 0, 0, 0, 0, 0), long])),
    );
    expect(new Parts('big_endian', '').part(long).digest().bytes()).toEqual(
        sha256(joined([new Uint8Array(8), bytes(0, 0, 0, 0, 0, 0, 1, 44), long])),
    );
});

test('no two lists of parts are the same bytes', () => {
    const lists: readonly (readonly [string, readonly string[]])[] = [
        ['t', ['ab', 'c']],
        ['t', ['a', 'bc']],
        ['t', ['abc']],
        ['t', ['a:', '']],
        ['t', ['a', ':']],
        ['t', []],
        ['t', ['']],
        ['ta', ['bc']],
    ];
    for (const framing of FRAMINGS) {
        const digests = new Set(lists.map(([tag, parts]) => digest(framing, tag, parts).hex()));
        expect(digests.size, framing).toBe(lists.length);
    }
});

test('a digest is written whole or half, and stays open for more parts', () => {
    const whole = '000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f';
    const kept = new Digest(Uint8Array.from({ length: DIGEST_LENGTH }, (_, at) => at));
    expect(kept.hex()).toBe(whole);
    expect(kept.halfHex()).toBe(whole.slice(0, 32));
    expect(String(kept)).toBe(whole);
    expect(hex(kept.bytes())).toBe(whole);
    kept.bytes().fill(0);
    expect(kept.hex()).toBe(whole);
    const parts = new Parts('big_endian', 'tag');
    const first = parts.digest().hex();
    expect(parts.digest().hex()).toBe(first);
    expect(parts.part('more').digest().hex()).not.toBe(first);
    // Many parts, each digest asked for after one more, hashed as they come and not kept.
    const many = new Parts('netstring', 'tag');
    const part = new Uint8Array(100);
    for (let at = 0; at < 20_000; at++) {
        many.part(part).digest();
    }
    part.fill(1);
    const again = new Parts('netstring', 'tag');
    for (let at = 0; at < 20_000; at++) {
        again.part(new Uint8Array(100));
    }
    expect(many.digest().hex()).toBe(again.digest().hex());
    expect(() => new Digest(new Uint8Array(31))).toThrow(
        new RangeError('a digest is 32 bytes, not 31'),
    );
    expect(() => new Digest(new Uint8Array(33))).toThrow(
        new RangeError('a digest is 32 bytes, not 33'),
    );
});

test('the parts are not shown', () => {
    const parts = new Parts('big_endian', 'tag').part('someone@example.com');
    expect(JSON.stringify(parts)).toBe('{}');
    expect(Object.keys(parts)).toEqual([]);
});

test('a bucket is the first word below the limit by its remainder', () => {
    // Worked out by Python's hashlib and the rule, outside every implementation.
    for (const [count, expected] of [
        [1, 0],
        [2, 1],
        [3, 0],
        [7, 4],
        [100, 31],
        [4294967295, 871198731],
    ] as const) {
        expect(bucket('checkout', 'user-1', count), String(count)).toBe(expected);
    }
});

test('a digest whose eight words are past the limit is hashed again', () => {
    const half = 2 ** 31 + 1;
    expect(bucket('checkout', 'subject-26', half)).toBe(830934361);
    expect(bucket('checkout', 'subject-9765', half)).toBe(1045482566);
    const past = new Uint8Array(32).fill(0xff);
    expect(new Digest(past).bucket(half)).toBe(new Digest(sha256(past)).bucket(half));
    const below = new Uint8Array(32);
    for (let at = 0; at < 32; at += 4) {
        below.set(bytes(0x80, 0, 0, at < 28 ? 1 : 0), at);
    }
    expect(new Digest(below).bucket(half)).toBe(2 ** 31);
});

test('a count of buckets is a whole number from 1 to 4294967295', () => {
    const digest = new Digest(
        new Uint8Array(32).fill(0xff).map((byte, at) => (at % 4 === 3 ? 0xfe : byte)),
    );
    expect(digest.bucket(1)).toBe(0);
    expect(digest.bucket(4294967295)).toBe(4294967294);
    for (const count of [0, -1, 4294967296, 1.5, Number.NaN]) {
        expect(() => digest.bucket(count)).toThrow(
            new RangeError(`a count of buckets is from 1 to 4294967295, not ${count}`),
        );
    }
});

test('every bucket is as likely as every other', () => {
    const seen = [0, 0, 0];
    for (let subject = 0; subject < 3000; subject++) {
        const at = bucket('spread', String(subject), 3);
        seen[at] = (seen[at] ?? 0) + 1;
    }
    for (const had of seen) {
        expect(had).toBeGreaterThan(900);
        expect(had).toBeLessThan(1100);
    }
});

test('a rollout only adds subjects as its share rises', () => {
    // `user-1`'s place in `new-search` is 26.
    expect(rollout('new-search', 'user-1', 0)).toBe(false);
    expect(rollout('new-search', 'user-1', 26)).toBe(false);
    expect(rollout('new-search', 'user-1', 27)).toBe(true);
    expect(rollout('new-search', 'user-1', 100)).toBe(true);
    expect(rollout('new-search', 'user-1', 1000)).toBe(true);
    for (const percent of [-1, 0.5]) {
        expect(() => rollout('new-search', 'user-1', percent)).toThrow(
            new RangeError(`a share is a whole percent from 0, not ${percent}`),
        );
    }
});

test('a rollout and an experiment of one name are apart', () => {
    let both = 0;
    for (let subject = 0; subject < 1000; subject++) {
        if (bucket('same', `user-${subject}`, 2) === 0 && rollout('same', `user-${subject}`, 50)) {
            both++;
        }
    }
    expect(both).toBeGreaterThan(200);
    expect(both).toBeLessThan(300);
});

test('an untagged digest is its parts alone', () => {
    expect(Parts.untagged('little_endian').part('ab').part('c').digest().bytes()).toEqual(
        sha256(
            joined([
                bytes(2, 0, 0, 0, 0, 0, 0, 0),
                utf8('ab'),
                bytes(1, 0, 0, 0, 0, 0, 0, 0),
                utf8('c'),
            ]),
        ),
    );
    expect(Parts.untagged('netstring').part('tag').digest().hex()).toBe(
        new Parts('netstring', 'tag').digest().hex(),
    );
    expect(Parts.untagged('big_endian').digest().hex()).toBe(
        new Parts('big_endian', null).digest().hex(),
    );
});

test('a digest of bytes is their SHA-256', () => {
    expect(Digest.of('abc').hex()).toBe(
        'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
    );
    expect(Digest.of(new Uint8Array()).hex()).toBe(
        'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
    );
});
