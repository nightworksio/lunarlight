import { type BaseFault, tooLongClause } from '@nightworksio/lunarlight-http';
import { wholeSeconds } from '@nightworksio/lunarlight-units';

/** What each reason means, as the end of a sentence, by the name it has in every language. */
const SAYS = {
    bad_setting: 'a value given for it cannot be sent as it is',
    bad_url: 'a URL is not one a credential may be sent to',
    refused: 'the service refused',
    busy: 'the service asked to be asked again later',
    too_large: 'the answer is longer than is read',
    malformed: 'the answer is not written as its specification writes it',
    tokenless: 'the answer holds no token or code that can be sent',
    wrong_issuer: 'the answer names another issuer than the one asked',
    wrong_resource: 'the metadata names another API than the one it was asked for',
    wrong_state: 'the browser came back with another state than it was sent with',
    unsigned: 'the assertion could not be signed',
    unrandom: 'no random bytes could be drawn',
    unanswered: 'nothing answered the request',
    unknown_key: 'the provider publishes no key the token names',
    unfit_key: 'the provider publishes no key that fits how the token is signed',
} as const;

/**
 * Why a request cannot be written, or an answer gives nothing to use, by the name it has in every
 * language:
 *
 * - `bad_setting`: a value the caller gave cannot be sent as it is: empty where one is needed, a
 *   verifier or a state of characters OAuth does not take, or a parameter given twice.
 * - `bad_url`: a URL is not one a credential may be sent to: not `https`, or `http` on another
 *   host than this machine's own, with a login, a fragment, or a query where none may be.
 * - `refused`: the service answered that it would not: a status that is no success, or a success
 *   that holds an error and no token.
 * - `busy`: the service asked to be asked again later: `429` or `503`.
 * - `too_large`: the answer is longer than is read, or was dropped for being so.
 * - `malformed`: the answer is not a JSON object read once, member by member, of the types its
 *   specification gives them; or the parameters a browser was sent back with are more than are
 *   read, repeat one, or hold no code.
 * - `tokenless`: the answer succeeded and holds no token, or no device code, that can be sent.
 * - `wrong_issuer`: the answer names another issuer than the one asked.
 * - `wrong_resource`: the metadata names another API than the one it was asked for.
 * - `wrong_state`: the browser came back with another state than it was sent with, or with none.
 * - `unsigned`: the signer did not sign the assertion.
 * - `unrandom`: no random bytes could be drawn.
 * - `unanswered`: nothing answered the request for a provider's keys or after a token.
 * - `unknown_key`: a token names a key its provider does not publish.
 * - `unfit_key`: the key a token names is not one for the algorithm the token is signed with, or
 *   cannot be read; or the token names none, and its provider does not publish one alone.
 */
export type Reason = keyof typeof SAYS;

/** What a {@link Failure} says beside its reason, where it says it. */
export interface Details {
    /** The status the service answered with, where it answered. */
    readonly status?: number;
    /** The error code a refusal named, such as `invalid_grant`, where it named one OAuth's way. */
    readonly code?: string;
    /** The first number of the `error_codes` some services add to a refusal, where there is one. */
    readonly number?: number;
    /**
     * How long a busy service asked to be left alone, in nanoseconds, as http's `retryAfterOf`
     * reads it, where it said.
     */
    readonly retryAfter?: bigint;
    /**
     * Why the signer did not sign, where it did not: the kind of {@link Unsigned} it threw,
     * `wrong_key`, `refused` or `unsupported`.
     */
    readonly crypto?: string;
    /**
     * The most bytes of an answer that were read, where it was longer: the limit that held, the
     * least of the response's `mostBytes` and the most this package reads of an answer.
     */
    readonly mostBytes?: number;
    /**
     * What is wrong with a URL that was refused, as http's `Base` names it, where the kind is
     * `bad_url`; never the URL, which may hold a login.
     */
    readonly fault?: BaseFault;
    /**
     * The member of a service's metadata the failure is about, such as `jwks_uri`, where it is one:
     * the endpoint whose URL was refused, or whose value is no string. It is a name the caller or
     * this package gave, never a word of the answer.
     */
    readonly endpoint?: string;
}

/**
 * Why a request cannot be written, or an answer gives nothing to use.
 *
 * A refusal carries what the service named it by, and nothing it said about it: an
 * `error_description` is free text, and a service that repeats what it was sent repeats a
 * credential. The error code is kept only where it is a short word of lower-case letters and `_`,
 * as every code OAuth registers is.
 */
export class Failure extends Error {
    override readonly name = 'Failure';
    /** Its reason's name, the word a vector expects, the same in every language. */
    readonly kind: Reason;
    readonly status: number | undefined;
    readonly code: string | undefined;
    readonly number: number | undefined;
    readonly retryAfter: bigint | undefined;
    readonly crypto: string | undefined;
    readonly mostBytes: number | undefined;
    readonly fault: BaseFault | undefined;
    readonly endpoint: string | undefined;

    constructor(kind: Reason, details: Details = {}) {
        super(said(kind, details));
        this.kind = kind;
        this.status = details.status;
        this.code = details.code;
        this.number = details.number;
        this.retryAfter = details.retryAfter;
        this.crypto = details.crypto;
        this.mostBytes = details.mostBytes;
        this.fault = details.fault;
        this.endpoint = details.endpoint;
    }
}

/** What `answered` is, or the failure it is, thrown. */
export function unfailed<T>(answered: T | Failure): T {
    if (answered instanceof Failure) {
        throw answered;
    }
    return answered;
}

/** The number a service's error carries, as a message writes it: in parentheses after a code. */
function numbered(number: number | undefined, coded: boolean): string | undefined {
    if (number === undefined) {
        return undefined;
    }
    return coded ? `(${number})` : `${number}`;
}

/** The message of a failure of `kind`, with what it names. */
function said(
    kind: Reason,
    { status, code, number, retryAfter, mostBytes, fault, endpoint }: Details,
): string {
    const named = [code, numbered(number, code !== undefined)]
        .filter((part) => part !== undefined)
        .join(' ');
    return [
        SAYS[kind],
        tooLongClause(mostBytes),
        named === '' ? '' : `: ${named}`,
        status === undefined ? '' : `, status ${status}`,
        retryAfter === undefined ? '' : `, for ${String(wholeSeconds(retryAfter))}s`,
        endpoint === undefined ? '' : `, ${endpoint}`,
        fault === undefined ? '' : `: ${fault}`,
    ].join('');
}
