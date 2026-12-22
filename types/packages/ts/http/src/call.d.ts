import { type HttpRequest } from './flow.ts';
import { type MediaReading } from './media.ts';
import { type HttpResponse } from './response.ts';
/** The most characters of a refusal's body that its error quotes. */
export declare const MOST_SAID = 300;
/** Why the answer to a JSON call is not the JSON it should be, by its name in every language. */
export type CallKind = 'status' | 'too_long' | 'not_json';
/**
 * The answer to a JSON call is not the JSON it should be: why, its status, what a refusal said, and
 * for an answer too long the most bytes of it that were read.
 */
export declare class CallError extends Error {
    readonly name = "CallError";
    /** The kind's name, the same in every language. */
    readonly kind: CallKind;
    /** The status the answer came with. */
    readonly status: number;
    /** What a refusal's body says, withheld and cut short; nothing for another kind or a body not read. */
    readonly said: string | undefined;
    /**
     * The most bytes of the body that were read, as the answer's `mostBytes` names them, for
     * `too_long`: the limit that held, which may be less than the request asked for. Nothing for
     * another kind, or where the answer names none.
     */
    readonly mostBytes: number | undefined;
    /** @internal */
    constructor(kind: CallKind, status: number, body?: Uint8Array | string | null, mostBytes?: number);
}
/**
 * `request` sending `body`, which is JSON, saying so by its `Content-Type` and asking for JSON back
 * by its `Accept`, each in place of any it carried.
 */
export declare function withJson(request: HttpRequest, body: string): HttpRequest;
/**
 * The body of `response`, an answer to a JSON call, for the caller's own JSON reader. A
 * {@link CallError} where the status is no success, quoting at most {@link MOST_SAID} characters of
 * the body, withheld; where the body was longer than was read, naming the response's `mostBytes`;
 * and where its `Content-Type`, read as `reading` says, names a media type that is not JSON, or none
 * that can be read. An answer that names no type is read as JSON.
 */
export declare function jsonBodyOf(response: HttpResponse, reading?: MediaReading): Uint8Array | string;
