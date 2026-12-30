// Why a frame was not read, a frame not sent, or a session stopped, by the same kinds as in Rust.

import { Credential } from '@nightworksio/lunarlight-http';

/** Why a frame was not read, a frame not sent, or a session stopped, by its name in every language. */
export type Kind =
    | 'unreadable'
    | 'too_large'
    | 'too_deep'
    | 'repeated'
    | 'malformed'
    | 'closed'
    | 'disabled'
    | 'refused'
    | 'unreachable'
    | 'outside'
    | 'bad_url'
    | 'bad_token'
    | 'bad_agent'
    | 'not_ready'
    | 'bad_payload'
    | 'oversized'
    | 'reserved'
    | 'limited';

/** What each kind means, as a sentence without its full stop. */
const SAYS: Readonly<Record<Kind, string>> = {
    unreadable: 'the frame is not JSON',
    too_large: 'the frame is longer than the session reads',
    too_deep: 'the frame nests deeper than the session reads',
    repeated: 'the frame names a member twice',
    malformed: 'the frame is not written as the platform writes one',
    closed: 'the platform closed the connection, and reconnecting cannot help',
    disabled: 'Socket Mode is turned off for the app',
    refused: 'the platform refused the token or the request for a connection',
    unreachable: 'the request for a connection may not reach its host',
    outside: 'the platform named an address outside the domains the session may connect to',
    bad_url: 'the URL is not a wss address with a host',
    bad_token: Credential.REFUSED,
    bad_agent: 'the User-Agent is empty, or holds a byte its header cannot carry',
    not_ready: 'there is no connection ready to send on',
    bad_payload: 'what was to be sent is not JSON',
    oversized: 'what was to be sent is longer than the platform takes',
    reserved: 'the session sends that itself',
    limited: "sending more now would pass the platform's rate limit",
};

/** Every kind, in the order Rust lists them. */
export const KINDS: readonly Kind[] = Object.keys(SAYS) as Kind[];

/** What `kind` means, as a sentence without its full stop. */
export function says(kind: Kind): string {
    return SAYS[kind];
}

/** What an error holds beside its kind, each where it is part of it. */
export interface Context {
    /** The byte of the frame where it is wrong, where a frame was read. */
    readonly offset?: number;
    /** The close code the platform ended the connection with, for `closed`. */
    readonly closeCode?: number;
    /** The status the platform answered with, for `refused`. */
    readonly status?: number;
    /**
     * The error code the platform named a refusal by, where it is one of the codes that refuse the
     * token: a short word, which holds nothing of what was sent.
     */
    readonly answered?: string;
    /** How many milliseconds until the rate limit lets one more through, for `limited`. */
    readonly retryAfter?: number;
}

/**
 * Why a frame was not read, a frame not sent, or a session stopped.
 *
 * It holds numbers, and of what the platform said only an error code that is a short word. It never
 * holds a frame, so any of it may be printed.
 */
export class GatewayError extends Error {
    override readonly name = 'GatewayError';
    /** Why, by the name it has in every language. */
    readonly kind: Kind;
    /** The byte of the frame where it is wrong, where a frame was read. */
    readonly offset: number | undefined;
    /** The close code the platform ended the connection with, for `closed`. */
    readonly closeCode: number | undefined;
    /** The status the platform answered with, for `refused`. */
    readonly status: number | undefined;
    /**
     * The error code the platform named a refusal by, where it is a short word. It is `answered`
     * in every client, as `said` is what an error says.
     */
    readonly answered: string | undefined;
    /**
     * How many milliseconds until the rate limit lets one more through, for `limited`, rounded up,
     * so a caller that waits as long is let through.
     */
    readonly retryAfter: number | undefined;

    constructor(kind: Kind, context: Context = {}) {
        super(sentence(kind, context));
        this.kind = kind;
        this.offset = context.offset;
        this.closeCode = context.closeCode;
        this.status = context.status;
        this.answered = context.answered;
        this.retryAfter =
            context.retryAfter === undefined ? undefined : Math.ceil(context.retryAfter);
    }
}

/** The kind's sentence, then what the error holds, each where it holds it. */
function sentence(
    kind: Kind,
    { offset, closeCode, status, answered, retryAfter }: Context,
): string {
    let says = SAYS[kind];
    if (offset !== undefined) {
        says += `, at byte ${offset}`;
    }
    if (closeCode !== undefined) {
        says += `, with close code ${closeCode}`;
    }
    if (status !== undefined) {
        says += `, with status ${status}`;
    }
    if (answered !== undefined) {
        says += `, saying ${answered}`;
    }
    if (retryAfter !== undefined) {
        says += `, for ${Math.ceil(retryAfter)} ms more`;
    }
    return says;
}
