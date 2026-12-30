import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { type Seen, type Verified, once, release } from '../src/index.ts';

const at = (second: number) => new Date(second * 1000);

const delivery = (id: string | null, until: Date | null = null): Verified => ({
    scheme: 'acme',
    proof: 'signed',
    id,
    until,
    key: null,
    digest: null,
});

function noted(): Seen & { readonly kept: Map<string, Date> } {
    const kept = new Map<string, Date>();
    return {
        kept,
        insert: (id, until) => {
            const fresh = !kept.has(id);
            kept.set(id, until);
            return Promise.resolve(fresh);
        },
        release: (id) => {
            kept.delete(id);
            return Promise.resolve();
        },
    };
}

test('a delivery is accepted once', async () => {
    const seen = noted();
    const one = delivery('acme:1');
    expect(await once(one, seen, at(10))).toBe(one);
    await expect(once(one, seen, at(10))).rejects.toMatchObject({ kind: 'replayed' });
    await expect(once(delivery('acme:2'), seen, at(10))).resolves.toBeDefined();
});

test('a delivery released is accepted again, and one with no id asks nothing', async () => {
    const seen = noted();
    const one = delivery('acme:1');
    await once(one, seen, at(10));
    await release(one, seen);
    expect(await once(one, seen, at(10))).toBe(one);
    // One forgotten already, or never remembered, is released all the same.
    await release(delivery('acme:2'), seen);
    expect(Array.from(seen.kept.keys())).toEqual(['acme:1']);
    const asking = { release: () => Promise.reject(new Error('asked')) };
    await expect(release(delivery(null), asking)).resolves.toBeUndefined();
});

test('a delivery that may still be remembered is said so, and what the store said is not shown', async () => {
    const failing = {
        release: () => Promise.reject(new Error('redis://app:hunter2@cache is down')),
    };
    const refused: unknown = await release(delivery('acme:1'), failing).catch(
        (error: unknown) => error,
    );
    expect(refused).toMatchObject({ kind: 'unkept' });
    expect((refused as Error).message).toBe(
        'whether the delivery was accepted before could not be kept: Error: redis://[REDACTED]@cache is down',
    );
    expect(inspect(refused, { showHidden: true })).not.toContain('hunter2');
});

test('it is remembered for as long as its time is accepted', async () => {
    const seen = noted();
    await once(delivery('short', at(300)), seen, at(10));
    await once(delivery('long', at(300)), seen, at(900));
    await once(delivery('none'), seen, at(10));
    expect(Array.from(seen.kept.values())).toEqual([at(300), at(900), at(10)]);
});

test('what may be a replay is not accepted, and what the store said is not shown', async () => {
    const insert = () => Promise.reject(new Error('redis://app:hunter2@cache is full'));
    const refused: unknown = await once(delivery('acme:1'), { insert }, at(10)).catch(
        (error: unknown) => error,
    );
    expect(refused).toMatchObject({ kind: 'unkept' });
    expect((refused as Error).message).toBe(
        'whether the delivery was accepted before could not be kept: Error: redis://[REDACTED]@cache is full',
    );
    expect(inspect(refused, { showHidden: true })).not.toContain('hunter2');

    await expect(once(delivery(null), noted(), at(10))).rejects.toMatchObject({
        kind: 'unidentified',
    });
});

test('only a store that says that a delivery is new makes it one', async () => {
    const insert = () => Promise.resolve('OK' as unknown as boolean);
    await expect(once(delivery('acme:1'), { insert }, at(10))).rejects.toMatchObject({
        kind: 'replayed',
    });
});

test('past the years there are, a delivery is remembered until the nearest of them', async () => {
    const seen = noted();
    const [first, last] = ['-009999-01-02T01:59:59Z', '9999-12-30T22:00:00.999Z'];
    await once(delivery('early'), seen, new Date(-8.64e15));
    await once(delivery('late'), seen, new Date(8.64e15));
    await once(delivery('long', new Date(8.64e15)), seen, at(10));
    await once(delivery('edge'), seen, new Date(last));
    expect(Array.from(seen.kept.values())).toEqual([
        // A delivery with no signed time is remembered from 1970 at the earliest.
        at(0),
        new Date(last),
        new Date(last),
        new Date(last),
    ]);
    const before = noted();
    await once(delivery('early', new Date(-8.64e15)), before, new Date(-8.64e15));
    expect(Array.from(before.kept.values())).toEqual([new Date(first)]);
});
