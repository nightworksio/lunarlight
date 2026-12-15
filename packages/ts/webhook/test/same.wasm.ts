// What the module verifies is what the package's own code verifies, its time and its refusals
// included, and nothing the package shows of it holds a key.
import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { built } from '../../tools/module.ts';
import { type Verified, Refused, once, release, useWasm, verify } from '../src/index.ts';

const module = await built('webhook');
const secret = ['whsec', 'wasm', 'only'].join('_');
const NOW = new Date('2026-01-01T00:00:00Z');

/** A delivery Stripe signed with `secret` at `NOW`, of the body `a`. */
async function stripe(): Promise<{ headers: [string, string][]; body: Uint8Array }> {
    const key = await crypto.subtle.importKey(
        'raw',
        new TextEncoder().encode(secret),
        { name: 'HMAC', hash: 'SHA-256' },
        false,
        ['sign'],
    );
    const signed = await crypto.subtle.sign('HMAC', key, new TextEncoder().encode('1767225600.a'));
    const hex = Array.from(new Uint8Array(signed), (byte) =>
        byte.toString(16).padStart(2, '0'),
    ).join('');
    return {
        headers: [['stripe-signature', `t=1767225600,v1=${hex}`]],
        body: new TextEncoder().encode('a'),
    };
}

async function both<T>(call: () => Promise<T>): Promise<[unknown, unknown]> {
    const settled = async () => call().catch((error: unknown) => error);
    await useWasm(undefined);
    const ours = await settled();
    expect(await useWasm(module)).toBe(true);
    return [ours, await settled()];
}

test('a delivery is verified, with its time, and accepted once, as without the module', async () => {
    const delivery = {
        ...(await stripe()),
        keys: [{ secret: Secret.of(secret) }],
        clock: new StoppedClock(NOW),
    };
    const [ours, theirs] = await both(() => verify('stripe', delivery));
    expect(theirs).toEqual(ours);
    expect((theirs as Verified).until).toEqual(new Date('2026-01-01T00:05:00Z'));
    const told: [string, Date][] = [];
    const seen = {
        insert: (id: string, until: Date) => {
            told.push([id, until]);
            return Promise.resolve(told.length === 1);
        },
    };
    expect(await once(theirs as Verified, seen, NOW)).toBe(theirs);
    await expect(once(theirs as Verified, seen, NOW)).rejects.toMatchObject({ kind: 'replayed' });
    expect(told).toEqual([
        [(ours as Verified).id, new Date('2026-01-01T00:05:00Z')],
        [(ours as Verified).id, new Date('2026-01-01T00:05:00Z')],
    ]);
});

test('a delivery released through the module is accepted again, and a failure is unkept', async () => {
    expect(await useWasm(module)).toBe(true);
    const verified = await verify('stripe', {
        ...(await stripe()),
        keys: [{ secret: Secret.of(secret) }],
        clock: new StoppedClock(NOW),
    });
    const held = new Set<string>();
    const asked: string[] = [];
    const seen = {
        insert: (id: string) => Promise.resolve(!held.has(id) && Boolean(held.add(id))),
        release: (id: string) => {
            asked.push(id);
            held.delete(id);
            return Promise.resolve();
        },
    };
    await once(verified, seen, NOW);
    await expect(once(verified, seen, NOW)).rejects.toMatchObject({ kind: 'replayed' });
    await expect(release(verified, seen)).resolves.toBeUndefined();
    expect(await once(verified, seen, NOW)).toBe(verified);
    expect(asked).toEqual([verified.id]);
    const failing = {
        release: () => Promise.reject(new TypeError(`postgres://app:${secret}@db is down`)),
    };
    const unkept = await release(verified, failing).catch((error: unknown) => error);
    expect(unkept).toBeInstanceOf(Refused);
    expect((unkept as Error).message).toBe(
        'whether the delivery was accepted before could not be kept: TypeError: postgres://[REDACTED]@db is down',
    );
    // A store that cannot be asked fails as one that throws does.
    await expect(release(verified, {} as typeof seen)).rejects.toMatchObject({ kind: 'unkept' });
});

test('a refusal is the same, its words included', async () => {
    const { body } = await stripe();
    for (const headers of [
        [],
        [['stripe-signature', 'nonsense']],
        [
            ['stripe-signature', 't=1,v1=00'],
            ['stripe-signature', 't=1,v1=00'],
        ],
    ] as [string, string][][]) {
        const [ours, theirs] = await both(() =>
            verify('stripe', {
                headers,
                body,
                keys: [{ secret: Secret.of(secret) }],
                clock: new StoppedClock(NOW),
            }),
        );
        expect(theirs).toBeInstanceOf(Refused);
        expect(theirs).toMatchObject({
            kind: (ours as Refused).kind,
            message: (ours as Refused).message,
        });
    }
});

test('a time the module cannot name is outside every tolerance, as without it', async () => {
    for (const now of [new Date(Number.NaN), new Date('+020000-01-01T00:00:00Z')]) {
        const delivery = {
            ...(await stripe()),
            keys: [{ secret: Secret.of(secret) }],
            clock: new StoppedClock(now),
        };
        const [ours, theirs] = await both(() => verify('stripe', delivery));
        expect(theirs).toMatchObject({ kind: 'outside_tolerance' });
        expect((ours as Refused).kind).toBe('outside_tolerance');
    }
});

test('nothing the package shows of what the module verified holds the key', async () => {
    expect(await useWasm(module)).toBe(true);
    const delivery = {
        ...(await stripe()),
        keys: [{ secret: Secret.of(secret) }],
        clock: new StoppedClock(NOW),
    };
    const verified = await verify('stripe', delivery);
    expect(inspect(verified, { showHidden: true, depth: Number.POSITIVE_INFINITY })).not.toContain(
        secret,
    );
    expect(JSON.stringify(verified)).not.toContain(secret);
    const refused = await verify('stripe', {
        ...delivery,
        body: new TextEncoder().encode('b'),
    }).catch((error: unknown) => error);
    expect(refused).toMatchObject({ kind: 'wrong_signature' });
    expect(inspect(refused, { showHidden: true })).not.toContain(secret);
    const failing = {
        insert: () => Promise.reject(new TypeError(`postgres://app:${secret}@db\nis down`)),
    };
    const unkept = await once(verified, failing, NOW).catch((error: unknown) => error);
    expect(unkept).toBeInstanceOf(Refused);
    expect(unkept).toMatchObject({ kind: 'unkept' });
    expect((unkept as Error).message).toBe(
        'whether the delivery was accepted before could not be kept: TypeError: postgres://[REDACTED]@db\nis down',
    );
    expect(inspect(unkept, { showHidden: true })).not.toContain(secret);
});
