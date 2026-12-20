import { SecretText } from '../../secret/src/index.ts';
/**
 * How far a request got before it went unanswered, by the name it has in every language.
 * `unsendable` is a request no client sends as it is written, a header that cannot be written as
 * one header or no address it may connect to, which asking again is refused as again; `refused`
 * one that may not reach the host its URL names.
 */
export type Unanswered = 'unsendable' | 'refused' | 'unconnected' | 'broken' | 'timed_out';
/** Every way a request goes unanswered, in the order Rust lists them, for a reader to hold a name to. */
export declare const UNANSWERED: readonly Unanswered[];
/** What happened to a request that went `unanswered`, as the end of a sentence. */
export declare function unansweredSays(unanswered: Unanswered): string;
/** Whether a request that went `unanswered` provably never left, so one that must not be made twice may be. */
export declare function unsent(unanswered: Unanswered): boolean;
/**
 * Whether a request that went `unanswered` was refused before it left, by the policy or because no
 * client sends it as it is written: neither is answered by asking again until the request or the
 * policy is changed, where one that found no connection may be.
 */
export declare function refusedBeforeSending(unanswered: Unanswered): boolean;
/**
 * Whether a connection was made before a request went `unanswered`: asking again costs the whole
 * wait again, and the request may have been acted on, so only a connection never made is worth
 * trying again at once.
 */
export declare function connected(unanswered: Unanswered): boolean;
/** Nothing answered a request: how far it got, the URL tried and the client's words, withheld. */
export declare class HttpError extends Error {
    readonly name = "HttpError";
    /** How far the request got, which is the error's kind in every language. */
    readonly kind: Unanswered;
    /** The URL that was tried, without its credentials. */
    readonly url: string;
    /** The client's own account of why, without any credential it quoted. */
    readonly reason: string;
    /** How many times it was tried, the first included. */
    readonly attempts: number;
    /**
     * The request to `url` went `unanswered`, for the `reason` the client gives, after `attempts`.
     * Each secret of a `SecretText` URL is taken out of the URL, and out of the reason as the URL
     * spells it, as a client's account quotes the URL it failed on; a plain one is held to the
     * withholder alone, which catches a credential only where it stands where one does.
     */
    constructor(unanswered: Unanswered, url: SecretText | string, reason: string, attempts?: number);
    /** The same failure, after `attempts` in all: for what asks again before it gives up. */
    after(attempts: number): HttpError;
    /** Whether a connection was made before it failed, as {@link connected} says. */
    connected(): boolean;
}
