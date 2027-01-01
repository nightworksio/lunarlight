import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import { thrown } from '../../tools/thrown.ts';
import {
    type Admission,
    Backoff,
    Breaker,
    MOST_INSTANT,
    type Outcome,
    Target,
    Trip,
    UnreadableBreaker,
} from '../src/index.ts';

/** Two failures, a pause of 10 s doubling to 40 s, not jittered, and a trial held for 5 s. */
const trip = new Trip(2, new Backoff(10_000, 40_000), 5_000);

/** `breaker` after a request let through at `now` came to `outcome` at once. */
function asked(breaker: Breaker, now: number, outcome: Outcome, held: Trip = trip): Breaker {
    const admitted = breaker.admit(held, now);
    return admitted.breaker.settle(held, admitted, outcome, now);
}

const failedAbout = (name: string): Outcome => ({ kind: 'failed', target: Target.of(name) });

/** A breaker that opened at 0 for 10 s, after two failures about `a` and `b`. */
const opened = (): Breaker =>
    asked(asked(Breaker.CLOSED, 0, failedAbout('a')), 0, failedAbout('b'));

test("the constants are the crate's", () => {
    const table = tables('backoff');
    const standard = Trip.STANDARD;
    expect(table['STANDARD_TRIP']).toEqual({
        failures: standard.failures,
        first_ms: standard.pause.first,
        jitter: standard.pause.jitter,
        longest_ms: standard.pause.longest,
        trial_ms: standard.trial,
    });
    expect(table['MOST_INSTANT_MS']).toBe(MOST_INSTANT);
    const closed = Breaker.CLOSED.admit(trip, 0);
    const open = opened().admit(trip, 0);
    const trial = opened().admit(trip, 10_000);
    const trying = trial.breaker.admit(trip, 10_000);
    expect(table['ADMISSION_KINDS']).toEqual([closed, trial, open, trying].map(({ kind }) => kind));
    const outcomes: Outcome[] = [
        { kind: 'answered' },
        { kind: 'failed' },
        { kind: 'throttled' },
        { kind: 'untold' },
    ];
    expect(table['OUTCOMES']).toEqual(outcomes.map(({ kind }) => kind));
});

test('a trial holds the breaker alone until it is answered or its hold runs out', () => {
    const breaker = opened();
    expect([breaker.failures, breaker.trips, breaker.openUntil, breaker.trialUntil]).toEqual([
        2,
        1,
        10_000,
        undefined,
    ]);
    expect(breaker.target?.get()).toBe(Target.of('b').get());
    const open = breaker.admit(trip, 9_999);
    expect([open.kind, open.until, open.admitted, open.breaker]).toEqual([
        'open',
        10_000,
        false,
        breaker,
    ]);
    const trial = breaker.admit(trip, 10_000);
    expect([trial.kind, trial.until, trial.admitted]).toEqual(['trial', 15_000, true]);
    const trying = trial.breaker.admit(trip, 14_999);
    expect([trying.kind, trying.until]).toEqual(['trying', 15_000]);
    const next = trial.breaker.admit(trip, 15_000);
    expect([next.kind, next.until]).toEqual(['trial', 20_000]);
    // The lost trial's failure, late, is not the trial's.
    const late = next.breaker.settle(trip, trial, { kind: 'failed' }, 16_000);
    expect(late).toBe(next.breaker);
    expect(late.settle(trip, next, { kind: 'answered' }, 16_000)).toBe(Breaker.CLOSED);
    expect(breaker.admit(new Trip(2, trip.pause, 0), 10_000).until).toBe(10_001);
});

test('a trial untold, or failed about the target the breaker opened on, gives its hold back', () => {
    const trial = opened().admit(trip, 10_000);
    const outcomes: Outcome[] = [{ kind: 'untold' }, failedAbout('b')];
    for (const outcome of outcomes) {
        const back = trial.breaker.settle(trip, trial, outcome, 11_000);
        expect(back).not.toBe(trial.breaker);
        expect([back.failures, back.trips]).toEqual([2, 1]);
        expect([back.openUntil, back.trialUntil]).toEqual([10_000, undefined]);
        expect(back.target?.get()).toBe(Target.of('b').get());
    }
    // A request that was no trial held nothing, and gives nothing back.
    const counted = asked(Breaker.CLOSED, 0, failedAbout('a'));
    expect(asked(counted, 0, failedAbout('a'))).toBe(counted);
    expect(asked(counted, 0, { kind: 'untold' })).toBe(counted);
});

test('a rate limit that names no time leaves it as it is and hands the trial on', () => {
    const counted = asked(Breaker.CLOSED, 0, failedAbout('a'));
    expect(asked(counted, 1, { kind: 'throttled', after: 0 })).toBe(counted);
    expect(asked(counted, 1, { kind: 'throttled', after: 1 }).openUntil).toBe(2);
    const trial = opened().admit(trip, 10_000);
    const back = trial.breaker.settle(trip, trial, { kind: 'throttled', after: 0 }, 10_000);
    expect([back.trips, back.openUntil, back.trialUntil]).toEqual([1, 10_000, undefined]);
    expect(back.admit(trip, 10_001).kind).toBe('trial');
});

test('a closed breaker counts failures about another target, and nothing else', () => {
    let breaker = Breaker.CLOSED;
    for (let i = 0; i < 5; i++) {
        breaker = asked(breaker, 0, failedAbout('a'));
    }
    expect([breaker.failures, breaker.openUntil]).toEqual([1, undefined]);
    expect(asked(breaker, 0, { kind: 'untold' })).toBe(breaker);
    const closed = asked(breaker, 0, { kind: 'answered' });
    expect(closed.admit(trip, 0)).toMatchObject({
        kind: 'closed',
        until: undefined,
        admitted: true,
    });
    const once = new Trip(0, trip.pause, 1);
    expect(asked(Breaker.CLOSED, 0, { kind: 'failed' }, once).openUntil).toBe(10_000);
});

test('a rate limit opens it at once, and a late one extends the pause', () => {
    expect(asked(Breaker.CLOSED, 0, { kind: 'throttled', after: 25_000 }).openUntil).toBe(25_000);
    expect(asked(Breaker.CLOSED, 0, { kind: 'throttled', after: 3_600_000 }).openUntil).toBe(
        40_000,
    );
    const unnamed = asked(Breaker.CLOSED, 0, { kind: 'throttled' });
    expect([unnamed.openUntil, unnamed.trips, unnamed.failures]).toEqual([10_000, 1, 0]);
    const early = Breaker.CLOSED.admit(trip, 0);
    const trial = opened().admit(trip, 10_000);
    let breaker = trial.breaker.settle(trip, early, { kind: 'throttled', after: 30_000 }, 10_500);
    expect([breaker.openUntil, breaker.trialUntil, breaker.trips]).toEqual([40_500, 15_000, 1]);
    breaker = breaker.settle(trip, early, { kind: 'throttled', after: 1 }, 10_600);
    expect(breaker.openUntil).toBe(40_500);
    const failed = breaker.settle(trip, trial, { kind: 'failed' }, 11_000);
    expect([failed.failures, failed.openUntil, failed.trialUntil]).toEqual([3, 40_500, undefined]);
    const handed = trial.breaker.settle(trip, trial, failedAbout('b'), 11_000);
    expect([handed.trialUntil, handed.trips]).toEqual([undefined, 1]);
    expect(
        trial.breaker.settle(trip, trial, { kind: 'untold' }, 11_000).trialUntil,
    ).toBeUndefined();
    const refused = breaker.admit(trip, 11_000);
    expect(breaker.settle(trip, refused, { kind: 'answered' }, 11_000)).toBe(breaker);
});

test('requests refused together for a rate limit open it once', () => {
    const together = Array.from({ length: 50 }, () => Breaker.CLOSED.admit(trip, 0));
    let breaker = Breaker.CLOSED;
    for (const [now, admitted] of together.entries()) {
        breaker = breaker.settle(trip, admitted, { kind: 'throttled' }, now);
    }
    // The first opened it, and the rest name no wait to extend it by.
    expect([breaker.trips, breaker.openUntil]).toEqual([1, 10_000]);
    // The next pause is the second, and not the longest.
    const second = asked(breaker, 10_000, { kind: 'throttled' });
    expect([second.trips, second.openUntil, second.trialUntil]).toEqual([2, 30_000, undefined]);
});

test('every instant is held to the latest a breaker holds', () => {
    const longest = new Trip(1, new Backoff(MOST_INSTANT, MOST_INSTANT), MOST_INSTANT);
    const breaker = asked(Breaker.CLOSED, MOST_INSTANT + 2, { kind: 'failed' }, longest);
    expect(breaker.openUntil).toBe(MOST_INSTANT);
    expect(breaker.admit(longest, MOST_INSTANT).until).toBe(MOST_INSTANT);
    const kept = Breaker.from({ failures: 0, trips: 1, open_until_ms: 0 });
    expect(kept.admit(trip, -5).until).toBe(5_000);
});

test('a breaker is kept as the same JSON in every language', () => {
    const breaker = opened().admit(trip, 10_000).breaker;
    const kept = {
        failures: 2,
        trips: 1,
        open_until_ms: 10_000,
        trial_until_ms: 15_000,
        target: Target.of('b').get(),
    };
    expect(breaker.toJSON()).toEqual(kept);
    expect(JSON.stringify(breaker)).toBe(JSON.stringify(kept));
    expect(Breaker.from(JSON.parse(JSON.stringify(breaker)))).toEqual(breaker);
    expect(JSON.stringify(Breaker.CLOSED)).toBe(
        '{"failures":0,"trips":0,"open_until_ms":null,"trial_until_ms":null,"target":null}',
    );
    expect(Breaker.from({ failures: 3, trips: 0 }).failures).toBe(3);
});

test('a kept breaker that is none is refused as unreadable', () => {
    const refused: [unknown, string][] = [
        [[1], 'a kept breaker is an object'],
        ['{}', 'a kept breaker is an object'],
        [null, 'a kept breaker is an object'],
        [{}, 'a kept breaker holds its failures'],
        [{ failures: 0, trips: 0, more: 1 }, 'a kept breaker holds no more'],
        [
            { failures: -1, trips: 0 },
            "a kept breaker's failures is a number from 0 to 4294967295, not -1",
        ],
        [{ failures: 0, trips: 0x1_00_00_00_00 }, 'not 4294967296'],
        [{ failures: 0, trips: 0, open_until_ms: MOST_INSTANT + 1 }, 'not 9007199254740992'],
        [{ failures: 0, trips: 0, trial_until_ms: 1.5 }, 'not 1.5'],
        [{ failures: 0, trips: 0, target: -1 }, 'target is a number from 0 to 4294967295'],
        [{ failures: '1', trips: 0 }, 'not "1"'],
        [{ failures: 1n, trips: 0 }, 'not bigint'],
        [{ failures: [1], trips: 0 }, 'not array'],
        [{ failures: { a: 1 }, trips: 0 }, 'not object'],
        [{ failures: true, trips: 0 }, 'not true'],
        [{ failures: 'x'.repeat(40), trips: 0 }, `not "${'x'.repeat(32)}"…`],
        [{ failures: 'x'.repeat(32), trips: 0 }, `not "${'x'.repeat(32)}"`],
    ];
    for (const [kept, said] of refused) {
        expect(() => Breaker.from(kept)).toThrow(UnreadableBreaker);
        expect(() => Breaker.from(kept)).toThrow(said);
    }
    expect(new UnreadableBreaker('').kind).toBe('unreadable');
});

test("what Rust's types hold is refused", () => {
    const standard = Backoff.STANDARD;
    const refused: [() => unknown, string][] = [
        [() => new Trip(-1, standard, 1), 'the failures that open a breaker are a count'],
        [() => new Trip(0x1_00_00_00_00, standard, 1), 'not 4294967296'],
        [() => new Trip(0.5, standard, 1), 'not 0.5'],
        [() => new Trip(1, standard, -1), 'a trial is a count of milliseconds'],
        [
            () => asked(Breaker.CLOSED, 0, { kind: 'throttled', after: -1 }),
            'the wait a rate limit names',
        ],
        [() => Target.hashed(0x1_00_00_00_00), "a target's hash is a number from 0 to 4294967295"],
        [() => Target.hashed(-1), 'not -1'],
        [() => Target.hashed(0.5), 'not 0.5'],
        [() => Breaker.CLOSED.admit(trip, 0.5), 'the time is a whole number of milliseconds'],
        [() => Breaker.CLOSED.admit(trip, Number.NaN), 'not NaN'],
        [
            () =>
                Breaker.CLOSED.settle(
                    trip,
                    Breaker.CLOSED.admit(trip, 0),
                    { kind: 'answered' },
                    0,
                    0x1_00_00,
                ),
            'a draw is a number from 0 to 65535',
        ],
    ];
    for (const [call, said] of refused) {
        expect(call).toThrow(RangeError);
        expect(call).toThrow(said);
    }
});

test('a target is its FNV-1a hash', () => {
    expect(['', 'a', 'foobar', 'é'].map((name) => Target.of(name).get())).toEqual([
        0x81_1c_9d_c5, 0xe4_0c_29_2c, 0xbf_9c_f9_68, 0x1e_9d_e8_c1,
    ]);
    expect(Target.hashed(7).get()).toBe(7);
    expect(Target.hashed(0xff_ff_ff_ff).get()).toBe(0xff_ff_ff_ff);
});

test('a half-open breaker never holds two trials at once', () => {
    // Many runs of requests let through and answered in any order, at times that only go forward,
    // some never answered at all: no trial is let through while another's hold has not run out,
    // unless the breaker closed in between.
    let seed = 0x0b_4e_a4_e2;
    const below = (bound: number): number => {
        seed = (Math.imul(seed, 1_103_515_245) + 12_345) >>> 0;
        return Math.floor((seed / 0x1_00_00_00_00) * bound);
    };
    let tried = 0;
    for (let run = 0; run < 200; run++) {
        let breaker = Breaker.CLOSED;
        let now = 1_800_000_000_000;
        let out: Admission[] = [];
        let trials: Admission[] = [];
        for (let step = 0; step < 200; step++) {
            now += below(8_000);
            if (below(2) === 0 || out.length === 0) {
                breaker = Breaker.from(JSON.parse(JSON.stringify(breaker)));
                const admitted = breaker.admit(trip, now);
                breaker = admitted.breaker;
                if (admitted.kind === 'trial') {
                    expect(trials.filter((held) => (held.until ?? 0) > now)).toEqual([]);
                    trials.push(admitted);
                    tried++;
                }
                if (admitted.admitted) {
                    out.push(admitted);
                }
                continue;
            }
            const settled = out[below(out.length)];
            out = out.filter((admitted) => admitted !== settled);
            trials = trials.filter((admitted) => admitted !== settled);
            const outcomes: (Outcome | undefined)[] = [
                { kind: 'answered' },
                { kind: 'untold' },
                { kind: 'throttled', after: below(50_000) },
                undefined,
                failedAbout(['a', 'b', 'c'][below(3)] ?? 'a'),
                failedAbout(['a', 'b', 'c'][below(3)] ?? 'a'),
            ];
            const outcome = outcomes[below(outcomes.length)];
            if (settled === undefined || outcome === undefined) {
                continue;
            }
            breaker = breaker.settle(trip, settled, outcome, now, below(0x1_00_00));
            if (breaker.openUntil === undefined) {
                trials = [];
            }
        }
    }
    expect(tried).toBeGreaterThan(400);
});

test('a closed breaker kept with a trial holds none once it opens', () => {
    const once = new Trip(1, new Backoff(10_000, 40_000), 5_000);
    const kept = Breaker.from({ failures: 0, trips: 0, trial_until_ms: 50_000 });
    expect(kept.trialUntil).toBe(50_000);
    const breaker = asked(kept, 0, failedAbout('a'), once);
    expect([breaker.openUntil, breaker.trialUntil]).toEqual([10_000, undefined]);
});

test('the bounds of a hash and of the failures that open a breaker are taken', () => {
    expect(Target.hashed(0).get()).toBe(0);
    expect(new Trip(0xff_ff_ff_ff, Backoff.STANDARD, 1).failures).toBe(0xff_ff_ff_ff);
});

test('a refusal of a kept breaker says what it holds, as it is written', () => {
    const said = (kept: unknown): string => (thrown(() => Breaker.from(kept)) as Error).message;
    expect(said({ failures: 0, trips: 0, more: 1, less: 2 })).toBe(
        'a kept breaker holds no more, less',
    );
    expect(said({ failures: 'abc', trips: 0 })).toBe(
        `a kept breaker's failures is a number from 0 to 4294967295, not "abc"`,
    );
    expect(said({ failures: 'x'.repeat(33), trips: 0 })).toBe(
        `a kept breaker's failures is a number from 0 to 4294967295, not "${'x'.repeat(32)}"…`,
    );
});
