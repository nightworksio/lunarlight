// Why a request could not be written or a forge's answer was refused, by the same kinds as in Rust.

import { type Code, type Explain, Problem, withheldText } from '@nightworksio/lunarlight-problem';

/** What went wrong, by the name it has in every language. */
export type Kind =
    | 'bad_url'
    | 'bad_repository'
    | 'bad_name'
    | 'empty'
    | 'unsupported'
    | 'malformed'
    | 'too_long'
    | 'bad_link'
    | 'elsewhere'
    | 'unauthorized'
    | 'forbidden'
    | 'rate_limited'
    | 'answered'
    | 'unanswered';

/** What each kind means, as a sentence without its full stop. */
const SAYS: Readonly<Record<Kind, string>> = {
    bad_url:
        'the API is not the URL of a host over HTTPS, or over HTTP to this machine, on its own',
    bad_repository: "the repository's path is not the names its forge takes, joined by `/`",
    bad_name: 'the tag, branch, commit or number names nothing a forge is asked for',
    empty: 'the title, the comment or the branch is empty',
    unsupported: "the forge's API cannot do what was asked",
    malformed: "the forge's answer is not the JSON it should be",
    too_long: "the forge's answer is longer than is read",
    bad_link: "the listing's links are not written as RFC 8288 says",
    elsewhere: "the listing's next page is outside the API it was asked of",
    unauthorized: 'the forge asks for a token that was not given or was refused',
    forbidden: 'the token may not do what was asked',
    rate_limited: "the forge's rate limit was reached",
    answered: 'the forge answered with a status that is no answer to what was asked',
    unanswered: 'nothing answered',
};

/** Every kind, in the order Rust lists them. */
export const KINDS: readonly Kind[] = Object.keys(SAYS) as Kind[];

/**
 * Why nothing answered a request, as the caller's client tells it: it may not reach the host its
 * URL names (`refused`), no connection was made (`unconnected`), the connection broke off
 * (`broken`), or the host did not answer in time (`timed_out`).
 */
export type Unanswered = 'refused' | 'unconnected' | 'broken' | 'timed_out';

/** What happened to a request nothing answered, as the end of a sentence. */
const HAPPENED: Readonly<Record<Unanswered, string>> = {
    refused: 'may not be reached',
    unconnected: 'could not be reached',
    broken: 'broke off before it answered',
    timed_out: 'did not answer in time',
};

/** What an error holds beside its kind, each where it is part of it. */
export interface Context {
    /** The status the forge answered with, where it answered one that is part of the reason. */
    readonly status?: number | undefined;
    /** The origin a listing's next page led to, where that is the reason. */
    readonly origin?: string | undefined;
    /** How long the forge asked to be left alone, in seconds, where its rate limit was reached. */
    readonly wait?: number | undefined;
    /** What the forge said of a refusal. */
    readonly said?: string | undefined;
    /** Why nothing answered, where nothing did. */
    readonly unanswered?: Unanswered | undefined;
}

/** What it means that the caller's own input was refused: nothing was asked of the forge. */
const UNASKED = 'Nothing was asked of the forge.';

/** What it means that the forge was asked and its answer refused. */
const REFUSED = 'Nothing the forge answered was used.';

/** What happened, what it means and what to do, for each kind. */
function explained(kind: Kind): readonly [string, string, string] {
    switch (kind) {
        case 'bad_url':
        case 'bad_repository':
        case 'bad_name':
        case 'empty':
            return [
                'The forge, the repository or what was asked of it is not written as the forge reads it.',
                UNASKED,
                "Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project's full path, and give each title, branch and tag.",
            ];
        case 'unsupported':
            return [
                "The forge's API cannot do what was asked.",
                UNASKED,
                'Ask it another way the forge takes, such as without labels by name on Forgejo or without a draft on GitLab.',
            ];
        case 'unauthorized':
        case 'forbidden':
            return [
                'The forge refuses the token, or what it may do.',
                REFUSED,
                'Give a token that may read or write the repository, with the scopes the forge asks for.',
            ];
        case 'rate_limited':
            return [
                "The forge's rate limit was reached.",
                REFUSED,
                'Wait until it resets, then ask again; with a token the limit is higher.',
            ];
        case 'elsewhere':
            return [
                'The forge led to a page outside the API it was asked of.',
                REFUSED,
                'Name the API at the address the forge writes its own links with.',
            ];
        case 'unanswered':
            return [
                'The forge did not answer.',
                'The request may or may not have reached it.',
                'Check that the forge can be reached from here, then try again.',
            ];
        default:
            return [
                "The forge's answer cannot be read.",
                REFUSED,
                'Try again later, and report the forge if it answers the same.',
            ];
    }
}

/**
 * Why a request could not be written or a forge's answer was refused.
 *
 * None of it holds what was refused. An issue, a branch's name and a forge's answer may hold
 * anything whoever wrote them put there, so an error says what kind of thing was wrong, with the
 * status, the origin, the wait or the forge's own words where those help, and those words with
 * anything that reads as a credential withheld.
 */
export class ForgeError extends Error implements Explain {
    override readonly name = 'ForgeError';
    /** What went wrong, by the name it has in every language. */
    readonly kind: Kind;
    /** The status the forge answered with, where it answered one that is part of the reason. */
    readonly status: number | undefined;
    /** The origin a listing's next page led to, where that is the reason. */
    readonly origin: string | undefined;
    /**
     * How long the forge asked to be left alone, in seconds, by its `Retry-After` or the reset of
     * its rate limit, where its rate limit was reached and it said.
     */
    readonly wait: number | undefined;
    /**
     * What the forge said of a refusal, with anything that reads as a credential withheld: a reason
     * a person can act on, such as that a pull request for the branch is open already.
     */
    readonly said: string | undefined;
    /** The client's account of why nothing answered, where nothing did. */
    readonly unanswered: Unanswered | undefined;

    /** @internal */
    constructor(kind: Kind, context: Context = {}) {
        const said = context.said === undefined ? undefined : withheldText(context.said);
        super(sentence(kind, { ...context, said }));
        this.kind = kind;
        this.status = context.status;
        this.origin = context.origin;
        this.wait = context.wait;
        this.said = said;
        this.unanswered = context.unanswered;
    }

    /**
     * That nothing answered a request, as the caller's client says `why`: what a caller that runs a
     * flow in its own way throws, so that it is told as the flows tell their own refusals.
     */
    static unanswered(why: Unanswered): ForgeError {
        return new ForgeError('unanswered', { unanswered: why });
    }

    explain(code: Code): Problem {
        const [what, means, todo] = explained(this.kind);
        return new Problem(code, what, means, todo, this.message);
    }
}

/** The kind's sentence, then the status, the origin, the wait and what the forge said, where there are any. */
function sentence(kind: Kind, { status, origin, wait, said, unanswered }: Context): string {
    let says = SAYS[kind];
    if (unanswered !== undefined) {
        return `${says}: the forge ${HAPPENED[unanswered]}`;
    }
    if (status !== undefined) {
        says += ` (${status})`;
    }
    if (origin !== undefined) {
        says += ` at ${origin}`;
    }
    if (wait !== undefined) {
        says += `; it resets in ${Math.floor(wait)}s`;
    }
    if (said !== undefined) {
        says += `: ${said}`;
    }
    return says;
}

/** Whether a request nothing answered provably never left, so one that must not be made twice may be made again. */
export function unsent(why: Unanswered): boolean {
    return why === 'refused' || why === 'unconnected';
}
