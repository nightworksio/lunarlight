// Saying how hard something was tried before it was reported.
//
// A service that is still starting, a connection reset while its host restarts, a name that
// resolved a moment late: these fail once and work on the next breath, so whoever asks tries again
// before it says anything, and reports only what survives. What survived is then worth more than a
// failure nobody tried again: "it did not answer" and "it did not answer three times" are different
// claims, and the second is the one worth acting on.
//
// `Retry` says how often to try and how long to wait in between: each retry waits twice as long as
// the one before, as `lunarlight-backoff` works a wait out, so a service that is down is asked less
// and less often. Nothing here waits; the caller does, through whatever timer it has.

import { Backoff, MOST_FAILURES, MOST_WAIT } from '@nightworksio/lunarlight-backoff';

import * as messages from './messages.ts';

/** How long the first retry waits by default, in milliseconds. */
export const FIRST_RETRY = 200;

/** How often to try, and how long to wait in between, before a failure is reported. */
export class Retry {
    /** How many times to try in total, the first included. */
    readonly attempts: number;
    /**
     * How long each retry waits: the first {@link FIRST_RETRY} where none is given, doubled for
     * each after it, unspread and held to the longest wait a `Backoff` counts. The waits are worked
     * out by the attempt, so they and the attempts cannot drift apart.
     */
    readonly backoff: Backoff;

    constructor(attempts = 3, backoff: Backoff = new Backoff(FIRST_RETRY, MOST_WAIT)) {
        this.attempts = attempts;
        this.backoff = backoff;
    }

    /**
     * How long to wait before trying again, in milliseconds, where `attempt` is how many have been
     * made: the backoff's wait after `attempt` failures in a row, moved by `drawn` where it is
     * jittered. Nothing once the attempts are spent, when the failure is the answer, and before the
     * first has been made. A draw outside 16 bits is a `RangeError`.
     */
    again(attempt: number, drawn?: number): number | undefined {
        if (attempt < 1 || attempt >= this.attempts) {
            return undefined;
        }
        return this.backoff.wait(Math.min(attempt - 1, MOST_FAILURES), drawn);
    }

    /**
     * How a failure that survived `attempts` reads, as {@link stillFailing} words it; nothing where
     * it gave up before its attempts were spent.
     */
    said(attempts: number): string | undefined {
        return attempts >= this.attempts ? stillFailing(attempts) : undefined;
    }
}

/**
 * How a failure reads that was still there after `attempts` in all, the first among them, so every
 * surface says it the same way.
 *
 * Nothing where it was tried once: claiming persistence for something nobody tried again is an
 * overstatement in the other direction.
 */
export function stillFailing(attempts: number): string | undefined {
    return attempts >= 2 ? messages.triedStillFailing(attempts).english : undefined;
}

/**
 * The plural suffix for a count: nothing for one, an `s` for anything else, zero included, as
 * English has it. Here once, because a reader of "1 others" stops trusting the rest of the line.
 */
export function s(count: number): string {
    return count === 1 ? '' : 's';
}
