import { SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    IdempotencyKey,
    IdempotencyKeyError,
    idempotent,
    repeats,
    uuidBytes,
    uuidText,
} from '../src/index.ts';

test('a key is shown as written, and refused where it goes wrong', () => {
    const key = IdempotencyKey.new('order 17');
    expect([String(key), JSON.stringify(key)]).toEqual(['order 17', '"order 17"']);
    expect(() => IdempotencyKey.new('a b ')).toThrow(new IdempotencyKeyError('character', 3));
    expect(() => IdempotencyKey.new('é'.repeat(128))).toThrow(
        expect.objectContaining({ kind: 'too_long', at: 255 }),
    );
    expect(() => IdempotencyKey.new('')).toThrow('an idempotency key is not empty, at byte 0');
});

test('a request carries its key once and may be sent again', () => {
    const request = {
        method: 'POST',
        url: SecretText.of('https://api.example/charges'),
        headers: [
            ['idempotency-key', SecretText.of('old')],
            ['Accept', SecretText.of('application/json')],
        ] as const,
        body: undefined,
        mostBytes: 1,
    };
    expect(repeats(request)).toBe(false);
    const keyed = idempotent(request, IdempotencyKey.new('try-1'));
    expect(repeats(keyed)).toBe(true);
    expect(keyed.headers.map(([name, value]) => [name, value.expose()])).toEqual([
        ['Accept', 'application/json'],
        ['Idempotency-Key', 'try-1'],
    ]);
    expect([keyed.method, keyed.url.expose(), keyed.mostBytes]).toEqual([
        'POST',
        'https://api.example/charges',
        1,
    ]);
});

test('a key that starts with a quote is refused, so every key reads back as written', () => {
    expect(() => IdempotencyKey.new('"abc"')).toThrow(new IdempotencyKeyError('character', 0));
    const key = IdempotencyKey.new('a"b"');
    expect(IdempotencyKey.read([['Idempotency-Key', String(key)]])?.asStr()).toBe('a"b"');
    expect(IdempotencyKey.read([['Idempotency-Key', '"a\\"b"']])?.asStr()).toBe('a"b');
    expect(IdempotencyKey.read([['Idempotency-Key', '"\\"abc\\""']])).toBeUndefined();
});

test('a quoted value of any length is read without running out of stack', () => {
    const long = `"${'a\\"'.repeat(4_000_000)}"`;
    expect(IdempotencyKey.read([['Idempotency-Key', long]])).toBeUndefined();
    expect(IdempotencyKey.read([['Idempotency-Key', '"ab\\']])).toBeUndefined();
});

test('a random key is a version 4 UUID of the bytes drawn, which are left as they were', () => {
    const drawn = new Uint8Array(16).fill(0xff);
    expect(IdempotencyKey.fromRandom(drawn).asStr()).toBe('ffffffff-ffff-4fff-bfff-ffffffffffff');
    expect(drawn).toEqual(new Uint8Array(16).fill(0xff));
    expect(IdempotencyKey.fromRandom(new Uint8Array(16)).asStr()).toBe(
        '00000000-0000-4000-8000-000000000000',
    );
    expect(() => IdempotencyKey.fromRandom(new Uint8Array(15))).toThrow(RangeError);
    // Too few to hold the version's byte or the variant's.
    expect(() => IdempotencyKey.fromRandom(new Uint8Array(4))).toThrow(RangeError);
});

test('a UUID is written in lower case and read back in either, as the crate does', () => {
    const bytes = uuidBytes('8E03978E-40D5-43E8-BC93-6894A57F9324');
    expect(bytes === undefined ? undefined : uuidText(bytes)).toBe(
        '8e03978e-40d5-43e8-bc93-6894a57f9324',
    );
});

test('a fault says what is wrong in a sentence of its own', () => {
    const long = new IdempotencyKeyError('too_long', 255);
    expect([long.name, long.message]).toEqual([
        'IdempotencyKeyError',
        'an idempotency key is at most 255 bytes, at byte 255',
    ]);
    expect(new IdempotencyKeyError('character', 0).message).toBe(
        'an idempotency key is printable ASCII and spaces, with no space at an end and no `"` first, at byte 0',
    );
});

test('a quoted key is read with its escapes undone, and refused where its quote is not closed at its end', () => {
    const read = (value: string) => IdempotencyKey.read([['Idempotency-Key', value]])?.asStr();
    expect(read('"a\\"b\\\\c"')).toBe('a"b\\c');
    expect(read('"a\\"')).toBeUndefined();
    expect(read('"a"b"')).toBeUndefined();
    expect(read('"a\\b"')).toBeUndefined();
    expect(read('"a')).toBeUndefined();
    expect(read('"')).toBeUndefined();
});
