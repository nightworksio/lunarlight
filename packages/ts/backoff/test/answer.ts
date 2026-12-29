// What this package answers for a vector of `vectors/backoff/`, whose shapes are written at the
// head of `crates/lunarlight-backoff/tests/vectors.rs`. The kind of a case is its first directory,
// which `cases.ts` hands over as `kind`.

import { type Fields, fields, list, number, optional, text } from '../../tools/vectors.ts';
import {
    type Admission,
    Backoff,
    Breaker,
    Bucket,
    Jitter,
    type Outcome,
    Rate,
    type Taken,
    Target,
    Trip,
    share,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    switch (text(kind)) {
        case 'wait': {
            const { first_ms, longest_ms, jitter, failures, draw } = fields(rest, [
                'first_ms',
                'longest_ms',
                'jitter',
                'failures',
                'draw',
            ]);
            const backoff = new Backoff(number(first_ms), number(longest_ms), jitter === true);
            const drawn = draw === null ? undefined : number(draw);
            return { wait_ms: backoff.wait(number(failures), drawn) };
        }
        case 'jitter': {
            const { wait_ms, percent, draw } = fields(rest, ['wait_ms', 'percent', 'draw']);
            const jitter = Jitter.percent(number(percent));
            if (jitter === undefined) {
                throw new OutOfRange();
            }
            return { wait_ms: jitter.spread(number(wait_ms), number(draw)) };
        }
        case 'share': {
            const { whole_ms, draw } = fields(rest, ['whole_ms', 'draw']);
            return { wait_ms: share(number(whole_ms), number(draw)) };
        }
        case 'breaker':
            return stepped(rest);
        case 'kept': {
            // A kept breaker that is not one throws an `UnreadableBreaker`, whose kind is the error.
            const { kept } = fields(rest, ['kept']);
            return { breaker: Breaker.from(kept).toJSON() };
        }
        case 'target': {
            const { name } = fields(rest, ['name']);
            return { hash: Target.of(text(name)).get() };
        }
        case 'bucket':
            return filled(rest);
        case 'kept-bucket': {
            // A kept bucket that is not one throws an `UnreadableBucket`, whose kind is the error.
            const { kept } = fields(rest, ['kept']);
            return { bucket: Bucket.from(kept).toJSON() };
        }
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

/**
 * A breaker taken through its steps, each answered with the breaker after it, and an admission with
 * what it said.
 */
function stepped(input: Fields): unknown {
    const { trip: given, breaker: kept, steps } = fields(input, ['trip', 'breaker', 'steps']);
    const { failures, first_ms, longest_ms, jitter, trial_ms } = fields(given, [
        'failures',
        'first_ms',
        'longest_ms',
        'jitter',
        'trial_ms',
    ]);
    const pause = new Backoff(number(first_ms), number(longest_ms), jitter === true);
    const trip = new Trip(number(failures), pause, number(trial_ms));
    let breaker = kept === undefined || kept === null ? Breaker.CLOSED : Breaker.from(kept);
    const admissions = new Map<number, Admission>();
    return {
        steps: list(steps).map((step, at) => {
            const event = fields(step, [
                'at_ms',
                'event',
                'admission',
                'outcome',
                'target',
                'after_ms',
                'draw',
            ]);
            const { at_ms, event: named, admission, draw } = event;
            const now = number(at_ms);
            if (text(named) === 'admit') {
                const admitted = breaker.admit(trip, now);
                admissions.set(at, admitted);
                breaker = admitted.breaker;
                return {
                    admission: { kind: admitted.kind, until_ms: admitted.until ?? null },
                    breaker: breaker.toJSON(),
                };
            }
            const admitted = admissions.get(number(admission));
            if (admitted === undefined) {
                throw new TypeError(`no admission at step ${String(admission)}`);
            }
            breaker = breaker.settle(trip, admitted, outcome(event), now, maybe(draw));
            return { breaker: breaker.toJSON() };
        }),
    };
}

/** A bucket taken through its steps, each answered with the bucket after it. */
function filled(input: Fields): unknown {
    const { rate: given, bucket: kept, steps } = fields(input, ['rate', 'bucket', 'steps']);
    const { every_ms, burst } = fields(given, ['every_ms', 'burst']);
    const rate = new Rate(number(every_ms), number(burst));
    let bucket = kept === undefined ? Bucket.FULL : Bucket.from(kept);
    return {
        steps: list(steps).map((step) => {
            const { at_ms, event, cost } = fields(step, ['at_ms', 'event', 'cost']);
            let taken: Taken;
            switch (text(event)) {
                case 'give_back':
                    bucket = bucket.giveBack(rate, number(cost));
                    return { bucket: bucket.toJSON() };
                case 'turn': {
                    const [wait, after] = bucket.turn(rate, number(at_ms));
                    bucket = after;
                    return { turn: { wait_ms: wait }, bucket: bucket.toJSON() };
                }
                case 'take':
                    taken = bucket.take(rate, number(at_ms), number(cost));
                    break;
                case 'peek':
                    taken = bucket.peek(rate, number(at_ms), number(cost));
                    break;
                default:
                    throw new TypeError(`no event ${String(event)}`);
            }
            bucket = taken.bucket;
            return {
                taken: {
                    admitted: taken.admitted,
                    remaining: taken.remaining,
                    wait_ms: taken.wait ?? null,
                    full_in_ms: taken.fullIn,
                },
                bucket: bucket.toJSON(),
            };
        }),
    };
}

/** The outcome a step names. */
function outcome({ outcome: named, target, after_ms }: Fields): Outcome {
    const about = target === null ? undefined : optional(target);
    switch (text(named)) {
        case 'answered':
            return { kind: 'answered' };
        case 'failed':
            return { kind: 'failed', target: about === undefined ? undefined : Target.of(about) };
        case 'throttled':
            return { kind: 'throttled', after: maybe(after_ms) };
        case 'untold':
            return { kind: 'untold' };
        default:
            throw new TypeError(`no outcome ${String(named)}`);
    }
}

/** `value` as a number, where it is neither `null` nor left out. */
function maybe(value: unknown): number | undefined {
    return value === undefined || value === null ? undefined : number(value);
}

/** A share above all of a wait, which Rust's `Jitter::percent` answers with none. */
class OutOfRange extends Error {
    readonly kind = 'out_of_range';
}
