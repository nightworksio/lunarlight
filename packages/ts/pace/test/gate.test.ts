import { expect, test } from 'vitest';

import { rejected } from '../../tools/thrown.ts';
import { Gate } from '../src/index.ts';

/** Lets every promise that is ready settle. */
async function settled(): Promise<void> {
    await new Promise((resolve) => setTimeout(resolve, 0));
}

test('a gate lets so many through and the rest wait their turn in order', async () => {
    const gate = new Gate(2);
    const [first, second] = [await gate.enter(), await gate.enter()];
    expect([gate.inside, gate.waiting]).toEqual([2, 0]);
    const order: string[] = [];
    const third = gate.enter().then((inside) => {
        order.push('third');
        return inside;
    });
    const fourth = gate.enter().then((inside) => {
        order.push('fourth');
        return inside;
    });
    await settled();
    expect([gate.inside, gate.waiting, order]).toEqual([2, 2, []]);
    first.leave();
    await settled();
    expect([gate.inside, gate.waiting, order]).toEqual([2, 1, ['third']]);
    // Leaving again gives nothing more back.
    first.leave();
    await settled();
    expect([gate.waiting, order]).toEqual([1, ['third']]);
    second.leave();
    await settled();
    expect(order).toEqual(['third', 'fourth']);
    (await third).leave();
    (await fourth).leave();
    expect([gate.inside, gate.waiting]).toEqual([0, 0]);
});

test('a wait given up leaves the queue and throws its signal reason', async () => {
    const gate = new Gate(1);
    const inside = await gate.enter();
    const giving = new AbortController();
    const given = gate.enter(giving.signal);
    const next = gate.enter();
    await settled();
    expect(gate.waiting).toBe(2);
    giving.abort(new Error('gave up'));
    expect(((await rejected(given)) as Error).message).toBe('gave up');
    expect(gate.waiting).toBe(1);
    inside.leave();
    (await next).leave();
    expect([gate.inside, gate.waiting]).toEqual([0, 0]);
    const aborted = AbortSignal.abort(new Error('already'));
    expect(((await rejected(gate.enter(aborted))) as Error).message).toBe('already');
    expect(gate.inside).toBe(0);
});

test('room taken before the signal is aborted is kept', async () => {
    const gate = new Gate(1);
    const giving = new AbortController();
    const inside = await gate.enter(giving.signal);
    giving.abort();
    expect(gate.inside).toBe(1);
    inside.leave();
    expect(gate.inside).toBe(0);
});

test('room at a gate is a count of one or more', () => {
    for (const most of [0, -1, 1.5, Number.NaN]) {
        expect(() => new Gate(most)).toThrow(
            `the room at a gate is a count of one or more, not ${most}`,
        );
    }
    expect(new Gate(1).inside).toBe(0);
});
