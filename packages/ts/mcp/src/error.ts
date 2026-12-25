// Why a server was not built, an answer not taken, a line not read or a request over HTTP not let
// in, by the same reasons as in Rust.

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
const SAYS: Readonly<Record<Reason, string>> = {
    bad_name: 'a name or a URI is empty, too long, or holds a control character',
    duplicate: 'a name or a URI is given twice',
    too_many: 'there are more entries than the limits take',
    bad_schema: 'the schema is not a JSON Schema object this server reads',
    unasked: 'the ticket names no request the session holds',
    mismatched: 'the outcome is of another kind than what was asked',
    bad_structured: 'what the tool gave is not a JSON object within the limits',
    off_schema: 'what the tool gave does not meet its output schema',
    unsupported: "the outcome holds what the session's revision has no form for",
    bad_progress: 'the progress is no finite number above the one before it',
    too_large: 'the message is longer than the limits take',
    not_utf8: 'the line is not UTF-8',
    embedded_newline: 'the message holds a line end',
    origin: "the request's Origin is not one the gate allows",
    method: "the endpoint does not take the request's method",
    not_acceptable: 'the request does not accept what the endpoint answers with',
    bad_version: 'the request names a revision of the protocol that is not spoken',
    bad_session: "the request's session id is not written as one",
    no_session: 'the request names no session',
    unknown_session: 'the request names a session that is not held',
    bad_event_id: "the event id is none of the stream's",
    forgotten: 'the events after the event id are kept no more',
    bad_state: 'the state is not what a stream writes',
    bad_retry: 'the wait is longer than a stream can say',
    unrandom: 'the host gave no random bytes',
};

/** Every reason, in the order Rust declares them. */
export const REASONS: readonly Reason[] = Object.keys(SAYS) as Reason[];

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
    return SAYS[reason];
}

/**
 * Why a server was not built, an answer not taken, a line not read or a request over HTTP not let
 * in.
 *
 * It holds its reason and, for a schema, a word of the schema reader's: the kind of its refusal, or
 * the keyword a value does not meet. It never holds a message, a name or a value, so any of it may
 * be printed.
 */
export class McpError extends Error {
    override readonly name = 'McpError';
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
        super(detail === undefined ? SAYS[kind] : `${SAYS[kind]}: ${detail}`);
        this.kind = kind;
        this.detail = detail;
        this.status = STATUSES[kind];
    }
}
