import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { type Seen, type Verified, once } from '../src/index.ts';

const at = (second: number) => new Date(second * 1000);

const delivery = (id: string | null, until: Date | null = null): Verified => ({
    proof: 'signed',
    id,
    until,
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
    };
}

test('a delivery is accepted once', async () => {
    const seen = noted();
    const one = delivery('acme:1');
    expect(await once(one, seen, at(10))).toBe(one);
    await expect(once(one, seen, at(10))).rejects.toMatchObject({ kind: 'replayed' });
    await expect(once(delivery('acme:2'), seen, at(10))).resolves.toBeDefined();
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
