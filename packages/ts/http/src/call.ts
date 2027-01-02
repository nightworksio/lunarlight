// A call to a JSON API, as the Rust crate's `call` module makes and reads one: a request that sends
// JSON and asks for it, and the body of an answer read as the JSON it should be, or why it is not. A
// refusal quotes an excerpt of its body, withheld whole before it is cut. No JSON is parsed here.

import { lossy, utf8 } from '@nightworksio/lunarlight-shared';
import { SecretText, excerpt } from '@nightworksio/lunarlight-secret';

import { type HttpRequest, replacing } from './flow.ts';
import { JSON_TYPE, type MediaReading, MediaType } from './media.ts';
import { type HttpResponse, headerOf, succeeded, tooLongClause } from './response.ts';

/** The most characters of a refusal's body that its error quotes. */
export const MOST_SAID = 300;

/**
 * The most bytes of a refusal's body read as UTF-8 to make its excerpt, which reads ahead of its cut
 * as the secret package's `excerpt` does: a long body costs nothing.
 */
const MOST_READ = 4096;

/** Why the answer to a JSON call is not the JSON it should be, by its name in every language. */
export type CallKind = 'status' | 'too_long' | 'not_json';

/**
 * What a refusal of each kind but `status` says, which says the status and what the body said: one
 * too long names the most bytes that were read, where the answer names them.
 */
const CALL_SAYS: Readonly<Record<Exclude<CallKind, 'status'>, string>> = {
    too_long: 'the answer is longer than is read',
    not_json: 'the answer is not JSON',
};

/**
 * The answer to a JSON call is not the JSON it should be: why, its status, what a refusal said, and
 * for an answer too long the most bytes of it that were read.
 */
export class CallError extends Error {
    override readonly name = 'CallError';
    /** The kind's name, the same in every language. */
    readonly kind: CallKind;
    /** The status the answer came with. */
    readonly status: number;
    /**
     * What a refusal's body answered, withheld and cut short; nothing for another kind or a body not
     * read. It is `answered` in every client, as `said` is what an error says.
     */
    readonly answered: string | undefined;
    /**
     * The most bytes of the body that were read, as the answer's `mostBytes` names them, for
     * `too_long`: the limit that held, which may be less than the request asked for. Nothing for
     * another kind, or where the answer names none.
     */
    readonly mostBytes: number | undefined;

    /** @internal */
    constructor(
        kind: CallKind,
        status: number,
        body?: Uint8Array | string | null,
        mostBytes?: number,
    ) {
        const answered = body === undefined || body === null ? undefined : excerptOf(body);
        const detail = answered === undefined ? '' : `: ${answered}`;
        const most = kind === 'too_long' ? mostBytes : undefined;
        super(
            kind === 'status'
                ? `the service answered ${status}${detail}`
                : `${CALL_SAYS[kind]}${tooLongClause(most)}`,
        );
        this.kind = kind;
        this.status = status;
        this.answered = answered;
        this.mostBytes = most;
    }
}

/**
 * `request` sending `body`, which is JSON, saying so by its `Content-Type` and asking for JSON back
 * by its `Accept`, each in place of any it carried.
 */
export function withJson(request: HttpRequest, body: string): HttpRequest {
    const typed = replacing(request, 'Content-Type', SecretText.of(JSON_TYPE));
    return replacing(typed, 'Accept', SecretText.of(JSON_TYPE)).with({ body });
}

/**
 * The body of `response`, an answer to a JSON call, for the caller's own JSON reader. A
 * {@link CallError} where the status is no success, quoting at most {@link MOST_SAID} characters of
 * the body, withheld; where the body was longer than was read, naming the response's `mostBytes`;
 * and where its `Content-Type`, read as `reading` says, names a media type that is not JSON, or none
 * that can be read. An answer that names no type is read as JSON.
 */
export function jsonBodyOf(
    response: HttpResponse,
    reading: MediaReading = 'strict',
): Uint8Array | string {
    if (!succeeded(response)) {
        throw new CallError('status', response.status, response.body);
    }
    const named = headerOf(response, 'content-type');
    if (named !== undefined && MediaType.read(named, reading)?.isJson() !== true) {
        throw new CallError('not_json', response.status);
    }
    if (response.body === null) {
        throw new CallError('too_long', response.status, undefined, response.mostBytes);
    }
    return response.body;
}

/** At most {@link MOST_SAID} characters of `body`, withheld before it is cut. */
function excerptOf(body: Uint8Array | string): string {
    const bytes = typeof body === 'string' ? utf8(body) : body;
    return excerpt(lossy(bytes.subarray(0, MOST_READ)), MOST_SAID);
}
