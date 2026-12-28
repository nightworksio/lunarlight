// Why a server was not built, an answer not taken, a line not read or a request over HTTP not let
// in, by the same reasons as in Rust.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/**
 * Why a server was not built, an answer not taken, a line not read or a request over HTTP not let
 * in, by the name it has in every language.
 */
export type Reason =
    | 'bad_name'
    | 'duplicate'
    | 'too_many'
    | 'bad_schema'
    | 'unasked'
    | 'mismatched'
    | 'bad_structured'
    | 'off_schema'
    | 'unsupported'
    | 'bad_progress'
    | 'too_large'
    | 'not_utf8'
    | 'embedded_newline'
    | 'origin'
    | 'method'
    | 'not_acceptable'
    | 'bad_version'
    | 'bad_session'
    | 'no_session'
    | 'unknown_session'
    | 'bad_event_id'
    | 'forgotten'
    | 'bad_state'
    | 'bad_retry'
    | 'unrandom';

/** What each reason means, as a sentence without its full stop. */
const SAID: Readonly<Record<Reason, () => Message>> = {
    bad_name: messages.reasonBadName,
    duplicate: messages.reasonDuplicate,
    too_many: messages.reasonTooMany,
    bad_schema: messages.reasonBadSchema,
    unasked: messages.reasonUnasked,
    mismatched: messages.reasonMismatched,
    bad_structured: messages.reasonBadStructured,
    off_schema: messages.reasonOffSchema,
    unsupported: messages.reasonUnsupported,
    bad_progress: messages.reasonBadProgress,
    too_large: messages.reasonTooLarge,
    not_utf8: messages.reasonNotUtf8,
    embedded_newline: messages.reasonEmbeddedNewline,
    origin: messages.reasonOrigin,
    method: messages.reasonMethod,
    not_acceptable: messages.reasonNotAcceptable,
    bad_version: messages.reasonBadVersion,
    bad_session: messages.reasonBadSession,
    no_session: messages.reasonNoSession,
    unknown_session: messages.reasonUnknownSession,
    bad_event_id: messages.reasonBadEventId,
    forgotten: messages.reasonForgotten,
    bad_state: messages.reasonBadState,
    bad_retry: messages.reasonBadRetry,
    unrandom: messages.reasonUnrandom,
};

/** Every reason, in the order Rust declares them. */
export const REASONS: readonly Reason[] = Object.keys(SAID) as Reason[];

/** The status a request over HTTP is refused with, for each reason one is refused for. */
const STATUSES: Readonly<Partial<Record<Reason, number>>> = {
    origin: 403,
    method: 405,
    not_acceptable: 406,
    bad_version: 400,
    bad_session: 400,
    no_session: 400,
    unknown_session: 404,
    bad_event_id: 400,
    forgotten: 400,
};

/**
 * The status a request over HTTP is answered with where it is refused for `reason`, and nothing
 * for a reason no request is refused for.
 */
export function statusOf(reason: Reason): number | undefined {
    return STATUSES[reason];
}

/**
 * What `reason` means, as a sentence without its full stop.
 *
 * @internal
 */
export function saysOf(reason: Reason): string {
    return SAID[reason]().english;
}

/**
 * Why a server was not built, an answer not taken, a line not read or a request over HTTP not let
 * in.
 *
 * It holds its reason and, for a schema, a word of the schema reader's: the kind of its refusal, or
 * the keyword a value does not meet. It never holds a message, a name or a value, so any of it may
 * be printed.
 */
export class McpError extends Error implements Says {
    override readonly name = 'McpError';
    /** What it says, in no language. */
    readonly said: Said;
    /** Why, by the name it has in every language. */
    readonly kind: Reason;
    /**
     * The schema reader's word for it: for `bad_schema` the kind of its refusal, and for
     * `off_schema` the keyword not met.
     */
    readonly detail: string | undefined;
    /** The status a request over HTTP is answered with where this refused it. */
    readonly status: number | undefined;

    /** @internal */
    constructor(kind: Reason, detail?: string) {
        const what = SAID[kind]();
        const message = detail === undefined ? what : messages.partDetail(what, detail);
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.detail = detail;
        this.status = STATUSES[kind];
    }
}
