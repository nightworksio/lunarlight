// How many requests a run may send, and how much it may read.

import { counted } from '@nightworksio/lunarlight-bytes';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';

/** What a {@link Budget} is made of: each limit, where there is one. */
export interface Limits {
    /** How many requests may be let through. */
    readonly requests?: number | undefined;
    /** How many bytes of the answers' bodies may be read. */
    readonly bytes?: number | undefined;
}

/**
 * What a run may spend in all. Past either limit a request is refused and not sent.
 *
 * A run that goes wrong in a loop sends until something stops it. A budget stops it at a number the
 * caller chose, before a service that counts calls, or bills for them, does.
 */
export class Budget {
    /** No limit on either, for a {@link Pace} that only paces. */
    static readonly UNLIMITED: Budget = new Budget();

    /**
     * How many requests may be let through. A request counts once it is let through, whether or not
     * anything answers it: one that went out and timed out may still have been acted on.
     */
    readonly requests: number | undefined;
    /**
     * How many bytes of the answers' bodies may be read. They are counted as each answer comes, so
     * the answer that crosses the line is kept whole, and the next request is refused.
     */
    readonly bytes: number | undefined;

    /** A budget of `limits`, no limit where one is left out; a `RangeError` where one is no count. */
    constructor({ requests, bytes }: Limits = {}) {
        this.requests =
            requests === undefined ? undefined : counted(requests, 'a budget of requests');
        this.bytes = bytes === undefined ? undefined : counted(bytes, 'a budget of bytes');
    }

    /**
     * The limit that is reached, by a run that has let `sent` requests through and read `read`
     * bytes. The count of requests is told first, because it is the one a caller set out to keep.
     *
     * @internal
     */
    spent(sent: number, read: number): Spent | undefined {
        if (this.requests !== undefined && sent >= this.requests) {
            return new Spent('requests', this.requests);
        }
        if (this.bytes !== undefined && read >= this.bytes) {
            return new Spent('bytes', this.bytes);
        }
        return undefined;
    }
}

/** Which limit of a {@link Budget} is reached, by the name it has in every language. */
export type SpentKind = 'requests' | 'bytes';

/**
 * Which limit of a {@link Budget} is reached, with the limit. It says nothing of the request it
 * refused, so it can be shown and logged as it is.
 */
export class Spent extends Error implements Explain {
    override readonly name = 'Spent';
    /** Which limit, the same in every language. */
    readonly kind: SpentKind;
    /** The limit. */
    readonly most: number;

    /** @internal */
    constructor(kind: SpentKind, most: number) {
        const [one, many] = kind === 'requests' ? ['request', 'requests'] : ['byte', 'bytes'];
        super(`the budget of ${most} ${most === 1 ? one : many} is spent`);
        this.kind = kind;
        this.most = most;
    }

    /**
     * The same sentence, with what to do about it. A spent budget is a limit the caller set, so what
     * to do is to look at the run before raising it.
     */
    explain(code: Code): Problem {
        const todo =
            this.kind === 'requests'
                ? 'Find out what asked for so many, and raise the budget if the run needs them.'
                : 'Find out what read so much, and raise the budget if the run needs it.';
        return new Problem(
            code,
            `The request was not sent: ${this.message}.`,
            'Nothing was sent, so nothing was changed there, and no request of this run will be.',
            todo,
        );
    }
}
