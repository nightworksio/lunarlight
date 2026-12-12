// Nothing answered a request, as the Rust crate's `HttpError` says it: never a status code, which
// is an answer. A client's account of a failure quotes the URL it failed on, so the URL and the
// account are kept with every credential in them withheld, as they are made.

import {
    REDACTED,
    SecretText,
    withheldText,
    withoutCredentials,
} from '@nightworksio/lunarlight-secret';

/**
 * How far a request got before it went unanswered, by the name it has in every language.
 * `unsendable` is a request no client sends as it is written, a header that cannot be written as
 * one header or no address it may connect to, which asking again is refused as again; `refused`
 * one that may not reach the host its URL names.
 */
export type Unanswered = 'unsendable' | 'refused' | 'unconnected' | 'broken' | 'timed_out';

const SAYS: Readonly<Record<Unanswered, string>> = {
    unsendable: 'cannot be sent as it is written',
    refused: 'may not be reached',
    unconnected: 'could not be reached',
    broken: 'broke off before it answered',
    timed_out: 'did not answer in time',
};

/** Every way a request goes unanswered, in the order Rust lists them, for a reader to hold a name to. */
export const UNANSWERED: readonly Unanswered[] = Object.freeze(Object.keys(SAYS) as Unanswered[]);

/** What happened to a request that went `unanswered`, as the end of a sentence. */
export function unansweredSays(unanswered: Unanswered): string {
    return SAYS[unanswered];
}

/** Whether a request that went `unanswered` provably never left, so one that must not be made twice may be. */
export function unsent(unanswered: Unanswered): boolean {
    return unanswered === 'unsendable' || unanswered === 'refused' || unanswered === 'unconnected';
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
export class HttpError extends Error {
    override readonly name = 'HttpError';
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
    constructor(unanswered: Unanswered, url: SecretText | string, reason: string, attempts = 1) {
        const held = typeof url === 'string' ? SecretText.of(url) : url;
        const shown = withoutCredentials(held.redactedWith(() => REDACTED));
        const said = withheldText(withoutSecrets(held, reason));
        super(`${shown} ${unansweredSays(unanswered)}: ${said}`);
        this.kind = unanswered;
        this.url = shown;
        this.reason = said;
        this.attempts = attempts;
    }

    /** The same failure, after `attempts` in all: for what asks again before it gives up. */
    after(attempts: number): HttpError {
        return new HttpError(this.kind, this.url, this.reason, attempts);
    }

    /** Whether a connection was made before it failed, as {@link connected} says. */
    connected(): boolean {
        return connected(this.kind);
    }
}

/**
 * `text` with every secret `url` holds redacted, the longest first: a secret that holds another is
 * taken out whole, and not left in pieces around the shorter one.
 */
function withoutSecrets(url: SecretText, text: string): string {
    return url.segments
        .flatMap((segment) => (typeof segment === 'string' ? [] : [segment.expose()]))
        .filter((value) => value !== '')
        .sort((one, other) => other.length - one.length)
        .reduce((said, value) => said.split(value).join(REDACTED), text);
}
