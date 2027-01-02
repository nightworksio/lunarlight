// How often a piece of work is tried, how long it waits between two tries, and whether a failure has
// it tried again: the one rule a queue's message and a workflow's step are each tried by.

import type { Backoff } from '@nightworksio/lunarlight-backoff';
import { counted } from '@nightworksio/lunarlight-shared';

import { type Failure, GivenUp, lasting } from './failure.ts';
import * as messages from './messages.ts';

/** The most tries a piece of work is counted in, as Rust's `u32` holds them. */
const MOST_TRIES = 0xff_ff_ff_ff;

/**
 * How many times a piece of work is tried in all, how long it waits before each try after the
 * first, and the longest wait a failure may name.
 *
 * It has no standard of its own: what tries work says how many times and how far apart, as a
 * queue's message may be spread over minutes where a workflow's step is waited for.
 */
export class Tries {
    /** How many times the work is tried, the first included. Neither 0 nor 1 tries it again. */
    readonly attempts: number;
    /** The wait before the second try, doubled before each after it. */
    readonly backoff: Backoff;
    /**
     * The longest wait a failure may name, in milliseconds. Work whose failure names a longer one is
     * given up, as `too_long`.
     */
    readonly longestNamed: number;

    /**
     * Work tried `attempts` times, waiting `backoff`'s waits, and a wait a failure names taken up to
     * `longestNamed` milliseconds.
     *
     * @throws {RangeError} where `attempts` is not a count Rust's `u32` holds, or `longestNamed` is
     *     no wait
     */
    constructor(attempts: number, backoff: Backoff, longestNamed: number) {
        this.attempts = counted(attempts, 'the most tries', MOST_TRIES);
        this.backoff = backoff;
        this.longestNamed = lasting(longestNamed, 'the longest wait');
    }

    /** These tries cut to one: work that fails is given up at once. */
    once(): Tries {
        return new Tries(1, this.backoff, this.longestNamed);
    }

    /** The tries in all, 1 where {@link attempts} says 0. */
    get most(): number {
        return Math.max(this.attempts, 1);
    }

    /**
     * How long the work waits before it is tried again, in milliseconds, where its try numbered
     * `attempt`, the first being 1, failed as `failure` says: the wait the failure names, or the
     * backoff's, moved by `drawn` where it is jittered.
     *
     * @throws {GivenUp} where the work is tried no more: the failure will never pass, whatever the
     *     try; this try was the last; or the failure names a wait longer than {@link longestNamed},
     *     which is not waited, as a service's `Retry-After` of a year is no wait at all
     * @throws {RangeError} where `attempt` is not a count Rust's `u32` holds
     */
    decide(attempt: number, failure: Failure, drawn?: number): number {
        counted(attempt, 'the try', MOST_TRIES);
        const { named, reason } = failure;
        if (!failure.passes) {
            throw new GivenUp('refused', messages.workFailed(reason));
        }
        if (attempt >= this.most) {
            throw new GivenUp('spent', messages.workSpent(attempt, this.most, reason));
        }
        if (named === undefined) {
            // A try numbered from 1 is the failure numbered from 0 that the backoff counts: the
            // first waits its first wait.
            return this.backoff.wait(Math.max(attempt - 1, 0), drawn);
        }
        if (named > this.longestNamed) {
            // Each wait is said in whole seconds, as Rust's `Duration::as_secs` counts them, and as
            // a bigint: a service may name more of them than a number counts exactly.
            const asked = BigInt(Math.floor(named / 1000));
            const most = BigInt(Math.floor(this.longestNamed / 1000));
            // Whole seconds would say the two are alike, or that no wait is taken. In milliseconds
            // the one is rounded up and the other down, so the one is always said to be longer.
            const said =
                most === 0n || asked === most
                    ? messages.workTooLongMillis(
                          BigInt(Math.ceil(named)),
                          BigInt(Math.floor(this.longestNamed)),
                          reason,
                      )
                    : messages.workTooLong(asked, most, reason);
            throw new GivenUp('too_long', said);
        }
        return named;
    }
}
