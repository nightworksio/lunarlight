// Why a piece of work was not done, and whether trying again may do it: what a queue's handler and
// a workflow's step each answer, so that whatever tries work again reads one failure alike.

import { MOST_WAIT } from '@nightworksio/lunarlight-backoff';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';
import { withheldText } from '@nightworksio/lunarlight-secret';

import type { Hint } from './hint.ts';
import * as messages from './messages.ts';
import { type Answer, Retry } from './retry.ts';

/** Whether a failure may pass, and after how long: its kind, named as the factory that makes it. */
export type FailureKind = 'again' | 'after' | 'never';

/** Why a piece of work is tried no more, as `Tries.decide` says. */
export type GivenUpKind = 'refused' | 'spent' | 'too_long';

/**
 * A wait of milliseconds, a part of one kept; a `RangeError` for any other number.
 *
 * @internal
 */
export function lasting(wait: number, what: string): number {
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
export class Failure implements Explain, Says {
    /**
     * What it says, in no language. Its reason is private in it, as it may quote what the work was
     * of.
     */
    readonly said: Said;
    /** Why the work was not done, with every credential in it withheld. */
    readonly reason: string;
    /** Whether it may pass, and after how long. */
    readonly kind: FailureKind;
    /** The wait it names, in milliseconds, a part of one kept, where it names one. */
    readonly named: number | undefined;
    readonly #message: Message;

    private constructor(reason: string, kind: FailureKind, named?: number) {
        this.reason = withheldText(reason);
        this.#message = messages.workFailed(this.reason);
        this.said = this.#message.said;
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

    /** Why the work was not done, with every credential in it withheld. */
    toString(): string {
        return this.reason;
    }

    /** A piece of work that failed, by whether trying again may do it; its reason is the detail. */
    explain(code: Code): Problem {
        return Problem.saying(
            code,
            messages.explainedWorkWhat(),
            this.passes ? messages.explainedWorkAgain() : messages.explainedWorkNever(),
            messages.explainedWorkTodo(),
        ).withDetail(this.#message);
    }
}

/**
 * A piece of work tried no more: why, as one of a few kinds, and in words made of its failure's
 * reason, in which every credential is withheld. Its `message` is those words: the reason, and,
 * where its tries were spent or its wait too long, which try it was or how long it asked to wait.
 */
export class GivenUp extends Error implements Says {
    override readonly name = 'GivenUp';
    /** What it says, in no language. The failure's reason is private in it. */
    readonly said: Said;
    /** Why, as one of a few kinds. */
    readonly kind: GivenUpKind;

    /** @internal */
    constructor(kind: GivenUpKind, message: Message) {
        super(message.english);
        this.said = message.said;
        this.kind = kind;
    }
}
