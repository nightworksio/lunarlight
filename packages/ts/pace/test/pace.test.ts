import {
    HeaderError,
    HttpError,
    HttpRequest,
    httpRequest,
    withHeader,
} from '@nightworksio/lunarlight-http';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Scripted } from '../../tools/flows.ts';
import { rejected } from '../../tools/thrown.ts';
import { AtOnce, Budget, Pace, Rate } from '../src/index.ts';
import { NOTES, answer, request, time } from './scripted.ts';

const SECOND = 1000;

/** A sender that answers `count` requests, each with `body`. */
function answering(count: number, body = '[]'): Scripted {
    return new Scripted(...Array.from({ length: count }, () => answer(200, [], body)));
}

/** The error `work` was refused with. */
async function refusal(work: Promise<unknown>): Promise<HttpError> {
    return (await rejected(work)) as HttpError;
}

/** What `pace` let through, read and is spent on. */
function counted(pace: Pace): [number, number, string | undefined] {
    return [pace.sent(), pace.read(), pace.spent()?.message];
}

test('a full bucket lets its burst go at once and then one each interval', async () => {
    const http = answering(5);
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, new Rate(SECOND, 3));
    for (let sent = 0; sent < 5; sent++) {
        expect(await pace.send(request())).toEqual(answer(200, [], '[]'));
    }
    expect(timer.waits()).toEqual([SECOND, SECOND]);
    expect(clock.now().getTime()).toBe(2 * SECOND);
    expect(pace.sent()).toBe(5);
    http.finish();
});

test('a burst of none lets one go at once, as a burst of one does', async () => {
    const http = answering(2);
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, new Rate(SECOND, 0));
    await pace.send(request());
    await pace.send(request());
    expect(timer.waits()).toEqual([SECOND]);
    http.finish();
});

test('a request whose header cannot be written takes no turn and spends nothing', async () => {
    const http = answering(1);
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, new Rate(SECOND));
    const held = new HttpRequest({
        method: 'GET',
        url: SecretText.of(NOTES),
        headers: [['X-Note', SecretText.of('a\r\nb')]],
    });
    await expect(pace.send(held)).rejects.toBeInstanceOf(HeaderError);
    expect(pace.sent()).toBe(0);
    await pace.send(request());
    expect(timer.waits()).toEqual([]);
    http.finish();
});

test('a request that would take a bound secret elsewhere takes no turn and spends nothing', async () => {
    const http = answering(1);
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, new Rate(SECOND));
    const key = Secret.named('API_KEY', 'not-a-real-key').onlyTo(['elsewhere.example']);
    const held = withHeader(request(), 'X-Api-Key', SecretText.of(key));
    const refused = await rejected(pace.send(held));
    expect(refused).toMatchObject({ kind: 'refused' });
    expect(refused instanceof HttpError && refused.misdirected?.secretName).toBe('API_KEY');
    expect(pace.sent()).toBe(0);
    await pace.send(request());
    expect(timer.waits()).toEqual([]);
    http.finish();
});

test('requests sent together take their turns in the order they came', async () => {
    const paths = ['/a', '/b', '/c'];
    const http = new Scripted(...paths.map((path) => answer(200, [], path)));
    // All three arrive before any wait is over: a timer that moves no clock says so.
    const waits: number[] = [];
    const timer = {
        sleep: (wait: number) => {
            waits.push(wait);
            return Promise.resolve();
        },
    };
    const pace = new Pace(http.send, new StoppedClock(new Date(0)), timer, new Rate(SECOND));
    const answers = await Promise.all(paths.map((path) => pace.send(request('GET', NOTES + path))));
    expect(answers.map(({ body }) => body)).toEqual(paths);
    expect(waits).toEqual([SECOND, 2 * SECOND]);
    expect(http.sent.map(({ url }) => url.expose())).toEqual(paths.map((path) => NOTES + path));
    http.finish();
});

test('a quiet spell fills the bucket up to its burst and no further', async () => {
    const http = answering(5);
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, new Rate(SECOND, 2));
    await pace.send(request());
    await pace.send(request());
    expect(timer.waits()).toEqual([]);
    clock.advance(10 * SECOND);
    for (let sent = 0; sent < 3; sent++) {
        await pace.send(request());
    }
    expect(timer.waits()).toEqual([SECOND]);
    http.finish();
});

test('a clock set back counts as no time and holds no request up for the step', async () => {
    const http = answering(4);
    const [clock, timer] = time();
    const every = 10 * SECOND;
    const start = 1_700_000_000_000;
    clock.set(new Date(start));
    const pace = new Pace(http.send, clock, timer, new Rate(every));
    await pace.send(request());
    clock.set(new Date(start - 3_600_000));
    await pace.send(request());
    expect(timer.waits()).toEqual([every]);
    // A step forward is time that passed, as far as the bucket can tell, and fills it no further
    // than its burst.
    clock.set(new Date(start + 3_600_000));
    await pace.send(request());
    expect(timer.waits()).toEqual([every]);
    await pace.send(request());
    expect(timer.waits()).toEqual([every, every]);
    http.finish();
});

test('an unpaced pace never asks the timer to wait', async () => {
    const http = answering(3);
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, Rate.UNPACED);
    await Promise.all([0, 1, 2].map(() => pace.send(request())));
    expect(timer.waits()).toEqual([]);
    expect(clock.now().getTime()).toBe(0);
    http.finish();
});

test('past its budget of requests a request is refused and not sent', async () => {
    const http = answering(2);
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, new Rate(SECOND), Budget.UNLIMITED.requests(2));
    expect(counted(pace)).toEqual([0, 0, undefined]);
    await pace.send(request());
    await pace.send(request());
    expect(pace.spent()?.kind).toBe('requests');
    const refused = await refusal(pace.send(request()));
    expect(refused).toBeInstanceOf(HttpError);
    expect([refused.kind, refused.reason]).toEqual([
        'refused',
        'the budget of 2 requests is spent',
    ]);
    expect(refused.message).toBe(
        'https://api.example/notes may not be reached: the budget of 2 requests is spent',
    );
    // Neither the sender nor the timer heard of it, and it took no turn.
    expect(timer.waits()).toEqual([SECOND]);
    expect(counted(pace)).toEqual([2, 4, 'the budget of 2 requests is spent']);
    http.finish();
});

test('past its budget of bytes a request is refused and the answer that crossed is kept', async () => {
    const http = new Scripted(
        answer(200, [], 'abc'),
        answer(200, [], Uint8Array.of(1, 2, 3, 4, 5)),
    );
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, Rate.UNPACED, Budget.UNLIMITED.bytes(5));
    expect((await pace.send(request())).body).toBe('abc');
    expect(counted(pace)).toEqual([1, 3, undefined]);
    await pace.send(request());
    expect(counted(pace)).toEqual([2, 8, 'the budget of 5 bytes is spent']);
    await expect(pace.send(request())).rejects.toThrow('the budget of 5 bytes is spent');
    expect(pace.sent()).toBe(2);
    http.finish();
});

test('a body is counted in the bytes of its UTF-8', async () => {
    const http = new Scripted(answer(200, [], 'é👩'));
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, Rate.UNPACED);
    await pace.send(request());
    expect(pace.read()).toBe(6);
    http.finish();
});

test('an answer without a body reads nothing and a request nothing answered still counts', async () => {
    const timedOut = new HttpError('timed_out', NOTES, 'no answer');
    const http = new Scripted(answer(200, [], null), timedOut);
    const [clock, timer] = time();
    const pace = new Pace(
        http.send,
        clock,
        timer,
        Rate.UNPACED,
        Budget.UNLIMITED.requests(2).bytes(1),
    );
    expect((await pace.send(request())).body).toBeNull();
    await expect(pace.send(request())).rejects.toBe(timedOut);
    expect(counted(pace)).toEqual([2, 0, 'the budget of 2 requests is spent']);
    http.finish();
});

test('a refusal prints no secret of the request', async () => {
    const http = new Scripted();
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, Rate.UNPACED, Budget.UNLIMITED.requests(0));
    const url = SecretText.of('https://api.example/notes?key=').andSecret(
        new Secret('hunter2-secret-key'),
    );
    const refused = await refusal(pace.send(httpRequest({ method: 'GET', url })));
    expect(refused.message).not.toContain('hunter2');
    expect(JSON.stringify(refused)).not.toContain('hunter2');
    expect(http.sent).toEqual([]);
    http.finish();
});

test('no more requests are under way at once than it allows, and the rest go in the order they came', async () => {
    let under = 0;
    let most = 0;
    const order: string[] = [];
    const slow = async (sent: ReturnType<typeof request>) => {
        under++;
        most = Math.max(most, under);
        order.push(sent.url.expose());
        await new Promise((resolve) => setTimeout(resolve, 5));
        under--;
        return answer(200);
    };
    const capped = new AtOnce(slow, 2);
    const paths = ['/a', '/b', '/c', '/d', '/e'];
    await Promise.all(paths.map((path) => capped.send(request('GET', NOTES + path))));
    expect(most).toBe(2);
    expect(order).toEqual(paths.map((path) => NOTES + path));
    // A newcomer goes ahead of nobody: the cap is free again once all are answered.
    under = 0;
    most = 0;
    await Promise.all([capped.send(request()), capped.send(request())]);
    expect(most).toBe(2);
});

test('a place is given back whether the request was answered or failed', async () => {
    const http = new Scripted(new HttpError('broken', NOTES, 'broke off'), answer(200));
    const capped = new AtOnce(http.send, 1);
    await expect(capped.send(request())).rejects.toBeInstanceOf(HttpError);
    expect((await capped.send(request())).status).toBe(200);
    http.finish();
});

test('a cap is a count of one or more', () => {
    const send = new Scripted().send;
    for (const most of [0, -1, 1.5, Number.NaN]) {
        expect(() => new AtOnce(send, most)).toThrow(
            `the requests under way at once are a count of one or more, not ${most}`,
        );
    }
    expect(new AtOnce(send, 1)).toBeInstanceOf(AtOnce);
});
