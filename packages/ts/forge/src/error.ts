// Why a request could not be written or a forge's answer was refused, by the same kinds as in Rust.

import {
    Credential,
    type Unanswered,
    aroundAnswer,
    refusedBeforeSending,
} from '@nightworksio/lunarlight-http';
import { type Code, type Explain, Problem } from '@nightworksio/lunarlight-problem';
import {
    KindedError,
    type Message,
    type Sentence,
    joined,
    messageOf,
} from '@nightworksio/lunarlight-said';
import { wholeSeconds } from '@nightworksio/lunarlight-units';

import * as messages from './messages.ts';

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

/** What each kind says, as a sentence without its full stop. */
const REASONS: Readonly<Record<Kind, () => Message>> = {
    bad_url: messages.reasonBadUrl,
    bad_token: () => Credential.refused(),
    bad_repository: messages.reasonBadRepository,
    bad_name: messages.reasonBadName,
    bad_path: messages.reasonBadPath,
    empty: messages.reasonEmpty,
    too_many: messages.reasonTooMany,
    unsupported: messages.reasonUnsupported,
    malformed: messages.reasonMalformed,
    too_long: messages.reasonTooLong,
    bad_link: messages.reasonBadLink,
    elsewhere: messages.reasonElsewhere,
    unauthorized: messages.reasonUnauthorized,
    forbidden: messages.reasonForbidden,
    rate_limited: messages.reasonRateLimited,
    not_a_file: messages.reasonNotAFile,
    conflict: messages.reasonConflict,
    missing: messages.reasonMissing,
    not_an_event: messages.reasonNotAnEvent,
    no_token: messages.reasonNoToken,
    unsigned: messages.reasonUnsigned,
    declined: messages.reasonDeclined,
    answered: messages.reasonAnswered,
    unanswered: messages.reasonUnanswered,
};

/** What an error says of a request nothing answered, by how far it got. */
const UNANSWERED: Readonly<Record<Unanswered, (what: Message) => Message>> = {
    unsendable: messages.unansweredUnsendable,
    refused: messages.unansweredRefused,
    unconnected: messages.unansweredUnconnected,
    broken: messages.unansweredBroken,
    timed_out: messages.unansweredTimedOut,
};

/** Every kind, in the order Rust lists them. */
export const KINDS: readonly Kind[] = Object.keys(REASONS) as Kind[];

/** What `kind` means, as a sentence without its full stop. */
export function says(kind: Kind): string {
    return REASONS[kind]().english;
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

/** What happened, what it means and what to do, for each kind. */
function explained(kind: Kind): readonly [Sentence, Sentence, Sentence] {
    switch (kind) {
        case 'bad_url':
        case 'bad_repository':
        case 'bad_name':
        case 'bad_path':
        case 'empty':
        case 'too_many':
            return [
                messages.explainedWrittenWhat(),
                messages.explainedUnasked(),
                messages.explainedWrittenTodo(),
            ];
        case 'bad_token':
            // A token is refused as every package refuses a credential.
            return Credential.explained();
        case 'conflict':
            return [
                messages.explainedConflictWhat(),
                messages.explainedUnwritten(),
                messages.explainedConflictTodo(),
            ];
        case 'not_a_file':
            return [
                messages.explainedFileWhat(),
                messages.explainedRefused(),
                messages.explainedFileTodo(),
            ];
        case 'missing':
            return [
                messages.explainedMissingWhat(),
                messages.explainedMissingMeans(),
                messages.explainedMissingTodo(),
            ];
        case 'declined':
            return [
                messages.explainedDeclinedWhat(),
                messages.explainedDeclinedMeans(),
                messages.explainedDeclinedTodo(),
            ];
        case 'unsupported':
            return [
                messages.explainedUnsupportedWhat(),
                messages.explainedUnasked(),
                messages.explainedUnsupportedTodo(),
            ];
        case 'unauthorized':
        case 'forbidden':
            return [
                messages.explainedTokenWhat(),
                messages.explainedRefused(),
                messages.explainedTokenTodo(),
            ];
        case 'rate_limited':
            return [
                messages.explainedLimitedWhat(),
                messages.explainedRefused(),
                messages.explainedLimitedTodo(),
            ];
        case 'elsewhere':
            return [
                messages.explainedElsewhereWhat(),
                messages.explainedRefused(),
                messages.explainedElsewhereTodo(),
            ];
        case 'not_an_event':
            return [
                messages.explainedEventWhat(),
                messages.explainedEventMeans(),
                messages.explainedEventTodo(),
            ];
        case 'no_token':
            return [
                messages.explainedNoTokenWhat(),
                messages.explainedRefused(),
                messages.explainedNoTokenTodo(),
            ];
        case 'unsigned':
            return [
                messages.explainedUnsignedWhat(),
                messages.explainedUnasked(),
                messages.explainedUnsignedTodo(),
            ];
        case 'unanswered':
            return [
                messages.explainedUnansweredWhat(),
                messages.explainedUnansweredMeans(),
                messages.explainedUnansweredTodo(),
            ];
        default:
            return [
                messages.explainedUnreadWhat(),
                messages.explainedRefused(),
                messages.explainedUnreadTodo(),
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
export class ForgeError extends KindedError<Kind> implements Explain {
    override readonly name = 'ForgeError';
    /** What went wrong, by the name it has in every language. */
    declare readonly kind: Kind;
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
     * `context.answered` is withheld already: an excerpt the withholder cut, as the Rust
     * crate's error takes a `Quoted`, which only withholding makes.
     */
    constructor(kind: Kind, context: Context = {}) {
        super(kind, sentence(kind, context));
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
        return Problem.saying(code, ...explained(this.kind)).withDetail(this.told);
    }
}

/**
 * The kind's sentence, then the most bytes that were read, the status, the member that did not
 * read, the origin, the wait and what the forge answered, where there are any. What the forge
 * answered and what a signer threw are in no message's public arguments.
 */
function sentence(kind: Kind, context: Context): Message {
    const reason = REASONS[kind]();
    const { crypto, unanswered } = context;
    if (unanswered !== undefined) {
        return UNANSWERED[unanswered](reason);
    }
    if (crypto instanceof KindedError) {
        return joined.becauseWithheld(reason, messageOf(crypto));
    }
    if (crypto instanceof Error) {
        return joined.becauseWords(reason, crypto.message);
    }
    let said = aroundAnswer(reason, context);
    if (context.detail !== undefined) {
        said = messages.partDetail(said, context.detail);
    }
    if (context.origin !== undefined) {
        said = messages.partOrigin(said, context.origin);
    }
    if (context.retryAfter !== undefined) {
        said = messages.partReset(said, wholeSeconds(context.retryAfter));
    }
    if (context.answered !== undefined) {
        said = messages.partSaid(said, context.answered);
    }
    return said;
}
