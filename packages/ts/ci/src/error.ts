// Why the run's ID token was not had, by the same kinds as in Rust.

import {
    BaseError,
    type BaseFault,
    type CallError,
    Credential,
    HttpError,
} from '@nightworksio/lunarlight-http';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import {
    type Message,
    messageOf,
    type Said,
    type Says,
    type Sentence,
} from '@nightworksio/lunarlight-said';

import {
    AZURE_ACCESS_TOKEN,
    AZURE_REQUEST_URL,
    AZURE_SERVICE_CONNECTION,
    GITHUB_REQUEST_TOKEN,
    GITHUB_REQUEST_URL,
    MOST_ID_TOKEN_BYTES,
} from './bounds.ts';
import { type Ci, title } from './ci.ts';
import * as messages from './messages.ts';

/** Why the run's ID token was not had, by the name it has in every language. */
export type IdTokenKind =
    | 'no_ci'
    | 'unsupported'
    | 'unnamed'
    | 'not_set'
    | 'not_granted'
    | 'bad_token'
    | 'address'
    | 'refused'
    | 'too_long'
    | 'unanswered'
    | 'unreadable'
    | 'audience'
    | 'unreachable';

/** Every kind, in the order Rust declares them. */
export const ID_TOKEN_KINDS: readonly IdTokenKind[] = [
    'no_ci',
    'unsupported',
    'unnamed',
    'not_set',
    'not_granted',
    'bad_token',
    'address',
    'refused',
    'too_long',
    'unanswered',
    'unreadable',
    'audience',
    'unreachable',
];

/**
 * Why the run's ID token was not had: its kind, the CI, what is wrong with the URL to ask, and for a
 * refusal the status and what the CI said, withheld, as the Rust crate's `IdTokenError` says it. It
 * quotes no token, no request token and no URL.
 */
export class IdTokenError extends Error implements Explain, Says {
    override readonly name = 'IdTokenError';
    /** What it says, in no language. */
    readonly said: Said;
    readonly #message: Message;
    /** Why, the same in every language. */
    readonly kind: IdTokenKind;
    /** The CI the job runs in, where one runs it. */
    readonly ci: Ci | undefined;
    /**
     * What is wrong with the URL to ask, where the kind is `address`, by the name http's `Base` has
     * for it: a login in it is told from plain HTTP.
     */
    readonly fault: BaseFault | undefined;
    /** The status the CI answered with, where it answered. */
    readonly status: number | undefined;
    /** What the CI said of a refusal, with every credential withheld. */
    readonly answered: string | undefined;
    /**
     * The most bytes of an answer too long that were read, where the answer named them: the limit
     * that held, which may be less than the request asked for where a policy reads less.
     */
    readonly mostBytes: number | undefined;

    /** @internal */
    constructor(kind: IdTokenKind, ci?: Ci, cause?: BaseError | CallError | HttpError) {
        const call = cause !== undefined && 'status' in cause ? cause : undefined;
        const message = says(kind, ci, call, cause);
        super(message.english, { cause });
        this.said = message.said;
        this.#message = message;
        this.kind = kind;
        this.ci = ci;
        this.fault = cause instanceof BaseError ? cause.kind : undefined;
        this.status = call?.status;
        this.answered = call?.said;
        this.mostBytes = call?.mostBytes;
    }

    explain(code: Code): Problem {
        if (this.kind === 'bad_token') {
            // A request token is refused as every package refuses a credential.
            return Problem.saying(code, ...Credential.explained()).withDetail(this.#message);
        }
        return Problem.saying(
            code,
            messages.explainedIdTokenWhat(),
            messages.explainedIdTokenMeans(),
            todo(this.kind),
        ).withDetail(this.#message);
    }
}

/** What to do, for each kind, as the crate's problem says it. */
function todo(kind: IdTokenKind): Sentence {
    switch (kind) {
        case 'no_ci':
        case 'unsupported':
            return messages.explainedIdTokenOtherCi();
        case 'unnamed':
        case 'not_set':
        case 'not_granted':
            return messages.explainedIdTokenGive();
        case 'address':
            return messages.explainedIdTokenAddress();
        case 'audience':
            return messages.explainedIdTokenAudience();
        default:
            return messages.explainedIdTokenAgain();
    }
}

/** What went wrong, as the Rust crate says it. */
function says(
    kind: IdTokenKind,
    ci: Ci | undefined,
    call: CallError | undefined,
    cause: BaseError | CallError | HttpError | undefined,
): Message {
    const named = ci === undefined ? 'the CI' : title(ci);
    const azure = ci === 'azure_pipelines';
    switch (kind) {
        case 'no_ci':
            return messages.idTokenNoCi();
        case 'unsupported':
            return messages.idTokenUnsupported(named);
        case 'unnamed':
            return azure
                ? messages.idTokenUnnamedConnection(named, AZURE_SERVICE_CONNECTION)
                : messages.idTokenUnnamed(named);
        case 'not_set':
            return messages.idTokenNotSet(named);
        case 'not_granted':
            return azure
                ? messages.idTokenNotMapped(named, AZURE_REQUEST_URL, AZURE_ACCESS_TOKEN)
                : messages.idTokenNotGranted(named, GITHUB_REQUEST_URL, GITHUB_REQUEST_TOKEN);
        case 'bad_token':
            return messages.idTokenBadToken(Credential.refused(), named);
        case 'address': {
            const what = messages.idTokenAddress(named);
            return cause instanceof BaseError ? messages.partFault(what, messageOf(cause)) : what;
        }
        case 'refused':
            return answeredWith(messages.idTokenRefused(named), call);
        case 'too_long': {
            const what = messages.idTokenTooLong(named);
            const most = call?.mostBytes;
            return most === undefined ? what : messages.partLimit(what, most);
        }
        case 'unanswered':
            return messages.idTokenUnanswered(named);
        case 'unreadable':
            return messages.idTokenUnreadable(named, MOST_ID_TOKEN_BYTES);
        case 'audience':
            return messages.idTokenAudience(named);
        case 'unreachable': {
            const what = messages.idTokenUnreachable();
            return cause instanceof HttpError
                ? messages.partUnanswered(what, messageOf(cause))
                : what;
        }
    }
}

/** `what`, with the status the CI answered with after it, and what it said where it said anything. */
function answeredWith(what: Message, call: CallError | undefined): Message {
    if (call === undefined) {
        return what;
    }
    const status = messages.partStatus(what, call.status);
    return call.said === undefined || call.said === ''
        ? status
        : messages.partSaid(status, call.said);
}
