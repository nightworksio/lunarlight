// Rule 3 for this package: a delivery holds its keys, and nothing that shows a delivery shows one.
import { format, inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { afterEach, expect, test } from 'vitest';

import { type Delivery, type Key, useWasm, verify } from '../src/index.ts';
import { exposed } from '../src/delivery.ts';
import { VERSION } from '../src/wasm.ts';

const VALUE = 'specimen-signing-key-1234';
const body = new TextEncoder().encode('{"id":1}');
const delivery: Delivery = {
    headers: [['x-hub-signature-256', `sha256=${'ab'.repeat(32)}`]],
    body,
    keys: [{ secret: Secret.of(VALUE) }, { secret: Secret.named('ROTATED', VALUE), id: 'k1' }],
    clock: new StoppedClock(new Date('2027-01-15T08:00:00Z')),
};

/** Every way Node shows `value`, hidden fields and every depth included. */
function shown(value: unknown): string[] {
    const all = { showHidden: true, depth: Number.POSITIVE_INFINITY, customInspect: false };
    return [
        inspect(value),
        inspect(value, all),
        inspect(value, { ...all, customInspect: true }),
        format('%s %o %O %j', value, value, value, value),
        String(value),
        `(${value as string})`,
        JSON.stringify(value),
        JSON.stringify(Object.entries(value as object)),
    ];
}

afterEach(async () => {
    await useWasm(undefined);
});

test('nothing that shows a delivery, its keys or one key shows a key', () => {
    const [first, second] = delivery.keys;
    for (const value of [delivery, delivery.keys, first, second, first?.secret, { delivery }]) {
        for (const one of shown(value)) {
            expect(one).not.toContain(VALUE);
        }
    }
    expect(JSON.stringify(delivery.keys)).toBe(
        '[{"secret":"[REDACTED]"},{"secret":"[REDACTED:ROTATED]","id":"k1"}]',
    );
    expect(inspect(delivery.keys)).toContain('[REDACTED:ROTATED]');
    expect(`(${first?.secret as unknown as string})`).toBe('([REDACTED])');
});

test('an error that carries a delivery shows no key', () => {
    class Failed extends Error {
        readonly delivery: Delivery;

        constructor(given: Delivery) {
            super(`could not handle ${JSON.stringify(given)}`, { cause: given });
            this.delivery = given;
        }
    }
    const thrown = (): unknown => {
        try {
            throw new Failed(delivery);
        } catch (error) {
            return error;
        }
    };
    const error = thrown() as Failed;
    for (const one of [...shown(error), error.message, String(error.stack)]) {
        expect(one).not.toContain(VALUE);
    }
    expect(inspect(error)).toContain('[REDACTED]');
});

test('a refusal shows no key, with the package’s own code and with a module', async () => {
    const refusing = {
        versions: () => JSON.stringify({ webhook: VERSION }),
        verify: (request: string) => {
            // What a module throws is its own words, and here the worst they could be.
            throw Object.assign(new Error(request), { kind: 'wrong_signature' });
        },
        verifyToken: () => undefined,
        once: () => undefined,
        release: () => undefined,
    };
    for (const module of [undefined, refusing]) {
        expect(await useWasm(module)).toBe(module !== undefined);
        const refused: unknown = await verify('github', delivery).catch((error: unknown) => error);
        expect(refused).toMatchObject({ kind: 'wrong_signature' });
        for (const one of [...shown(refused), String((refused as Error).stack)]) {
            expect(one).not.toContain(VALUE);
        }
    }
});

test('a key leaves its secret in one place, and what is no secret is no key', () => {
    expect(delivery.keys.map(exposed)).toEqual([VALUE, VALUE]);
    const none = [null, undefined, VALUE, {}, { expose: VALUE }, { expose: () => 7 }];
    for (const secret of [...none, Secret.of(undefined as unknown as string)]) {
        expect(exposed({ secret } as unknown as Key)).toBe('');
    }
});

test('a module is handed the keys beside the request, and the empty text for what is no secret', async () => {
    const asked: unknown[] = [];
    const module = {
        versions: () => JSON.stringify({ webhook: VERSION }),
        verify: (request: string, _body: Uint8Array, secrets: string[]) => {
            asked.push((JSON.parse(request) as { keys: unknown }).keys, secrets);
            return {
                proven: () =>
                    JSON.stringify({ scheme: 'github', proof: 'signed', id: null, until: null }),
            };
        },
        verifyToken: () => undefined,
        once: () => undefined,
        release: () => undefined,
    };
    expect(await useWasm(module)).toBe(true);
    const keys = [...delivery.keys, { secret: VALUE }] as unknown as Delivery['keys'];
    await verify('github', { ...delivery, keys });
    // No key is written into the request: each is named by its place among the secrets.
    expect(asked).toEqual([
        [{ secret: 0 }, { secret: 1, id: 'k1' }, { secret: 2 }],
        [VALUE, VALUE, ''],
    ]);
});
