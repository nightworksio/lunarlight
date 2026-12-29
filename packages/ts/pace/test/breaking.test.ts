import { StoppedClock, StoppedTimer } from '@nightworksio/lunarlight-clock';
import { HeaderError, HttpError, HttpRequest, withHeader } from '@nightworksio/lunarlight-http';
import { Code } from '@nightworksio/lunarlight-problem';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { Scripted } from '../../tools/flows.ts';
import { rejected } from '../../tools/thrown.ts';
import { drawing } from '../../tools/vectors.ts';
import {
    Backoff,
    Breaker,
    Breaking,
    Held,
    Hint,
    type Kept,
    KeptError,
    type Outcome,
    Retrying,
    Target,
    Trip,
    Tripped,
    outcome,
} from '../src/index.ts';
import { NOTES, answer, answering, heard, request } from './scripted.ts';

const SECOND = 1000;
const TRIP = new Trip(2, new Backoff(10 * SECOND, 40 * SECOND), 5 * SECOND);
const CODE = Code.declared({
    code: 'ACME-3',
    status: 503,
    title: 'Tripped',
    docs: 'Wait.',
    index: 'https://acme.example/errors',
});

/** A clock at `at` milliseconds since 1970. */
function clockAt(at = 0): StoppedClock {
    return new StoppedClock(new Date(at));
}

/** The status `breaking` answered a request with, or the kind and the reason of the error it threw. */
async function sent(breaking: Breaking, sending = request()): Promise<number | [string, string]> {
    const told = await heard(breaking.send, sending);
    return typeof told === 'number' ? told : [told.kind, told.reason];
}

/**
 * A store that keeps a breaker as a shared one would, and fails or loses as it is told: a read or a
 * write that throws what it is given, and writes another wins first, each putting what it wrote in
 * place.
 */
class FakeKept implements Kept {
    writes = 0;
    #breaker: Breaker;
    #failReads: Error | undefined;
    #failWrites: Error | undefined;
    #losses = 0;
    #kept = 0;
    #winner: Breaker = Breaker.CLOSED;

    constructor(breaker: Breaker = Breaker.CLOSED) {
        this.#breaker = breaker;
    }

    breaker(): Breaker {
        return this.#breaker;
    }

    failReads(error: Error): void {
        this.#failReads = error;
    }

    /** Fails every write after the first `kept` of them with `error`. */
    failWrites(error: Error, kept = 0): void {
        this.#failWrites = error;
        this.#kept = kept;
    }

    lose(times: number, winner: Breaker): void {
        this.#losses = times;
        this.#winner = winner;
    }

    async read(): Promise<Breaker> {
        await Promise.resolve();
        if (this.#failReads !== undefined) {
            throw this.#failReads;
        }
        return this.#breaker;
    }

    async swap(read: Breaker, now: Breaker): Promise<boolean> {
        await Promise.resolve();
        this.writes++;
        if (this.#failWrites !== undefined && this.writes > this.#kept) {
            throw this.#failWrites;
        }
        if (this.#losses > 0) {
            this.#losses--;
            this.#breaker = this.#winner;
            return false;
        }
        const still = JSON.stringify(this.#breaker) === JSON.stringify(read);
        if (still) {
            this.#breaker = now;
        }
        return still;
    }
}

/** A breaker that opened at 1970 for ten seconds, so half-open from then on. */
function halfOpen(): Breaker {
    let breaker = Breaker.CLOSED;
    for (let failures = 0; failures < 2; failures++) {
        const admitted = breaker.admit(TRIP, 0);
        breaker = admitted.breaker.settle(TRIP, admitted, { kind: 'failed' }, 0);
    }
    return breaker;
}

test('a request whose header cannot be written is refused before the breaker is read', async () => {
    const http = answering(503, 500);
    const held = new Held();
    const breaking = new Breaking(http.send, clockAt(), held, TRIP);
    const unwritten = new HttpRequest({
        method: 'GET',
        url: SecretText.of(NOTES),
        headers: [['User-Agent', SecretText.of('bot\n1')]],
    });
    expect(await rejected(breaking.send(unwritten))).toBeInstanceOf(HeaderError);
    expect(http.sent).toHaveLength(0);
    expect(held.breaker()).toBe(Breaker.CLOSED);
    // Open, the breaker is not what refuses it either.
    expect(await sent(breaking)).toBe(503);
    expect(await sent(breaking)).toBe(500);
    expect(await rejected(breaking.send(unwritten))).toBeInstanceOf(HeaderError);
    http.finish();
});

test('a request that would take a bound secret elsewhere is refused before the breaker is read', async () => {
    const http = answering(503);
    const held = new Held();
    const breaking = new Breaking(http.send, clockAt(), held, TRIP);
    const key = Secret.named('API_KEY', 'not-a-real-key').onlyTo(['elsewhere.example']);
    const bound = withHeader(request(), 'X-Api-Key', SecretText.of(key));
    const refused = await rejected(breaking.send(bound));
    expect(refused).toMatchObject({ kind: 'refused' });
    expect(refused instanceof HttpError && refused.misdirected?.secretName).toBe('API_KEY');
    expect(http.sent).toHaveLength(0);
    expect(held.breaker()).toBe(Breaker.CLOSED);
    expect(await sent(breaking)).toBe(503);
    http.finish();
});

test("it opens after the trip's failures and refuses without asking", async () => {
    const http = answering(503, 500);
    const held = new Held();
    const breaking = new Breaking(http.send, clockAt(), held, TRIP);
    expect(await sent(breaking)).toBe(503);
    expect(await sent(breaking)).toBe(500);
    expect(await sent(breaking)).toEqual([
        'refused',
        'the breaker is open until 1970-01-01T00:00:10Z',
    ]);
    expect(http.sent).toHaveLength(2);
    expect(held.breaker().trips).toBe(1);
    http.finish();
});

test('a trial closes it and one at a time is let through', async () => {
    const http = answering(503, 503, 200, 200);
    const clock = clockAt();
    const held = new Held();
    const breaking = new Breaking(http.send, clock, held, TRIP);
    await sent(breaking);
    await sent(breaking);
    clock.advance(10 * SECOND + 500);
    const trial = await breaking.admit();
    expect(trial.kind).toBe('trial');
    const trying = (await rejected(breaking.admit())) as Tripped;
    expect([trying.kind, trying.until?.getTime(), trying.message]).toEqual([
        'trying',
        15_500,
        'the breaker is half-open, and another request is its trial until 1970-01-01T00:00:15.5Z',
    ]);
    await breaking.settle(trial, { kind: 'answered' });
    expect(held.breaker()).toBe(Breaker.CLOSED);
    expect(await sent(breaking)).toBe(200);
    expect(await sent(breaking)).toBe(200);
    http.finish();
});

test('which answers are failures', () => {
    const failed: Outcome = { kind: 'failed' };
    const answered: Outcome = { kind: 'answered' };
    for (const [answers, expected] of [
        [answer(500), failed],
        [answer(503), failed],
        [answer(599), failed],
        [answer(408), failed],
        [answer(501), answered],
        [answer(600), answered],
        [answer(200), answered],
        [answer(304), answered],
        [answer(400), answered],
        [answer(401), answered],
        [answer(404), answered],
        [answer(499), answered],
        [answer(429), { kind: 'throttled', after: undefined }],
        [answer(429, [['retry-after', '120']]), { kind: 'throttled', after: 120 * SECOND }],
        [answer(429, [['retry-after', '1.0019']]), { kind: 'throttled', after: 1001 }],
        [answer(403, [['retry-after', '30']]), { kind: 'throttled', after: 30 * SECOND }],
        [answer(403, [['x-ratelimit-remaining', '0']]), { kind: 'throttled', after: undefined }],
        [answer(403), answered],
        [answer(503, [['retry-after', '30']]), failed],
    ] as const) {
        expect(outcome(answers), String(answers.status)).toEqual(expected);
    }
    for (const [as, expected] of [
        ['unsendable', { kind: 'untold' }],
        ['refused', { kind: 'untold' }],
        ['unconnected', failed],
        ['broken', failed],
        ['timed_out', failed],
    ] as const) {
        expect(outcome(new HttpError(as, NOTES, 'nothing'))).toEqual(expected);
    }
    // A wait longer than any a breaker holds is the longest it holds.
    const endless = answer(429, [['retry-after', '99999999999999999']]);
    expect(outcome(endless)).toEqual({ kind: 'throttled', after: 2 ** 53 - 1 });
    expect(outcome(answer(429, [['retry-after', '9007199254740.991']]))).toEqual({
        kind: 'throttled',
        after: 2 ** 53 - 1,
    });
});

test('a hint reads a rate limit in a body', () => {
    const limited = Hint.rateLimited(['errors', 'type'], 'RATE_LIMITED');
    const wait = Hint.seconds(['retry_in']);
    const graphql = answer(200, [], '{"errors":[{"type":"RATE_LIMITED"}],"retry_in":7}');
    expect(outcome(graphql, [limited, wait])).toEqual({ kind: 'throttled', after: 7 * SECOND });
    expect(outcome(graphql, [limited])).toEqual({ kind: 'throttled', after: undefined });
    expect(outcome(graphql, [])).toEqual({ kind: 'answered' });
    // A 403 whose wait a hint reads is a rate limit, and one without is not.
    expect(outcome(answer(403, [], '{"retry_in":3}'), [wait])).toEqual({
        kind: 'throttled',
        after: 3 * SECOND,
    });
    expect(outcome(answer(500, [], '{"retry_in":3}'), [wait])).toEqual({ kind: 'failed' });
    const headed = answer(429, [['retry-after', '9']]);
    expect(outcome(headed, [Hint.seconds(['none'])])).toEqual({
        kind: 'throttled',
        after: 9 * SECOND,
    });
});

test("a rate limit's reset is read unless it is turned off", async () => {
    const reset = answer(429, [['ratelimit-reset', '45']]);
    expect(outcome(reset)).toEqual({ kind: 'throttled', after: 45 * SECOND });
    expect(outcome(reset, [], false)).toEqual({ kind: 'throttled', after: undefined });
    const after = answer(429, [
        ['retry-after', '3'],
        ['ratelimit-reset', '45'],
    ]);
    expect(outcome(after, [], false)).toEqual({ kind: 'throttled', after: 3 * SECOND });
    const http = new Scripted(reset, reset);
    const [read, unread] = [new Held(), new Held()];
    expect(await sent(new Breaking(http.send, clockAt(), read, TRIP))).toBe(429);
    expect(await sent(new Breaking(http.send, clockAt(), unread, TRIP).reset(false))).toBe(429);
    expect(read.breaker().openUntil).toBe(45 * SECOND);
    expect(unread.breaker().openUntil).not.toBe(45 * SECOND);
    http.finish();
});

test('a rate limit opens it at once for the wait named, and a hint of the breaker reads it', async () => {
    const http = new Scripted(answer(429, [['retry-after', '25']]));
    const held = new Held();
    const breaking = new Breaking(http.send, clockAt(), held, TRIP);
    expect(await sent(breaking)).toBe(429);
    expect(held.breaker().openUntil).toBe(25 * SECOND);
    expect(((await sent(breaking)) as [string, string])[0]).toBe('refused');
    http.finish();
    const graphql = new Scripted(
        answer(200, [], '{"errors":[{"type":"RATE_LIMITED"}],"retry_in":7}'),
    );
    const hinted = new Held();
    const read = new Breaking(graphql.send, clockAt(), hinted, TRIP)
        .hinted(Hint.rateLimited(['errors', 'type'], 'RATE_LIMITED'))
        .hinted(Hint.seconds(['retry_in']));
    expect(await sent(read)).toBe(200);
    expect(hinted.breaker().openUntil).toBe(7 * SECOND);
    graphql.finish();
});

test('a failure is counted against its target', async () => {
    const http = answering(503, 503, 503);
    const held = new Held();
    const site = (sending: ReturnType<typeof request>) =>
        Target.of(sending.url.expose().endsWith('other') ? 'other' : 'one');
    const breaking = new Breaking(http.send, clockAt(), held, TRIP).targeted(site);
    for (let sending = 0; sending < 3; sending++) {
        expect(await sent(breaking)).toBe(503);
    }
    expect(held.breaker().failures).toBe(1);
    expect(held.breaker().target?.get()).toBe(Target.of('one').get());
    const other = answering(503);
    const elsewhere = new Breaking(other.send, clockAt(), held, TRIP).targeted(site);
    expect(await sent(elsewhere, request('GET', `${NOTES}?other`))).toBe(503);
    expect(held.breaker().trips).toBe(1);
    http.finish();
    other.finish();
});

test('a jittered pause is moved by a draw from the source', async () => {
    const trip = new Trip(2, new Backoff(10 * SECOND, 40 * SECOND, true), 5 * SECOND);
    const http = answering(503, 503);
    const held = new Held();
    const breaking = new Breaking(http.send, clockAt(), held, trip).drawing(drawing('00008000'));
    await sent(breaking);
    await sent(breaking);
    // Ten seconds jittered with a draw of 32,768: half, and half of the half.
    expect(held.breaker().openUntil).toBe(7500);
    const whole = new Held();
    const again = answering(503, 503);
    const undrawn = new Breaking(again.send, clockAt(), whole, trip);
    await sent(undrawn);
    await sent(undrawn);
    expect(whole.breaker().openUntil).toBe(10 * SECOND);
    http.finish();
    again.finish();
});

test('a refused request says nothing of the service', async () => {
    const http = new Scripted(new HttpError('refused', NOTES, 'the policy says no'));
    const held = new Held();
    const breaking = new Breaking(http.send, clockAt(), held, TRIP);
    expect(await sent(breaking)).toEqual(['refused', 'the policy says no']);
    expect(held.breaker()).toBe(Breaker.CLOSED);
    http.finish();
});

test('anything else a sender throws tells nothing of the service, and gives the trial back', async () => {
    const thrownBySender = new TypeError('not an answer');
    const http = new Scripted(thrownBySender, answer(200));
    const clock = clockAt(60 * SECOND);
    const kept = new FakeKept(halfOpen());
    const breaking = new Breaking(http.send, clock, kept, TRIP);
    expect(await rejected(breaking.send(request()))).toBe(thrownBySender);
    // The trial was given back, so another goes at once, and closes it.
    expect(kept.breaker().trialUntil).toBeUndefined();
    expect(await sent(breaking)).toBe(200);
    expect(kept.breaker()).toBe(Breaker.CLOSED);
    http.finish();
});

test('a store that fails as the trial is given back leaves what the sender threw', async () => {
    const thrownBySender = new TypeError('not an answer');
    const http = new Scripted(thrownBySender);
    // The trial's hold is kept, and giving it back is not.
    const kept = new FakeKept(halfOpen());
    kept.failWrites(new KeptError('the store is read-only'), 1);
    const breaking = new Breaking(http.send, clockAt(60 * SECOND), kept, TRIP);
    expect(await rejected(breaking.send(request()))).toBe(thrownBySender);
    expect(kept.writes).toBe(2);
    expect(kept.breaker().trialUntil).toBe(65 * SECOND);
    http.finish();
});

test('inside a retrying sender a refused request is not sent again', async () => {
    const http = answering(503, 503);
    const clock = clockAt();
    const held = new Held();
    const breaking = new Breaking(http.send, clock, held, TRIP);
    const retrying = new Retrying(breaking.send, clock, new StoppedTimer(clock));
    const error = (await rejected(retrying.send(request()))) as HttpError;
    expect([error.kind, error.attempts]).toEqual(['refused', 3]);
    expect(http.sent).toHaveLength(2);
    http.finish();
});

test('a held breaker is swapped only where it is still what was read', async () => {
    const limited = halfOpen();
    const held = new Held(limited);
    const read = await held.read();
    expect(read).toBe(limited);
    expect(await held.swap(Breaker.CLOSED, Breaker.CLOSED)).toBe(false);
    expect(held.breaker()).toBe(read);
    expect(await held.swap(Breaker.from(JSON.parse(JSON.stringify(read))), Breaker.CLOSED)).toBe(
        true,
    );
    expect(held.breaker()).toBe(Breaker.CLOSED);
});

test('a store that cannot be read refuses every request, and prints no credential of its own', async () => {
    const http = new Scripted();
    const kept = new FakeKept();
    kept.failReads(new KeptError('postgres://keeper:hunter2@db.example/breakers is down'));
    const breaking = new Breaking(http.send, clockAt(), kept, TRIP);
    for (let sending = 0; sending < 2; sending++) {
        const [kind, reason] = (await sent(breaking)) as [string, string];
        expect(kind).toBe('refused');
        expect(reason.startsWith("the breaker's state could not be kept: ")).toBe(true);
        expect(reason).not.toContain('hunter2');
    }
    const tripped = (await rejected(breaking.admit())) as Tripped;
    expect([tripped.kind, tripped.until, tripped.cause?.kind]).toEqual([
        'unkept',
        undefined,
        'unkept',
    ]);
    http.finish();
});

test("whatever a store rejects with is taken as its failure, in the store's words", async () => {
    for (const [failure, said] of [
        [new TypeError('the socket closed'), 'TypeError: the socket closed'],
        [new Error('token=ghp_0123456789abcdefghijklmnopqrstuvwxyzAB'), 'Error: token='],
    ] as const) {
        const kept = new FakeKept();
        kept.failReads(failure);
        const tripped = (await rejected(
            new Breaking(new Scripted().send, clockAt(), kept, TRIP).admit(),
        )) as Tripped;
        expect(tripped.cause).toBeInstanceOf(KeptError);
        expect(tripped.message.startsWith(`the breaker's state could not be kept: ${said}`)).toBe(
            true,
        );
        expect(tripped.message).not.toContain('ghp_0123');
    }
});

test('a trial whose hold is lost to another is asked again', async () => {
    const http = new Scripted();
    const kept = new FakeKept(halfOpen());
    // Another closes the breaker before this trial's hold lands: read again, the request goes as one
    // through a closed breaker, which writes nothing.
    kept.lose(1, Breaker.CLOSED);
    const breaking = new Breaking(http.send, clockAt(60 * SECOND), kept, TRIP);
    expect((await breaking.admit()).kind).toBe('closed');
    expect(kept.writes).toBe(1);
    expect(kept.breaker()).toBe(Breaker.CLOSED);
    http.finish();
});

test('a store that loses every change refuses the request', async () => {
    const http = new Scripted();
    const kept = new FakeKept(halfOpen());
    kept.lose(Number.MAX_SAFE_INTEGER, halfOpen());
    const breaking = new Breaking(http.send, clockAt(60 * SECOND), kept, TRIP);
    const tripped = (await rejected(breaking.admit())) as Tripped;
    expect(tripped.message).toBe(
        "the breaker's state could not be kept: the breaker was changed by another each of the 8 times it was read",
    );
    expect(kept.writes).toBe(8);
    expect(((await sent(breaking)) as [string, string])[0]).toBe('refused');
    http.finish();
});

test('a store that fails after the request went leaves the answer', async () => {
    const http = answering(503, 503, 200);
    const kept = new FakeKept();
    kept.failWrites(new KeptError('the store is read-only'));
    const breaking = new Breaking(http.send, clockAt(), kept, TRIP);
    // Each failure is lost, and each answer is still the answer: the breaker never opens, and the next
    // request goes.
    for (const status of [503, 503, 200]) {
        expect(await sent(breaking)).toBe(status);
    }
    const settled = (await rejected(
        breaking.settle(await breaking.admit(), { kind: 'failed' }),
    )) as KeptError;
    expect(settled.message).toBe('the store is read-only');
    expect(kept.breaker()).toBe(Breaker.CLOSED);
    http.finish();
});

test('a clock that reads no time is thrown on as it came, and refuses nothing', async () => {
    const http = new Scripted();
    const broken = { now: () => new Date(Number.NaN) };
    const breaking = new Breaking(http.send, broken, new Held(halfOpen()), TRIP);
    expect(await rejected(breaking.admit())).toBeInstanceOf(RangeError);
    expect(await rejected(breaking.send(request()))).toBeInstanceOf(RangeError);
    http.finish();
});

test('a breaker open past the latest date is open until the latest date', async () => {
    const endless = new Trip(1, new Backoff(2 ** 53 - 1, 2 ** 53 - 1), SECOND);
    const http = answering(503);
    const breaking = new Breaking(http.send, clockAt(), new Held(), endless);
    await sent(breaking);
    const tripped = (await rejected(breaking.admit())) as Tripped;
    // The last millisecond of the latest second a timestamp holds, as a date holds no finer.
    expect(tripped.message).toBe('the breaker is open until 9999-12-30T22:00:00.999Z');
    expect(tripped.until?.getTime()).toBe(253_402_207_200_999);
    http.finish();
});

test('a refusal names its kind and nothing of the request, and says what to do', () => {
    const unkept = Tripped.unkept(
        new KeptError('token=ghp_0123456789abcdefghijklmnopqrstuvwxyzAB'),
    );
    expect([unkept.kind, unkept.name]).toEqual(['unkept', 'Tripped']);
    expect([new KeptError('').kind, new KeptError('').name]).toEqual(['unkept', 'KeptError']);
    expect(unkept.message).not.toContain('ghp_0123');
    expect(JSON.stringify(unkept)).not.toContain('ghp_0123');
    for (const [tripped, what, todo] of [
        [
            new Tripped('open', 0),
            'The request was not sent: the service failed too often, and is not asked for a while.',
            'Wait until the pause is over; a request then is let through to try the service.',
        ],
        [
            new Tripped('trying', 0),
            'The request was not sent: another request is trying whether the service is back.',
            "Wait for that request's answer, and ask again.",
        ],
        [
            Tripped.unkept(new KeptError('gone')),
            "The request was not sent: the breaker's state could not be read or written.",
            'Check the store the breaker is kept in: until it answers, no request goes through it.',
        ],
    ] as const) {
        const problem = tripped.explain(CODE);
        expect([problem.what, problem.means, problem.todo, problem.detail]).toEqual([
            what,
            'Nothing was sent, so nothing was changed there.',
            todo,
            tripped.message,
        ]);
    }
    const kept = new KeptError('postgres://keeper:hunter2@db.example is down').explain(CODE);
    expect([kept.what, kept.means, kept.todo]).toEqual([
        'The store the breaker is kept in did not answer.',
        'Whether the service may be asked is not known, so no request goes through the breaker.',
        'Check the store the breaker is kept in.',
    ]);
    expect(kept.detail).not.toContain('hunter2');
    for (const [at, shown] of [
        [1500, '1970-01-01T00:00:01.5Z'],
        [1007, '1970-01-01T00:00:01.007Z'],
        [1230, '1970-01-01T00:00:01.23Z'],
        [61_000, '1970-01-01T00:01:01Z'],
    ] as const) {
        expect(new Tripped('open', at).message).toBe(`the breaker is open until ${shown}`);
    }
});
