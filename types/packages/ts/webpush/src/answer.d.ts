import { type HttpResponse } from '../../http/src/index.ts';
/**
 * What a push service's answer says of a push, by its name in every language:
 *
 * - `created`: the push service took the message, any `2xx`, `201 Created` as RFC 8030 has it;
 * - `gone`: the subscription is no more, `404` or `410`, and is to be dropped and never pushed to
 *   again;
 * - `too_large`: the message is longer than the push service takes, `413`;
 * - `rate_limited`: too many pushes, `429`: wait, as long as it says where it says;
 * - `unauthorized`: the VAPID authorization was refused, `401` or `403`: the key is not the one
 *   the browser subscribed with, or the token is wrong;
 * - `other`: another status, which a push service answers for a request it cannot take or a
 *   failure of its own.
 */
export type AnswerKind = 'created' | 'gone' | 'too_large' | 'rate_limited' | 'unauthorized' | 'other';
/** Every kind of answer, in the order Rust declares them. */
export declare const ANSWER_KINDS: readonly AnswerKind[];
/**
 * A push service's answer to a push, read: whether it was taken, whether the subscription is gone
 * and is to be dropped, and how long to wait where it asks for that.
 */
export declare class Answer {
    /** What it says. */
    readonly kind: AnswerKind;
    /** The status it was answered with. */
    readonly status: number;
    /**
     * How long the push service asks to be left alone, in nanoseconds, by its `Retry-After` as
     * http's `retryAfterOf` reads it, where it is rate limited or answered another status and says.
     */
    readonly retryAfter: bigint | undefined;
    private constructor();
    /** The answer `response`. */
    static read(response: HttpResponse): Answer;
    /** Whether the subscription is gone, and is to be dropped. */
    isGone(): boolean;
}
