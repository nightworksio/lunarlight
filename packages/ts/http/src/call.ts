// A call to a JSON API, as the Rust crate's `call` module makes and reads one: a request that sends
// JSON and asks for it, and the body of an answer read as the JSON it should be, or why it is not. A
// refusal quotes an excerpt of its body, withheld whole before it is cut. No JSON is parsed here.

import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';
import { SecretText, withheldText } from '@nightworksio/lunarlight-secret';

import type { HttpRequest } from './flow.ts';
import { JSON_TYPE, MediaType } from './media.ts';
import { type HttpResponse, headerOf, succeeded } from './response.ts';

/** The most characters of a refusal's body that its error quotes. */
export const MOST_SAID = 300;

/** The most bytes of a refusal's body read to make its excerpt. */
const MOST_READ = 4096;

/** Why the answer to a JSON call is not the JSON it should be, by its name in every language. */
export type CallKind = 'status' | 'too_long' | 'not_json';

/** The answer to a JSON call is not the JSON it should be: why, its status, and what a refusal said. */
export class CallError extends Error {
    override readonly name = 'CallError';
    /** The kind's name, the same in every language. */
    readonly kind: CallKind;
    /** The status the answer came with. */
    readonly status: number;
    /** What a refusal's body says, withheld and cut short; nothing for another kind or a body not read. */
    readonly said: string | undefined;

    /** @internal */
    constructor(kind: CallKind, status: number, body?: Uint8Array | string | null) {
        const said = body === undefined || body === null ? undefined : excerpt(body);
        super(
            kind === 'status'
                ? `the service answered ${status}${said === undefined ? '' : `: ${said}`}`
                : kind === 'too_long'
                  ? 'the answer is longer than the request reads'
                  : 'the answer is not JSON',
        );
        this.kind = kind;
        this.status = status;
        this.said = said;
    }
}

/**
 * `request` sending `body`, which is JSON, saying so by its `Content-Type` and asking for JSON back
 * by its `Accept`, each in place of any it carried.
 */
export function withJson(request: HttpRequest, body: string): HttpRequest {
    const kept = request.headers.filter(([name]) => !/^(?:content-type|accept)$/i.test(name));
    return {
        ...request,
        headers: [
            ...kept,
            ['Content-Type', SecretText.of(JSON_TYPE)],
            ['Accept', SecretText.of(JSON_TYPE)],
        ],
        body,
    };
}

/**
 * The body of `response`, an answer to a JSON call, for the caller's own JSON reader. A
 * {@link CallError} where the status is no success, quoting at most {@link MOST_SAID} characters of
 * the body, withheld; where the body was longer than the request reads; and where it names a media
 * type that is not JSON, or none that can be read. An answer that names no type is read as JSON.
 */
export function jsonBodyOf(response: HttpResponse): Uint8Array | string {
    if (!succeeded(response)) {
        throw new CallError('status', response.status, response.body);
    }
    const named = headerOf(response, 'content-type');
    if (named !== undefined && MediaType.parse(named)?.isJson() !== true) {
        throw new CallError('not_json', response.status);
    }
    if (response.body === null) {
        throw new CallError('too_long', response.status);
    }
    return response.body;
}

/** At most {@link MOST_SAID} characters of `body`, withheld before it is cut. */
function excerpt(body: Uint8Array | string): string {
    const bytes = typeof body === 'string' ? utf8(body) : body;
    const withheld = withheldText(lossy(bytes.subarray(0, MOST_READ)));
    // Withholding what is already withheld leaves it as it is.
    // A character is a code point, as Rust counts one.
    return withheldText(Array.from(withheld).slice(0, MOST_SAID).join(''));
}
