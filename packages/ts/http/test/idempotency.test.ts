import { SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { IdempotencyKey, IdempotencyKeyError, idempotent, repeats } from '../src/index.ts';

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
        url: 'https://api.example/charges',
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
    expect([keyed.method, keyed.url, keyed.mostBytes]).toEqual([
        'POST',
        'https://api.example/charges',
        1,
    ]);
});
