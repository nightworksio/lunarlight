import { StoppedClock, StoppedTimer } from '@nightworksio/lunarlight-clock';
import {
    HttpError,
    type HttpRequest,
    type HttpResponse,
    type Unanswered,
    httpRequest,
} from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Scripted } from '../../tools/flows.ts';
import { drawing } from '../../tools/vectors.ts';
import {
    type Answer,
    Budget,
    type Decision,
    Hint,
    Jitter,
    MOST_SENDINGS,
    Pace,
    Rate,
    Retry,
    Retrying,
    type Wait,
} from '../src/index.ts';
import { NOTES, answer, answering, heard, request } from './scripted.ts';

const SECOND = 1000;
const START = 1_700_000_000_000;

/** A clock at `at` and a timer whose waits move it. */
function time(at = START): [StoppedClock, StoppedTimer] {
    const clock = new StoppedClock(new Date(at));
    return [clock, new StoppedTimer(clock)];
}

/** What went unanswered `as` says. */
function unanswered(as: Unanswered, attempts = 1): HttpError {
    return new HttpError(as, NOTES, 'the test says so', attempts);
}

/** The status `retrying` answered `sent` with, or the kind and the attempts of the error it threw. */
async function sent(
    retrying: { readonly send: (sent: HttpRequest) => Promise<HttpResponse> },
    sending = request(),
): Promise<number | [string, number]> {
    const told = await heard(retrying.send, sending);
    return typeof told === 'number' ? told : [told.kind, told.attempts];
}

test('a request that repeats is sent again after a failure that may pass', async () => {
    const http = new Scripted(answer(502), unanswered('broken'), answer(200));
    const [clock, timer] = time();
    expect(await sent(new Retrying(http.send, clock, timer))).toBe(200);
    expect(timer.waits()).toEqual([SECOND, 2 * SECOND]);
    http.finish();
});

test('a request that timed out is not sent again and one that never connected is', async () => {
    const http = new Scripted(unanswered('unconnected'), unanswered('timed_out'));
    const [clock, timer] = time();
    expect(await sent(new Retrying(http.send, clock, timer, Retry.STANDARD))).toEqual([
        'timed_out',
        2,
    ]);
    expect(timer.waits()).toEqual([SECOND]);
    http.finish();
});

test('a request that timed out is sent again a second, two and four apart where asked', async () => {
    const asked = new Retry({ attempts: 4, timedOut: true });
    const timedOut = () => unanswered('timed_out');
    const http = new Scripted(timedOut(), timedOut(), timedOut(), answer(200));
    const [clock, timer] = time();
    expect(await sent(new Retrying(http.send, clock, timer, asked))).toBe(200);
    expect(timer.waits()).toEqual([SECOND, 2 * SECOND, 4 * SECOND]);
    http.finish();
    // Once its tries run out, it says how many there were; and a request that does not repeat is
    // sent once all the same.
    const four = new Scripted(timedOut(), timedOut(), timedOut(), timedOut());
    expect(await sent(new Retrying(four.send, clock, timer, asked))).toEqual(['timed_out', 4]);
    four.finish();
    const post = new Scripted(timedOut());
    expect(await sent(new Retrying(post.send, clock, timer, asked), request('POST'))).toEqual([
        'timed_out',
        1,
    ]);
    post.finish();
});

test('a request that does not repeat is sent once, and one said to be repeatable is sent again', async () => {
    const http = answering(503);
    const [clock, timer] = time();
    const retrying = new Retrying(http.send, clock, timer);
    expect(await sent(retrying, request('POST'))).toBe(503);
    expect(timer.waits()).toEqual([]);
    http.finish();
    const query = answering(503, 200);
    const repeatable = request('POST', 'https://api.example/graphql').with({
        repeatable: true,
    });
    expect(await sent(new Retrying(query.send, clock, timer), repeatable)).toBe(200);
    expect(timer.waits()).toEqual([SECOND]);
    query.finish();
});

test('a sender given no timer sends each request once, as one made to', async () => {
    const http = answering(503);
    expect(await sent(new Retrying(http.send, undefined, undefined))).toBe(503);
    http.finish();
});

test('a sender with no timer sends each request once and reads nothing for a wait', async () => {
    const [, timer] = time();
    const once = (http: Scripted) =>
        Retrying.once(http.send)
            .hinted(Hint.seconds(['retry_after']))
            .jittered(Jitter.TENTH, () => {
                throw new Error('no draw is made');
            });
    const failed = answering(503);
    expect(await sent(once(failed))).toBe(503);
    failed.finish();
    const unconnected = new Scripted(unanswered('unconnected'));
    expect(await sent(once(unconnected))).toEqual(['unconnected', 1]);
    unconnected.finish();
    const named = new Scripted(answer(429, [['Retry-After', '1']], '{"retry_after": 1}'));
    expect(await sent(once(named))).toBe(429);
    named.finish();
    expect(timer.waits()).toEqual([]);
});

test('once its tries run out the last answer is the answer', async () => {
    const http = answering(503, 503, 503);
    const [clock, timer] = time();
    expect(await sent(new Retrying(http.send, clock, timer))).toBe(503);
    expect(timer.waits()).toEqual([SECOND, 2 * SECOND]);
    http.finish();
    const never = answering(503);
    expect(await sent(new Retrying(never.send, clock, timer, Retry.NEVER))).toBe(503);
    never.finish();
});

test('a request nothing ever answered says how many times it was sent', async () => {
    const http = new Scripted(
        unanswered('unconnected'),
        unanswered('unconnected'),
        unanswered('unconnected'),
    );
    const [clock, timer] = time();
    expect(await sent(new Retrying(http.send, clock, timer))).toEqual(['unconnected', 3]);
    http.finish();
});

test('a failure not sent again is handed on as it came', async () => {
    const [clock, timer] = time();
    for (const [as, retry] of [
        ['refused', Retry.STANDARD],
        ['timed_out', Retry.STANDARD],
        ['broken', Retry.NEVER],
    ] as const) {
        const tried = unanswered(as, 5);
        const http = new Scripted(tried);
        await expect(new Retrying(http.send, clock, timer, retry).send(request())).rejects.toBe(
            tried,
        );
        http.finish();
    }
    expect(timer.waits()).toEqual([]);
});

test('anything a sender throws that is not an HttpError is thrown on as it came', async () => {
    const [clock, timer] = time();
    const thrown = new TypeError('not an answer');
    const http = new Scripted(thrown);
    await expect(new Retrying(http.send, clock, timer).send(request())).rejects.toBe(thrown);
    http.finish();
});

test('no wait is taken that ends at or past the deadline', async () => {
    const run = async (deadline: number | undefined, sends: number) => {
        const http = answering(...[503, 503, 503].slice(0, sends));
        const [clock, timer] = time();
        const retrying = new Retrying(http.send, clock, timer);
        const bounded =
            deadline === undefined ? retrying : retrying.until(new Date(START + deadline));
        expect(await sent(bounded)).toBe(503);
        http.finish();
        return timer.waits();
    };
    expect(await run(undefined, 3)).toEqual([SECOND, 2 * SECOND]);
    expect(await run(4 * SECOND, 3)).toEqual([SECOND, 2 * SECOND]);
    // The second wait would end as the run is to stop.
    expect(await run(3 * SECOND, 2)).toEqual([SECOND]);
    expect(await run(2 * SECOND, 2)).toEqual([SECOND]);
    expect(await run(SECOND + 1, 2)).toEqual([SECOND]);
    expect(await run(SECOND, 1)).toEqual([]);
    expect(await run(0, 1)).toEqual([]);
});

test('a deadline read from a source is read again before each wait', async () => {
    // What the source answers from each moment on, as runs come and go, and how many times the run
    // is answered, which it asks no more and no less.
    const run = async (from: readonly (readonly [number, number | undefined])[], sends: number) => {
        const http = answering(...[503, 503, 503].slice(0, sends));
        const [clock, timer] = time();
        let reads = 0;
        const retrying = new Retrying(http.send, clock, timer).untilRead(() => {
            reads++;
            const passed = clock.now().getTime() - START;
            const deadline = from.findLast(([since]) => since <= passed)?.[1];
            return deadline === undefined ? undefined : new Date(START + deadline);
        });
        expect(await sent(retrying)).toBe(503);
        http.finish();
        return [timer.waits(), reads];
    };
    expect(await run([], 3)).toEqual([[SECOND, 2 * SECOND], 2]);
    // A run that must end soon starts after the first wait.
    expect(
        await run(
            [
                [0, undefined],
                [SECOND, 2 * SECOND],
            ],
            2,
        ),
    ).toEqual([[SECOND], 2]);
    // The run that bound the first wait ends after it.
    expect(
        await run(
            [
                [0, 2 * SECOND],
                [SECOND, undefined],
            ],
            3,
        ),
    ).toEqual([[SECOND, 2 * SECOND], 2]);
    // An earlier one comes to bound the second.
    expect(
        await run(
            [
                [0, 10 * SECOND],
                [SECOND, 3 * SECOND],
            ],
            2,
        ),
    ).toEqual([[SECOND], 2]);
    expect(await run([[0, 0]], 1)).toEqual([[], 1]);
    expect(await run([[0, SECOND + 1]], 2)).toEqual([[SECOND], 2]);
});

test('the last deadline set is the one read', async () => {
    const [clock, timer] = time();
    const http = answering(503, 503, 503);
    const read = new Retrying(http.send, clock, timer)
        .until(new Date(START))
        .untilRead(() => undefined);
    expect(await sent(read)).toBe(503);
    expect(http.sent).toHaveLength(3);
    const at = answering(503);
    const set = new Retrying(at.send, clock, timer)
        .untilRead(() => undefined)
        .until(new Date(START));
    expect(await sent(set)).toBe(503);
    at.finish();
});

test('a wait an answer names in its body is read through the hints it was given', async () => {
    const limited = answer(429, [], '{"retry_after": 3}');
    const http = new Scripted(limited, answer(200));
    const [clock, timer] = time();
    const retrying = new Retrying(http.send, clock, timer)
        .hinted(Hint.millis(['retry_after_ms']))
        .hinted(Hint.seconds(['retry_after']));
    expect(await sent(retrying)).toBe(200);
    expect(timer.waits()).toEqual([3 * SECOND]);
    // Without them, a rate limit that names no wait elsewhere is the answer.
    const plain = new Scripted(limited);
    expect(await sent(new Retrying(plain.send, clock, timer))).toBe(429);
    plain.finish();
    // A change makes another sender, and leaves the one it was made from as it was.
    const again = new Scripted(limited);
    const bare = new Retrying(again.send, clock, timer);
    expect(bare.hinted(Hint.seconds(['retry_after']))).not.toBe(bare);
    expect(await sent(bare)).toBe(429);
    again.finish();
});

test('each sending counts against a budget inside and its refusal is not sent again', async () => {
    const http = answering(503);
    const [clock, timer] = time();
    const pace = new Pace(http.send, clock, timer, Rate.UNPACED, Budget.UNLIMITED.requests(1));
    expect(await sent(new Retrying(pace.send, clock, timer))).toEqual(['refused', 2]);
    expect(timer.waits()).toEqual([SECOND]);
    expect(pace.sent()).toBe(1);
    http.finish();
});

test('a wait it chose is moved by a draw and held to the longest', async () => {
    const http = answering(503, 503, 503, 200);
    const [clock, timer] = time();
    const retry = new Retry({ attempts: 4, wait: SECOND, longest: 4100 });
    // Drawn: the least, the middle and the most.
    const all = Jitter.percent(100) ?? Jitter.TENTH;
    expect(all.get()).toBe(100);
    const retrying = new Retrying(http.send, clock, timer, retry).jittered(
        all,
        drawing('00008000ffff'),
    );
    expect(await sent(retrying)).toBe(200);
    expect(timer.waits()).toEqual([0, 2 * SECOND, 4100]);
    http.finish();
});

test('a wait the answer named is not moved and no draw is made for it', async () => {
    const http = new Scripted(answer(503, [['Retry-After', '3']]), answer(503), answer(200));
    const [clock, timer] = time();
    const retrying = new Retrying(http.send, clock, timer).jittered(Jitter.TENTH, drawing('0000'));
    expect(await sent(retrying)).toBe(200);
    // The named three seconds, then two less a tenth, by the one draw.
    expect(timer.waits()).toEqual([3 * SECOND, 1800]);
    http.finish();
});

test('a draw that cannot be made leaves the wait as it was', async () => {
    const http = answering(503, 200);
    const [clock, timer] = time();
    const retrying = new Retrying(http.send, clock, timer).jittered(Jitter.TENTH, drawing('00'));
    expect(await sent(retrying)).toBe(200);
    expect(timer.waits()).toEqual([SECOND]);
    http.finish();
});

test('a moved wait is held to the deadline', async () => {
    const run = async (draw: string, ...statuses: number[]) => {
        const http = answering(...statuses);
        const [clock, timer] = time();
        const retrying = new Retrying(http.send, clock, timer)
            .until(new Date(START + SECOND))
            .jittered(Jitter.TENTH, drawing(draw));
        const answered = await sent(retrying);
        http.finish();
        return [answered, timer.waits()];
    };
    expect(await run('0000', 503, 200)).toEqual([200, [900]]);
    expect(await run('8000', 503)).toEqual([503, []]);
});

/** A decision that waits as it is told, whatever the answer, until its waits run out, and counts each time it is asked. */
class Waits implements Decision {
    asked = 0;
    readonly #waits: readonly Wait[];

    constructor(...waits: Wait[]) {
        this.#waits = waits;
    }

    decide(sent: number): Wait | undefined {
        this.asked++;
        return this.#waits[sent];
    }
}

test('no request is sent more than the most times, whatever the decision says', async () => {
    const endless: Decision = { decide: () => ({ kind: 'named', after: 0 }) };
    const http = answering(...Array<number>(MOST_SENDINGS).fill(503));
    const [clock, timer] = time();
    expect(await sent(new Retrying(http.send, clock, timer, endless))).toBe(503);
    expect(timer.waits()).toHaveLength(MOST_SENDINGS - 1);
    http.finish();
    const never = new Scripted(
        ...Array.from({ length: MOST_SENDINGS }, () => unanswered('broken')),
    );
    expect(await sent(new Retrying(never.send, clock, timer, endless))).toEqual([
        'broken',
        MOST_SENDINGS,
    ]);
    never.finish();
});

test("a decision of the caller's is asked of every sending in place of a retry", async () => {
    /** The standard rule, but for an answer whose body was too long to read. */
    const readAnswers: Decision = {
        decide: (sent: number, answered: Answer, hints) =>
            !(answered instanceof HttpError) && answered.body === null
                ? undefined
                : Retry.STANDARD.decide(sent, answered, hints),
    };
    const http = new Scripted(answer(503), answer(503, [], null));
    const [clock, timer] = time();
    const retrying = new Retrying(http.send, clock, timer, readAnswers);
    expect((await retrying.send(request())).body).toBeNull();
    expect(timer.waits()).toEqual([SECOND]);
    http.finish();
    // A request that does not repeat is sent once, and nothing is asked.
    const post = answering(503);
    const counting = new Waits({ kind: 'named', after: SECOND });
    expect(await sent(new Retrying(post.send, clock, timer, counting), request('POST'))).toBe(503);
    expect(counting.asked).toBe(0);
    post.finish();
});

test("a wait the caller's decision chose is moved and held to its longest, and a named one is not", async () => {
    const http = answering(503, 503, 503, 200);
    const [clock, timer] = time();
    const waits = new Waits(
        { kind: 'named', after: 10 * SECOND },
        { kind: 'chosen', after: SECOND, longest: 2 * SECOND },
        // Longer than its longest: held to it.
        { kind: 'chosen', after: 5 * SECOND, longest: 3 * SECOND },
    );
    // The most a draw can be, for each wait it chose: each moved up by a tenth, less a millisecond.
    const retrying = new Retrying(http.send, clock, timer, waits).jittered(
        Jitter.TENTH,
        drawing('ffffffff'),
    );
    expect(await sent(retrying)).toBe(200);
    expect(timer.waits()).toEqual([10 * SECOND, 1099, 3 * SECOND]);
    // Asked of every sending, the last, which it lets be the answer, among them.
    expect(waits.asked).toBe(4);
    http.finish();
    // Unmoved, a chosen wait longer than its longest is held to it too.
    const plain = answering(503, 503, 200);
    const [, unmoved] = time();
    const held = new Waits(
        { kind: 'chosen', after: 5 * SECOND, longest: 3 * SECOND },
        { kind: 'chosen', after: SECOND, longest: 3 * SECOND },
    );
    expect(await sent(new Retrying(plain.send, clock, unmoved, held))).toBe(200);
    expect(unmoved.waits()).toEqual([3 * SECOND, SECOND]);
    plain.finish();
});

test('a sender with no clock waits through its timer and sends again as one with a clock', async () => {
    const run = async (withClock: boolean) => {
        const [clock, timer] = time();
        const answers: unknown[] = [];
        for (const [http, sending] of [
            [answering(503, 503, 503), request()],
            [
                new Scripted(unanswered('broken'), unanswered('broken'), unanswered('broken')),
                request(),
            ],
            [new Scripted(answer(503, [['Retry-After', '3']]), answer(200)), request()],
            [answering(503), request('POST')],
        ] as const) {
            const retrying = withClock
                ? new Retrying(http.send, clock, timer)
                : Retrying.withoutClock(http.send, timer);
            answers.push([await sent(retrying, sending), http.sent.length]);
            http.finish();
        }
        return [answers, timer.waits()];
    };
    const without = await run(false);
    expect(without).toEqual(await run(true));
    expect(without).toEqual([
        [
            [503, 3],
            [['broken', 3], 3],
            [200, 2],
            [503, 1],
        ],
        [SECOND, 2 * SECOND, SECOND, 2 * SECOND, 3 * SECOND],
    ]);
});

test('a sender with no clock reads hints, moves its waits and asks a decision of its own', async () => {
    const http = new Scripted(answer(429, [], '{"retry_after": 3}'), answer(503), answer(200));
    const [, timer] = time();
    const retrying = Retrying.withoutClock(http.send, timer)
        .hinted(Hint.seconds(['retry_after']))
        .jittered(Jitter.TENTH, drawing('0000'));
    expect(await sent(retrying)).toBe(200);
    expect(timer.waits()).toEqual([3 * SECOND, 1800]);
    http.finish();
    const own = answering(503, 503, 200);
    const [, waited] = time();
    const decided = Retrying.withoutClock(
        own.send,
        waited,
        new Waits(
            { kind: 'named', after: 10 * SECOND },
            { kind: 'chosen', after: SECOND, longest: 2 * SECOND },
        ),
    );
    expect(await sent(decided)).toBe(200);
    expect(waited.waits()).toEqual([10 * SECOND, SECOND]);
    own.finish();
});

test('an error says how many times the request was sent without a secret of its URL', async () => {
    const url = SecretText.of('https://api.example/notes?key=hunter2-secret');
    const http = new Scripted(
        new HttpError('broken', url, 'broke off'),
        new HttpError('broken', url, 'broke off'),
    );
    const [clock, timer] = time();
    const retrying = new Retrying(http.send, clock, timer, new Retry({ attempts: 2 }));
    const error = await retrying.send(httpRequest({ method: 'GET', url })).then(
        () => {
            throw new Error('it was answered');
        },
        (thrown: unknown) => thrown as HttpError,
    );
    expect(error.attempts).toBe(2);
    expect(error.message).not.toContain('hunter2');
    http.finish();
});
