// Why a piece of work was not done, and whether trying again may do it: what a queue's handler and
// a workflow's step each answer, so that whatever tries work again reads one failure alike.

import { type Backoff, MOST_WAIT } from '@nightworksio/lunarlight-backoff';
import { counted } from '@nightworksio/lunarlight-bytes';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import { withheldText } from '@nightworksio/lunarlight-secret';

import type { Hint } from './hint.ts';
import { type Answer, Retry } from './retry.ts';

/** The most tries a piece of work is counted in, as Rust's `u32` holds them. */
const MOST_TRIES = 0xff_ff_ff_ff;

/** Whether a failure may pass, and after how long: its kind, named as the factory that makes it. */
export type FailureKind = 'again' | 'after' | 'never';

/** Why a piece of work is tried no more, as {@link Failure.decide} says. */
export type GivenUpKind = 'refused' | 'spent' | 'too_long';

/** A count of tries, as Rust's `u32` holds one; a `RangeError` for any other number. */
function tries(count: number, what: string): number {
    return counted(count, what, MOST_TRIES);
}

/** A wait of milliseconds, a part of one kept; a `RangeError` for any other number. */
function lasting(wait: number, what: string): number {
    if (!Number.isFinite(wait) || wait < 0) {
        throw new RangeError(`${what} is a wait of milliseconds, not ${wait}`);
    }
    return wait;
}

/**
 * Why a piece of work was not done, and whether trying again may do it: what a queue's handler
 * answers for a message, and a workflow's step for a try.
 *
 * Its reason is kept, and shown where the work is given up, so every credential in it is withheld
 * when it is made.
 */
export class Failure implements Explain {
    /** Why the work was not done, with every credential in it withheld. */
    readonly reason: string;
    /** Whether it may pass, and after how long. */
    readonly kind: FailureKind;
    /** The wait it names, in milliseconds, a part of one kept, where it names one. */
    readonly named: number | undefined;

    private constructor(reason: string, kind: FailureKind, named?: number) {
        this.reason = withheldText(reason);
        this.kind = kind;
        this.named = named;
    }

    /**
     * A failure that may pass, such as a service that did not answer: the work is tried again after
     * the wait of whatever tries it.
     */
    static again(reason: string): Failure {
        return new Failure(reason, 'again');
    }

    /**
     * A failure that names its wait, in milliseconds, as a service's `Retry-After` does: the work is
     * tried again after `after`, unmoved, where whatever tries it waits that long.
     *
     * @throws {RangeError} where `after` is not a wait of no milliseconds or more
     */
    static after(reason: string, after: number): Failure {
        return new Failure(reason, 'after', lasting(after, 'the wait a failure names'));
    }

    /**
     * A failure that will never pass, such as work about something that is gone, or a service that
     * refused it: the work is given up at once, as trying again would only fail again.
     */
    static never(reason: string): Failure {
        return new Failure(reason, 'never');
    }

    /**
     * A failure as a `Retrying` would decide it, for work that was a request that `answer` came
     * of: whether the request would be sent again, by `retry`'s rules and with a wait its body names
     * read through `hints`.
     *
     * A failure of the server's own, a rate limit and a connection that broke off may pass: one that
     * names its wait is tried again after it, and one that does not after the wait of whatever tries
     * it. A request the service refused, or that timed out where `retry` does not send such a one
     * again, will never pass.
     *
     * Only what the answer says of itself is asked of `retry`: whether the tries are spent, and how
     * long a wait may be, are for whatever tries the work to say, so its attempts and its longest
     * wait are not read.
     */
    static answered(
        reason: string,
        answer: Answer,
        retry: Retry,
        hints: readonly Hint[] = [],
    ): Failure {
        // Two attempts, asked of the first, so that the answer alone says whether a second is sent;
        // and the longest wait there is, so that a wait the answer names is handed on whatever it
        // is.
        const asked = new Retry({
            attempts: 2,
            wait: retry.wait,
            longest: MOST_WAIT,
            timedOut: retry.timedOut,
            reset: retry.reset,
        });
        const wait = asked.decide(0, answer, hints);
        if (wait === undefined) {
            return Failure.never(reason);
        }
        return wait.kind === 'named' ? Failure.after(reason, wait.after) : Failure.again(reason);
    }

    /** Whether trying again may do it. */
    get passes(): boolean {
        return this.kind !== 'never';
    }

    /**
     * How long the work waits before it is tried again, in milliseconds, where its try numbered
     * `attempt`, the first being 1, failed so, and it is tried `most` times in all: the wait the
     * failure names, or `backoff`'s, moved by `drawn` where it is jittered.
     *
     * What a queue's message and a workflow's step each ask, so that the two try work again by the
     * one rule.
     *
     * @throws {GivenUp} where the work is tried no more: the failure will never pass, whatever the
     *     try; this try was the last; or the failure names a wait longer than `longest`, which
     *     whatever tries the work does not wait, as a service's `Retry-After` of a year is no wait at
     *     all
     * @throws {RangeError} where a count is not one Rust's `u32` holds, or `longest` is no wait
     */
    decide(
        attempt: number,
        most: number,
        backoff: Backoff,
        longest: number,
        drawn?: number,
    ): number {
        tries(attempt, 'the try');
        tries(most, 'the most tries');
        lasting(longest, 'the longest wait');
        if (!this.passes) {
            throw GivenUp.refused(this.reason);
        }
        if (attempt >= most) {
            throw GivenUp.spent(attempt, most, this.reason);
        }
        if (this.named !== undefined) {
            if (this.named > longest) {
                throw GivenUp.tooLong(this.named, longest, this.reason);
            }
            return this.named;
        }
        // A try numbered from 1 is the failure numbered from 0 that the backoff counts: the first
        // waits its first wait.
        return backoff.wait(Math.max(attempt - 1, 0), drawn);
    }

    /** Why the work was not done, with every credential in it withheld. */
    toString(): string {
        return this.reason;
    }

    /** A piece of work that failed, by whether trying again may do it; its reason is the detail. */
    explain(code: Code): Problem {
        const means = this.passes
            ? 'It is tried again after its wait, and given up after its last try.'
            : 'It is given up at once, as trying again would only fail again.';
        return new Problem(
            code,
            'A piece of work was not done.',
            means,
            'Read why in the detail, and mend what the work needs.',
            this.reason,
        );
    }
}

/**
 * A piece of work tried no more: why, as one of a few kinds, and in words made of its failure's
 * reason, in which every credential is withheld. Its `message` is those words.
 */
export class GivenUp extends Error {
    override readonly name = 'GivenUp';
    /** Why, as one of a few kinds. */
    readonly kind: GivenUpKind;

    private constructor(kind: GivenUpKind, said: string) {
        super(said);
        this.kind = kind;
    }

    /** Work whose failure will never pass, given up for `reason`. */
    static refused(reason: string): GivenUp {
        return new GivenUp('refused', reason);
    }

    /** Work whose try `attempt` of `most` was its last, given up for `reason`. */
    static spent(attempt: number, most: number, reason: string): GivenUp {
        return new GivenUp('spent', `its last try, ${attempt} of ${most}, failed: ${reason}`);
    }

    /**
     * Work that asked to wait `after` milliseconds, longer than the `longest` it may, given up for
     * `reason`. Each wait is said in whole seconds, a part of one left out, as Rust's
     * `Duration::as_secs` says it.
     */
    static tooLong(after: number, longest: number, reason: string): GivenUp {
        const [asked, most] = [Math.floor(after / 1000), Math.floor(longest / 1000)];
        return new GivenUp(
            'too_long',
            `it asked to wait ${asked}s, longer than the ${most}s it may wait: ${reason}`,
        );
    }

    /**
     * Why, in words: the failure's reason, and, where its tries were spent or its wait too long,
     * which try it was or how long it asked to wait.
     */
    get said(): string {
        return this.message;
    }
}
