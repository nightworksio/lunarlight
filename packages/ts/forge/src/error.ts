// Why a request could not be written or a forge's answer was refused, by the same kinds as in Rust.

import {
    Credential,
    refusedBeforeSending,
    type Unanswered,
    tooLongClause,
    unansweredSays,
} from '@nightworksio/lunarlight-http';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import { wholeSeconds } from '@nightworksio/lunarlight-units';

/** What went wrong, by the name it has in every language. */
export type Kind =
    | 'bad_url'
    | 'bad_token'
    | 'bad_repository'
    | 'bad_name'
    | 'bad_path'
    | 'empty'
    | 'too_many'
    | 'unsupported'
    | 'malformed'
    | 'too_long'
    | 'bad_link'
    | 'elsewhere'
    | 'unauthorized'
    | 'forbidden'
    | 'rate_limited'
    | 'not_a_file'
    | 'conflict'
    | 'missing'
    | 'not_an_event'
    | 'no_token'
    | 'unsigned'
    | 'declined'
    | 'answered'
    | 'unanswered';

/** What each kind means, as a sentence without its full stop. */
const SAYS: Readonly<Record<Kind, string>> = {
    bad_url:
        'the API is not the URL of a host over HTTPS, or over HTTP to this machine, on its own',
    bad_token: Credential.REFUSED,
    bad_repository: "the repository's path is not the names its forge takes, joined by `/`",
    bad_name: 'the tag, branch, commit, marker or number names nothing a forge is asked for',
    bad_path: 'the path is not names joined by `/`, none of them empty',
    empty: "the title, the comment, the message, the branch, the change, the app's issuer or the batch is empty",
    too_many:
        'the change names more files than one commit takes, or one twice, or the batch asks more than one query takes',
    unsupported: "the forge's API cannot do what was asked",
    malformed: "the forge's answer is not the JSON it should be",
    too_long: "the forge's answer is longer than is read",
    bad_link: "the listing's links are not written as RFC 8288 says",
    elsewhere: "the listing's next page is outside the API it was asked of",
    unauthorized: 'the forge asks for a token that was not given or was refused',
    forbidden: 'the token may not do what was asked',
    rate_limited: "the forge's rate limit was reached",
    not_a_file: 'what is at the path is not a file',
    conflict: 'the branch holds other than the write expected',
    missing: 'what the write or the listing names is not there',
    not_an_event: "the delivery's headers name no forge's event",
    no_token: 'the forge answered with no token a header can carry',
    unsigned: "the app's JWT could not be signed",
    declined: 'the forge declined to do what was asked',
    answered: 'the forge answered with a status that is no answer to what was asked',
    unanswered: 'nothing answered',
};

/** Every kind, in the order Rust lists them. */
export const KINDS: readonly Kind[] = Object.keys(SAYS) as Kind[];

/** What `kind` means, as a sentence without its full stop. */
export function says(kind: Kind): string {
    return SAYS[kind];
}

/** What an error holds beside its kind, each where it is part of it. */
export interface Context {
    /** The status the forge answered with, where it answered one that is part of the reason. */
    readonly status?: number | undefined;
    /** The origin a listing's next page led to, where that is the reason. */
    readonly origin?: string | undefined;
    /** The file a write found other than it expected, where the forge answered which. */
    readonly path?: string | undefined;
    /** The member of an answer that did not read, by the name it is read by. */
    readonly detail?: string | undefined;
    /**
     * How long the forge asked to be left alone, in nanoseconds, where its rate limit was reached.
     */
    readonly retryAfter?: bigint | undefined;
    /** What the forge answered of a refusal. */
    readonly answered?: string | undefined;
    /** The most bytes of an answer that were read, where it was longer and a limit held. */
    readonly mostBytes?: number | undefined;
    /** Why nothing answered, where nothing did. */
    readonly unanswered?: Unanswered | undefined;
    /** What the signer threw where it did not sign an app's JWT. */
    readonly crypto?: unknown;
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
        case 'bad_path':
        case 'empty':
        case 'too_many':
            return [
                'The forge, the repository or what was asked of it is not written as the forge reads it.',
                UNASKED,
                "Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project's full path, give each title, branch, tag, message and app's issuer, and each file by its path, once.",
            ];
        case 'bad_token':
            // A token is refused as every package refuses a credential.
            return Credential.EXPLAINED;
        case 'conflict':
            return [
                'The branch holds other than the write expected.',
                'Nothing was written.',
                'Read what the branch holds now, then write again against it.',
            ];
        case 'not_a_file':
            return [
                'What is at the path is not a file: a directory, a link or a submodule.',
                REFUSED,
                'Name the path of a file.',
            ];
        case 'missing':
            return [
                "What the write or the listing names is not there: the repository, the branch, the commit, the run, the job, the variable or the pull request, or the project a listing's later page reads.",
                'Nothing was written, and a listing cut short is not answered as if it were whole.',
                'Make the branch, or name what is there, and read a listing again from its first page.',
            ];
        case 'declined':
            return [
                'The forge declined to do what was asked.',
                'Nothing was done.',
                'Read what the forge said of it, put that right, then ask again.',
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
        case 'not_an_event':
            return [
                "The delivery's headers name no event of a forge this reads.",
                'Nothing of the delivery was read.',
                "Send the forge's webhook here with its own headers, and read it as the forge that sends it.",
            ];
        case 'no_token':
            return [
                'The forge answered with no token a header can carry.',
                REFUSED,
                'Ask for the token again later, and report the forge if it answers the same.',
            ];
        case 'unsigned':
            return [
                "The app's JWT could not be signed.",
                UNASKED,
                "Give the app's private key, as GitHub wrote it, to a signer that signs RS256 with it, and sign at the time it is now.",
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
     * The file a write found other than it expected, where the forge answered which: a `conflict`
     * of a change of several files on GitHub, whose files are compared one by one. It is not in the
     * message, as a path may hold anything its writer put there.
     */
    readonly path: string | undefined;
    /**
     * Which part of an answer, or of a delivery's body, is not the JSON it should be: the innermost
     * member that is missing, written twice or not what it is read as, by the name this package reads
     * it by, `published_at` or `full_name`. Where several are, it is one of them. It is a name of this
     * package's own and never a part of what was answered, which may hold a secret, so it may be
     * logged. None where the answer is no JSON at all, where no one member is at fault, and where what
     * one says, such as a time, is read only after it was.
     */
    readonly detail: string | undefined;
    /**
     * How long the forge asked to be left alone, in nanoseconds, by its `Retry-After` or the reset
     * of its rate limit as http's `rateLimitWait` reads them, where its rate limit was reached and
     * it said.
     */
    readonly retryAfter: bigint | undefined;
    /**
     * What the forge answered of a refusal, with anything that reads as a credential withheld: a
     * reason a person can act on, such as that a pull request for the branch is open already. It is
     * `answered` in every client, as `said` is what an error says.
     */
    readonly answered: string | undefined;
    /**
     * The most bytes of an answer that were read, where it was longer: the limit that held as the
     * client read it, which may be less than the request asked for where an egress policy reads
     * less.
     */
    readonly mostBytes: number | undefined;
    /** The client's account of why nothing answered, where nothing did. */
    readonly unanswered: Unanswered | undefined;
    /** What the signer threw where it did not sign an app's JWT. */
    readonly crypto: unknown;

    /**
     * @internal `context.answered` is withheld already: an excerpt the withholder cut, as the Rust
     * crate's error takes a `Quoted`, which only withholding makes.
     */
    constructor(kind: Kind, context: Context = {}) {
        super(sentence(kind, context));
        this.kind = kind;
        this.status = context.status;
        this.origin = context.origin;
        this.path = context.path;
        this.detail = context.detail;
        this.retryAfter = context.retryAfter;
        this.answered = context.answered;
        this.mostBytes = context.mostBytes;
        this.unanswered = context.unanswered;
        this.crypto = context.crypto;
    }

    /**
     * That nothing answered a request, as the caller's client says `why`: what a caller that runs a
     * flow in its own way throws, so that it is told as the flows tell their own refusals.
     */
    static unanswered(why: Unanswered): ForgeError {
        return new ForgeError('unanswered', { unanswered: why });
    }

    /**
     * Whether asking again later may be answered otherwise: where nothing answered a request that
     * was sent, the forge's rate limit was reached, or the forge failed itself, answering a status
     * of 500 or more. Anything else would be refused again as it is, until what was asked, or what
     * is there, changes.
     */
    transient(): boolean {
        if (this.unanswered !== undefined) {
            return !refusedBeforeSending(this.unanswered);
        }
        return this.kind === 'rate_limited' || (this.status !== undefined && this.status >= 500);
    }

    explain(code: Code): Problem {
        const [what, means, todo] = explained(this.kind);
        return new Problem(code, what, means, todo, this.message);
    }
}

/**
 * The kind's sentence, then the most bytes that were read, the member that did not read, the status,
 * the origin, the wait and what the forge answered, where there are any.
 */
function sentence(
    kind: Kind,
    { status, origin, detail, retryAfter, answered, mostBytes, unanswered, crypto }: Context,
): string {
    let says = SAYS[kind];
    if (unanswered !== undefined) {
        return `${says}: the forge ${unansweredSays(unanswered)}`;
    }
    if (crypto instanceof Error) {
        return `${says}: ${crypto.message}`;
    }
    says += tooLongClause(mostBytes);
    if (detail !== undefined) {
        says += `: \`${detail}\` did not read`;
    }
    if (status !== undefined) {
        says += ` (${status})`;
    }
    if (origin !== undefined) {
        says += ` at ${origin}`;
    }
    if (retryAfter !== undefined) {
        says += `; it resets in ${String(wholeSeconds(retryAfter))}s`;
    }
    if (answered !== undefined) {
        says += `: ${answered}`;
    }
    return says;
}
