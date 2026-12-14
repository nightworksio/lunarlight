// A request given up through the signal its sending carries, in each sender that waits.
import type { StoppedTimer, Timer } from '@nightworksio/lunarlight-clock';
import type { HttpRequest, HttpResponse, Send, Sending } from '@nightworksio/lunarlight-http';
import { expect, test, vi } from 'vitest';

import { Scripted } from '../../tools/flows.ts';
import { rejected } from '../../tools/thrown.ts';
import { AtOnce, Backoff, Breaking, Held, Pace, Rate, Retrying, Trip } from '../src/index.ts';
import { answer, answering, request, time } from './scripted.ts';

const SECOND = 1000;
const GIVEN_UP = new Error('given up');

/** A timer that waits as `timer` does, and aborts `giving` as its first wait begins. */
function aborting(timer: StoppedTimer, giving: AbortController): Timer {
    return {
        sleep: (milliseconds) => {
            const waiting = timer.sleep(milliseconds);
            giving.abort(GIVEN_UP);
            return waiting;
        },
    };
}

/** Once what is under way has gone as far as it goes without a timer. */
function settled(): Promise<void> {
    return new Promise((resolve) => {
        setTimeout(resolve, 0);
    });
}

/** A sender that answers `200` and keeps each signal it was handed. */
function keeping(): { readonly send: Send; readonly signals: (AbortSignal | undefined)[] } {
    const signals: (AbortSignal | undefined)[] = [];
    const send = (_: HttpRequest, sending?: Sending): HttpResponse => {
        signals.push(sending?.signal);
        return answer(200);
    };
    return { send, signals };
}

test('every sender hands the signal to the sender it wraps', async () => {
    const [clock, timer] = time();
    const kept = keeping();
    const trip = new Trip(2, new Backoff(10 * SECOND, 40 * SECOND, false), 5 * SECOND);
    const breaking = new Breaking(kept.send, clock, new Held(), trip);
    const retrying = new Retrying(breaking.send, clock, timer);
    const pace = new Pace(retrying.send, clock, timer, new Rate(SECOND));
    const held = new AtOnce(pace.send, 1);
    const { signal } = new AbortController();
    expect((await held.send(request(), { signal })).status).toBe(200);
    expect(await Retrying.once(kept.send).send(request(), { signal })).toEqual(answer(200));
    expect(kept.signals).toEqual([signal, signal]);
});

test('a request given up before it is sent is sent by none of them', async () => {
    const [clock, timer] = time();
    const http = answering();
    const trip = new Trip(2, new Backoff(10 * SECOND, 40 * SECOND, false), 5 * SECOND);
    const giving = new AbortController();
    giving.abort(GIVEN_UP);
    const sending = { signal: giving.signal };
    const pace = new Pace(http.send, clock, timer, new Rate(SECOND));
    for (const send of [
        pace.send,
        new AtOnce(http.send, 1).send,
        new Retrying(http.send, clock, timer).send,
        Retrying.once(http.send).send,
        new Breaking(http.send, clock, new Held(), trip).send,
    ]) {
        expect(await rejected(send(request(), sending))).toBe(GIVEN_UP);
    }
    expect([http.sent, pace.sent()]).toEqual([[], 0]);
});

test('a request given up while it waits for its turn is not counted, and its turn is given back', async () => {
    const [clock, timer] = time();
    const giving = new AbortController();
    const http = answering(200, 200);
    const pace = new Pace(http.send, clock, aborting(timer, giving), new Rate(SECOND));
    expect((await pace.send(request())).status).toBe(200);
    // The second waits a second for its turn, and is given up as it waits.
    expect(await rejected(pace.send(request(), { signal: giving.signal }))).toBe(GIVEN_UP);
    expect(pace.sent()).toBe(1);
    // The second's wait moved the clock on a second, and its turn was given back, so the third
    // takes it and waits no more.
    expect((await pace.send(request())).status).toBe(200);
    expect([pace.sent(), timer.waits()]).toEqual([2, [SECOND]]);
    http.finish();
});

test('a turn a later request waits behind is left empty, so the rate is never passed', async () => {
    const [clock, timer] = time();
    const giving = new AbortController();
    const http = answering(200, 200, 200);
    // Each wait is taken at once on a stopped timer, so the second's is held open, to be given up
    // while it runs, and let run out unheeded after.
    let release = (): void => undefined;
    const asked: number[] = [];
    const holding: Timer = {
        sleep: (milliseconds) => {
            asked.push(milliseconds);
            return milliseconds === SECOND
                ? new Promise<void>((resolve) => {
                      release = () => {
                          resolve();
                      };
                  })
                : timer.sleep(milliseconds);
        },
    };
    const held = new Pace(http.send, clock, holding, new Rate(SECOND));
    expect((await held.send(request())).status).toBe(200);
    const second = held.send(request(), { signal: giving.signal });
    const third = held.send(request());
    giving.abort(GIVEN_UP);
    expect(await rejected(second)).toBe(GIVEN_UP);
    release();
    expect((await third).status).toBe(200);
    // The third took the turn after the second's, which stays empty.
    expect([timer.waits(), held.sent()]).toEqual([[2 * SECOND], 2]);
    // So the fourth, asked as the third's turn ends, waits for the turn after the third's.
    const fourth = held.send(request());
    release();
    expect((await fourth).status).toBe(200);
    expect([asked, held.sent()]).toEqual([[SECOND, 2 * SECOND, SECOND], 3]);
    http.finish();
});

test('a request given up while it waits for a place leaves the queue', async () => {
    let finish = (): void => undefined;
    const sent: string[] = [];
    const slow: Send = (asked) => {
        sent.push(asked.method);
        return asked.method === 'GET'
            ? new Promise<HttpResponse>((resolve) => {
                  finish = () => {
                      resolve(answer(200));
                  };
              })
            : answer(201);
    };
    const held = new AtOnce(slow, 1);
    const giving = new AbortController();
    const first = held.send(request('GET'));
    const second = held.send(request('PUT'), { signal: giving.signal });
    const third = held.send(request('POST'));
    giving.abort(GIVEN_UP);
    expect(await rejected(second)).toBe(GIVEN_UP);
    finish();
    expect([(await first).status, (await third).status]).toEqual([200, 201]);
    expect(sent).toEqual(['GET', 'POST']);
    // A signal aborted once the request has its place is the sender's to heed.
    const late = new AbortController();
    const kept = keeping();
    const answered = await new AtOnce(kept.send, 1).send(request(), { signal: late.signal });
    late.abort(GIVEN_UP);
    expect(answered.status).toBe(200);
});

test('a request given up while it waits to be sent again is not sent again', async () => {
    const [clock, timer] = time();
    const giving = new AbortController();
    const http = new Scripted(answer(503));
    const retrying = new Retrying(http.send, clock, aborting(timer, giving));
    expect(await rejected(retrying.send(request(), { signal: giving.signal }))).toBe(GIVEN_UP);
    expect(http.sent).toHaveLength(1);
    expect(timer.waits()).toHaveLength(1);
    http.finish();
});

test('a request with a signal waits its turn out, and leaves no listener on it', async () => {
    const [clock] = time();
    let release = (): void => undefined;
    const holding: Timer = {
        sleep: () =>
            new Promise<void>((resolve) => {
                release = () => {
                    resolve();
                };
            }),
    };
    const kept = keeping();
    const pace = new Pace(kept.send, clock, holding, new Rate(SECOND));
    const { signal } = new AbortController();
    const added = vi.spyOn(signal, 'addEventListener');
    const removed = vi.spyOn(signal, 'removeEventListener');
    expect((await pace.send(request(), { signal })).status).toBe(200);
    const second = pace.send(request(), { signal });
    await settled();
    expect(kept.signals).toHaveLength(1);
    release();
    expect((await second).status).toBe(200);
    expect(kept.signals).toHaveLength(2);
    expect(added).toHaveBeenCalledTimes(1);
    expect(removed.mock.calls).toEqual(added.mock.calls);
});

test('a place handed to a request is kept, though its signal is aborted as it is handed over', async () => {
    const finishing: (() => void)[] = [];
    const sent: string[] = [];
    const slow: Send = (asked) => {
        sent.push(asked.method);
        return new Promise<HttpResponse>((resolve) => {
            finishing.push(() => {
                resolve(answer(200));
            });
        });
    };
    const held = new AtOnce(slow, 1);
    const giving = new AbortController();
    const { signal } = giving;
    // The place is handed over as the request's listener is taken off its signal, which is aborted
    // then, before the request goes on.
    vi.spyOn(signal, 'removeEventListener').mockImplementation((type, listener) => {
        EventTarget.prototype.removeEventListener.call(signal, type, listener);
        giving.abort(GIVEN_UP);
    });
    const first = held.send(request('GET'));
    const second = held.send(request('PUT'), { signal });
    const third = held.send(request('POST'));
    for (const at of [0, 1, 2]) {
        await settled();
        finishing[at]?.();
    }
    const statuses = await Promise.all([first, second, third]);
    expect(statuses.map(({ status }) => status)).toEqual([200, 200, 200]);
    expect(sent).toEqual(['GET', 'PUT', 'POST']);
});
