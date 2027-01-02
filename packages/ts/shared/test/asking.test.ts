import { expect, test, vi } from 'vitest';

import { rejected } from '../../tools/thrown.ts';
import { Asking } from '../src/index.ts';

/** Work that ends as the test says. */
function held(): {
    promise: Promise<number>;
    end: (value: number) => void;
    fail: (why: Error) => void;
} {
    let end: (value: number) => void = () => undefined;
    let fail: (why: Error) => void = () => undefined;
    const promise = new Promise<number>((resolve, reject) => {
        end = resolve;
        fail = reject;
    });
    return { promise, end, fail };
}

test('work under way is shared by whoever asks for it, until it ends', async () => {
    const asking = new Asking<number>();
    expect([asking.under, await asking.ended()]).toEqual([false, undefined]);
    const work = held();
    const begun = asking.begin(() => work.promise);
    const [one, other] = [asking.ended(), asking.ended()];
    expect(asking.under).toBe(true);
    work.end(7);
    expect([await begun, await one, await other]).toEqual([7, { value: 7 }, { value: 7 }]);
    expect(asking.under).toBe(false);
});

test('what the work throws is thrown to whoever waits, and it may begin again', async () => {
    const asking = new Asking<number>();
    const work = held();
    const begun = asking.begin(() => work.promise);
    const waits = asking.ended();
    work.fail(new Error('refused'));
    expect(((await rejected(begun)) as Error).message).toBe('refused');
    expect(((await rejected(waits)) as Error).message).toBe('refused');
    expect(asking.under).toBe(false);
    expect(await asking.begin(() => Promise.resolve(8))).toBe(8);
});

test('work whose request is gone is cleared away by whoever waits, and no work after it is', async () => {
    const asking = new Asking<number>();
    // What the runtime does where the request that made the promise is cut: the promise is
    // rejected, and nothing that would have followed the work is run.
    const gone = held();
    const spied = vi.spyOn(gone.promise, 'finally').mockReturnValue(gone.promise);
    const begun = rejected(asking.begin(() => gone.promise));
    spied.mockRestore();
    const [first, second] = [asking.ended(), asking.ended()];
    gone.fail(new Error('created by a request that has since ended'));
    expect(await first).toBeUndefined();
    expect(asking.under).toBe(false);
    const anew = held();
    const again = asking.begin(() => anew.promise);
    expect(await second).toBeUndefined();
    expect(asking.under).toBe(true);
    anew.end(9);
    expect(await again).toBe(9);
    await begun;
});

test('whoever waits clears no work away that another began since', async () => {
    const asking = new Asking<number>();
    const gone = held();
    const spied = vi.spyOn(gone.promise, 'finally').mockReturnValue(gone.promise);
    const begun = rejected(asking.begin(() => gone.promise));
    spied.mockRestore();
    const anew = held();
    const first = asking.ended();
    // Begun as soon as the first has cleared the work away, and before the last is told.
    const again = gone.promise.catch(() => asking.begin(() => anew.promise));
    const last = asking.ended();
    gone.fail(new Error('created by a request that has since ended'));
    expect([await first, await last]).toEqual([undefined, undefined]);
    expect(asking.under).toBe(true);
    anew.end(9);
    expect(await again).toBe(9);
    await begun;
});
