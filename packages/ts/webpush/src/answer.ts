// A push service's answer to a push, read.

import {
    type HttpResponse,
    rateLimited,
    retryAfterOf,
    succeeded,
} from '@nightworksio/lunarlight-http';

/**
 * What a push service's answer says of a push, by its name in every language:
 *
 * - `created`: the push service took the message, any `2xx`, `201 Created` as RFC 8030 has it;
 * - `gone`: the subscription is no more, `404` or `410`, and is to be dropped and never pushed to
 *   again;
 * - `too_large`: the message is longer than the push service takes, `413`;
 * - `rate_limited`: too many pushes, `429` or a `403` that asks for a wait or says no push is left:
 *   wait, as long as it says where it says;
 * - `unauthorized`: the VAPID authorization was refused, `401` or any other `403`: the key is not
 *   the one the browser subscribed with, or the token is wrong;
 * - `other`: another status, which a push service answers for a request it cannot take or a
 *   failure of its own.
 */
export type AnswerKind =
    'created' | 'gone' | 'too_large' | 'rate_limited' | 'unauthorized' | 'other';

/** Every kind of answer, in the order Rust declares them. */
export const ANSWER_KINDS: readonly AnswerKind[] = [
    'created',
    'gone',
    'too_large',
    'rate_limited',
    'unauthorized',
    'other',
];

/**
 * A push service's answer to a push, read: whether it was taken, whether the subscription is gone
 * and is to be dropped, and how long to wait where it asks for that.
 */
export class Answer {
    /** What it says. */
    readonly kind: AnswerKind;
    /** The status it was answered with. */
    readonly status: number;
    /**
     * How long the push service asks to be left alone, in nanoseconds, by its `Retry-After` as
     * http's `retryAfterOf` reads it, where it is rate limited or answered another status and says.
     */
    readonly retryAfter: bigint | undefined;

    private constructor(kind: AnswerKind, status: number, retryAfter: bigint | undefined) {
        this.kind = kind;
        this.status = status;
        this.retryAfter = retryAfter;
    }

    /** The answer `response`. */
    static read(response: HttpResponse): Answer {
        const { status } = response;
        const kind = kindOf(response);
        const waits = kind === 'rate_limited' || kind === 'other';
        return new Answer(kind, status, waits ? retryAfterOf(response) : undefined);
    }

    /** Whether the subscription is gone, and is to be dropped. */
    isGone(): boolean {
        return this.kind === 'gone';
    }
}

/** What `response` says of a push, by its status and headers. */
function kindOf(response: HttpResponse): AnswerKind {
    if (succeeded(response)) {
        return 'created';
    }
    if (rateLimited(response)) {
        return 'rate_limited';
    }
    switch (response.status) {
        case 404:
        case 410:
            return 'gone';
        case 413:
            return 'too_large';
        case 401:
        case 403:
            return 'unauthorized';
        default:
            return 'other';
    }
}
