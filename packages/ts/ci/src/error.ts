// Why the run's ID token was not had, by the same kinds as in Rust.

import {
    BaseError,
    type BaseFault,
    type CallError,
    Credential,
    type HttpError,
    tooLongClause,
} from '@nightworksio/lunarlight-http';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';

import {
    AZURE_ACCESS_TOKEN,
    AZURE_REQUEST_URL,
    AZURE_SERVICE_CONNECTION,
    GITHUB_REQUEST_TOKEN,
    GITHUB_REQUEST_URL,
    MOST_ID_TOKEN_BYTES,
} from './bounds.ts';
import { type Ci, title } from './ci.ts';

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
export class IdTokenError extends Error implements Explain {
    override readonly name = 'IdTokenError';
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
    readonly said: string | undefined;
    /**
     * The most bytes of an answer too long that were read, where the answer named them: the limit
     * that held, which may be less than the request asked for where a policy reads less.
     */
    readonly mostBytes: number | undefined;

    /** @internal */
    constructor(kind: IdTokenKind, ci?: Ci, cause?: BaseError | CallError | HttpError) {
        const call = cause !== undefined && 'status' in cause ? cause : undefined;
        super(says(kind, ci, call, cause), { cause });
        this.kind = kind;
        this.ci = ci;
        this.fault = cause instanceof BaseError ? cause.kind : undefined;
        this.status = call?.status;
        this.said = call?.said;
        this.mostBytes = call?.mostBytes;
    }

    explain(code: Code): Problem {
        if (this.kind === 'bad_token') {
            // A request token is refused as every package refuses a credential.
            const [what, means, todo] = Credential.EXPLAINED;
            return new Problem(code, what, means, todo, this.message);
        }
        return new Problem(
            code,
            "The run's ID token could not be had.",
            'Nothing that takes the token is reached without it.',
            todo(this.kind),
            this.message,
        );
    }
}

/** What to do, for each kind, as the crate's problem says it. */
function todo(kind: IdTokenKind): string {
    switch (kind) {
        case 'no_ci':
        case 'unsupported':
            return 'Run the job on a CI that issues ID tokens, or name the variable that holds one.';
        case 'unnamed':
        case 'not_set':
        case 'not_granted':
            return "Give the job its ID token as its CI's documentation says, and name what the CI leaves to the job.";
        case 'address':
            return "Run the job where the CI's address for ID tokens is https, with no login in it.";
        case 'audience':
            return 'Ask for the audience the token is made for, or have the CI make it for the one asked.';
        default:
            return 'Ask again; if the CI answers the same, read what it said.';
    }
}

/**
 * What went wrong, as the Rust crate's `Display` writes it: an answer too long names the limit that
 * held, and none where the answer names none.
 */
function says(
    kind: IdTokenKind,
    ci: Ci | undefined,
    call: CallError | undefined,
    cause: Error | undefined,
): string {
    const status = call?.status;
    const said = call?.said;
    const named = ci === undefined ? 'the CI' : title(ci);
    const azure = ci === 'azure_pipelines';
    switch (kind) {
        case 'no_ci':
            return 'no CI known here runs this job, so it has no ID token';
        case 'unsupported':
            return `${named} hands a job no ID token in a way read here; name the variable that holds one`;
        case 'unnamed':
            return azure
                ? `${named} makes an ID token for a service connection; name it, or run the step in a task that sets ${AZURE_SERVICE_CONNECTION}`
                : `${named} holds an ID token in the variable the job's id_tokens names; name that variable`;
        case 'not_set':
            return `${named} set no variable that holds the ID token`;
        case 'not_granted':
            return azure
                ? `${named} hands this step no ${AZURE_REQUEST_URL} and ${AZURE_ACCESS_TOKEN}; map System.AccessToken into the step's environment`
                : `${named} hands this job no ${GITHUB_REQUEST_URL} and ${GITHUB_REQUEST_TOKEN}; give the job write access to id-token in its permissions`;
        case 'bad_token':
            return `${Credential.REFUSED}, so no ID token is asked of ${named}`;
        case 'address':
            return `${named} names an address for ID tokens that is refused${because(cause)}`;
        case 'refused': {
            let refused = `${named} refused the request for an ID token`;
            if (status !== undefined) {
                refused += ` with ${status}`;
            }
            if (said !== undefined && said !== '') {
                refused += `: ${said}`;
            }
            return refused;
        }
        case 'too_long':
            return `${named} answered the request for an ID token with more than is read${tooLongClause(call?.mostBytes)}`;
        case 'unanswered':
            return `${named} answered the request for an ID token with no token`;
        case 'unreadable':
            return `the ID token from ${named} is no JWT of at most ${MOST_ID_TOKEN_BYTES} bytes`;
        case 'audience':
            return `the ID token from ${named} is not meant for the audience asked`;
        case 'unreachable':
            return `the request for an ID token went unanswered${because(cause)}`;
    }
}

/** What `cause` says, as the end of a sentence it is the reason of: nothing where there is none. */
function because(cause: Error | undefined): string {
    return cause === undefined ? '' : `: ${cause.message}`;
}
