// Nothing answered a request, as the Rust crate's `HttpError` says it: never a status code, which
// is an answer. A client's account of a failure quotes the URL it failed on, so the URL and the
// account are kept with every credential in them withheld, as they are made.

import { KindedError, type Message } from '@nightworksio/lunarlight-said';
import {
    type Misdirected,
    REDACTED,
    SecretText,
    withheldText,
    withoutSecrets,
} from '@nightworksio/lunarlight-secret';

import * as messages from './messages.ts';

/**
 * How far a request got before it went unanswered, by the name it has in every language.
 * `unsendable` is a request no client sends as it is written, a header that cannot be written as
 * one header or no address it may connect to, which asking again is refused as again; `refused`
 * one that may not reach the host its URL names: a policy refuses the host, or the request carries
 * a secret bound to other hosts, as {@link HttpError.misdirected} then says.
 */
export type Unanswered = 'unsendable' | 'refused' | 'unconnected' | 'broken' | 'timed_out';

const SAYS: Readonly<Record<Unanswered, string>> = {
    unsendable: 'cannot be sent as it is written',
    refused: 'may not be reached',
    unconnected: 'could not be reached',
    broken: 'broke off before it answered',
    timed_out: 'did not answer in time',
};

/** What an error says of each, with the URL that was tried and the client's words. */
const SAID: Readonly<Record<Unanswered, (url: string, reason: string) => Message>> = {
    unsendable: messages.unansweredUnsendable,
    refused: messages.unansweredRefused,
    unconnected: messages.unansweredUnconnected,
    broken: messages.unansweredBroken,
    timed_out: messages.unansweredTimedOut,
};

/** Every way a request goes unanswered, in the order Rust lists them, for a reader to hold a name to. */
export const UNANSWERED: readonly Unanswered[] = Object.freeze(Object.keys(SAYS) as Unanswered[]);

/**
 * Why no connection to a host was made: the time one may take to open passed first, the lookup of
 * the name included (`timed_out`); the certificate the host showed, or the one a proxy on the way
 * showed, was refused (`untrusted`); or anything else, a client that does not tell why among it
 * (`other`).
 */
export type Unconnected = 'timed_out' | 'untrusted' | 'other';

/** Every reason no connection was made, in the order Rust lists them. */
export const UNCONNECTED: readonly Unconnected[] = Object.freeze([
    'timed_out',
    'untrusted',
    'other',
] as const);

/** What happened to a request that went `unanswered`, as the end of a sentence. */
export function unansweredSays(unanswered: Unanswered): string {
    return SAYS[unanswered];
}

/** Whether a request that went `unanswered` provably never left, so one that must not be made twice may be. */
export function unsent(unanswered: Unanswered): boolean {
    return unanswered === 'unsendable' || unanswered === 'refused' || unanswered === 'unconnected';
}

/**
 * Whether a request that went `unanswered` was refused before it left, by the policy or because no
 * client sends it as it is written: neither is answered by asking again until the request or the
 * policy is changed, where one that found no connection may be.
 */
export function refusedBeforeSending(unanswered: Unanswered): boolean {
    return unanswered === 'unsendable' || unanswered === 'refused';
}

/**
 * Whether a connection was made before a request went `unanswered`: asking again costs the whole
 * wait again, and the request may have been acted on, so only a connection never made is worth
 * trying again at once.
 */
export function connected(unanswered: Unanswered): boolean {
    return unanswered === 'broken' || unanswered === 'timed_out';
}

/** Nothing answered a request: how far it got, the URL tried and the client's words, withheld. */
export class HttpError extends KindedError<Unanswered> {
    override readonly name = 'HttpError';
    /** How far the request got, which is the error's kind in every language. */
    declare readonly kind: Unanswered;
    /** The URL that was tried, without its credentials. */
    readonly url: string;
    /** The client's own account of why, without any credential it quoted. */
    readonly reason: string;
    /** How many times it was tried, the first included. */
    readonly attempts: number;
    /**
     * The bound secret the request would have taken where it may not go, and the host, where that is
     * why it was not sent: when the request was written, or when a redirect would have led it there.
     * Nothing for every other failure.
     */
    readonly misdirected: Misdirected | undefined;
    /**
     * Why no connection was made, where that is how far the request got: `other` where the client
     * that made the error does not tell. Nothing for every other failure.
     */
    readonly unconnected: Unconnected | undefined;

    /**
     * The request to `url` went `unanswered`, for the `reason` the client gives, after `attempts`.
     * Each secret of a `SecretText` URL is taken out of the URL, and out of the reason as the URL
     * spells it, as a client's account quotes the URL it failed on; a plain one is held to the
     * withholder alone, which catches a credential only where it stands where one does. `refusal`
     * is the bound secret it would have misdirected, which {@link HttpError.misdirecting} gives, and
     * `why` why no connection was made, which {@link HttpError.unconnecting} gives.
     */
    constructor(
        unanswered: Unanswered,
        url: SecretText | string,
        reason: string,
        attempts = 1,
        refusal?: Misdirected,
        why: Unconnected = 'other',
    ) {
        const held = typeof url === 'string' ? SecretText.of(url) : url;
        const shown = held.withoutCredentials();
        const said = withheldText(withoutSecrets(reason, held.secrets(), () => REDACTED));
        super(unanswered, SAID[unanswered](shown, said));
        this.url = shown;
        this.reason = said;
        this.attempts = attempts;
        this.misdirected = refusal;
        this.unconnected = unanswered === 'unconnected' ? why : undefined;
    }

    /**
     * The request to `url` was not sent, because it would have taken a secret to a host the secret
     * is not bound to, or in the clear, as `refusal` says: `refused`, since the request may not
     * reach the host its URL names, with the refusal's own sentence as the reason and the refusal
     * itself kept, as {@link HttpError.misdirected}.
     *
     * The refusal names the secret and the host and holds no value, so neither does the error.
     */
    static misdirecting(url: SecretText | string, refusal: Misdirected): HttpError {
        return new HttpError('refused', url, refusal.toString(), 1, refusal);
    }

    /**
     * No connection to the host of `url` was made, as `why` tells the caller and for the `reason`
     * the client gives: `unconnected`, with why kept, as {@link HttpError.unconnected}.
     */
    static unconnecting(url: SecretText | string, why: Unconnected, reason: string): HttpError {
        return new HttpError('unconnected', url, reason, 1, undefined, why);
    }

    /** The same failure, after `attempts` in all: for what asks again before it gives up. */
    after(attempts: number): HttpError {
        return new HttpError(
            this.kind,
            this.url,
            this.reason,
            attempts,
            this.misdirected,
            this.unconnected,
        );
    }

    /** Whether a connection was made before it failed, as {@link connected} says. */
    connected(): boolean {
        return connected(this.kind);
    }
}
