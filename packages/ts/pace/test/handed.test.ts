// Room at a gate as it is handed over while the one it goes to gives up, and what a wait leaves
// behind.
import { getEventListeners } from 'node:events';

import { expect, test } from 'vitest';

import { Gate } from '../src/index.ts';

/** Lets every promise that is ready settle. */
async function settled(): Promise<void> {
    await new Promise((resolve) => setTimeout(resolve, 0));
}

test('one that gives up as its room is handed over takes nobody else off the queue', async () => {
    const gate = new Gate(1);
    const first = await gate.enter();
    const giving = new AbortController();
    const second = gate.enter(giving.signal);
    let entered = false;
    const third = gate.enter().then((inside) => {
        entered = true;
        return inside;
    });
    await settled();
    first.leave();
    giving.abort(new Error('too late'));
    await settled();
    expect([gate.inside, gate.waiting, entered]).toEqual([1, 1, false]);
    (await second).leave();
    (await third).leave();
    expect([gate.inside, gate.waiting]).toEqual([0, 0]);
});

test('a signal is listened to only while its wait lasts', async () => {
    const gate = new Gate(1);
    const first = await gate.enter();
    const { signal } = new AbortController();
    const second = gate.enter(signal);
    await settled();
    expect(getEventListeners(signal, 'abort')).toHaveLength(1);
    first.leave();
    (await second).leave();
    expect(getEventListeners(signal, 'abort')).toHaveLength(0);
});
