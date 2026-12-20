import { Secret, type SecretText } from '../../secret/src/index.ts';
import type { HttpResponse } from './response.ts';
/**
 * The most bytes of a response's body a request reads where nothing says otherwise: 32 MiB, more
 * than any API answers and little enough to hold.
 */
export declare const MOST_RESPONSE: number;
/**
 * One request, as a value: nothing here sends it, so the caller hands it to its own client and the
 * answer back to the flow that asked for it. Its URL and its headers are `SecretText`, so a token
 * either carries is not shown where the request is printed. Its body is a text, or bytes where it is
 * no text, as the Rust crate's body is bytes; one that carries a credential, as a form with a
 * client's secret does, is a `Secret`, as the Rust crate's sealed body is shown by its length alone:
 * the client reads it through {@link exposedBody}. The client reads at most `mostBytes` of the
 * answer, and hands over an `HttpResponse` without its body where the answer is longer.
 */
export interface HttpRequest {
    /** What it does to the resource, in upper case: `GET`, `POST`. */
    readonly method: string;
    /**
     * The absolute URL, with each secret in it held as one, as the Rust crate holds it: a token in
     * its path or its query is not shown where the request is printed. The client reads it through
     * `expose`.
     */
    readonly url: SecretText;
    /** Each name and value, in the order they are sent. */
    readonly headers: readonly (readonly [string, SecretText])[];
    /**
     * The body, where the request sends one: a text, bytes where it is no text, such as a sealed
     * push message, or a `Secret` where it carries a credential.
     */
    readonly body: string | Uint8Array<ArrayBuffer> | Secret | undefined;
    /** The most bytes of the answer's body that are read, {@link MOST_RESPONSE} where nothing says otherwise. */
    readonly mostBytes: number;
    /**
     * Whether sending it again changes nothing that sending it once did not, though its method is
     * not `GET` or `HEAD`: only the caller can say so.
     */
    readonly repeatable?: boolean;
}
/**
 * The value of the header `name` of `request`, in any case of ASCII, where it is sent: the first
 * where it is sent more than once.
 */
export declare function headerIn(request: HttpRequest, name: string): SecretText | undefined;
/**
 * `request` with the header `name` added after the headers it carries, as the Rust crate's
 * `Request::header` adds it: a `HeaderError` where it cannot be written as one header, as
 * {@link unwritable} says: a name that is no token, or a value that is no field-value.
 */
export declare function withHeader(request: HttpRequest, name: string, value: SecretText): HttpRequest;
/**
 * `request` with each of `headers` added after the headers it carries, in their order, each as
 * {@link withHeader} adds one: a `HeaderError` for the first that cannot be written as one header.
 * A package that makes a request gives it every header this way, or one at a time, and never
 * writes one into its headers itself, so that no header a caller's text is in goes unread.
 */
export declare function withHeaders(request: HttpRequest, headers: Iterable<readonly [string, SecretText]>): HttpRequest;
/** What {@link httpRequest} makes a request of. */
export interface RequestParts {
    /** What it does to the resource, in upper case: `GET`, `POST`. */
    readonly method: string;
    /** The absolute URL, with each secret in it held as one. */
    readonly url: SecretText;
    /** Each header, in the order it is sent; none where left out. */
    readonly headers?: Iterable<readonly [string, SecretText]>;
    /** The body, where the request sends one. */
    readonly body?: HttpRequest['body'];
    /** The most bytes of the answer's body that are read; {@link MOST_RESPONSE} where left out. */
    readonly mostBytes?: number;
}
/**
 * The request `parts` make, its headers given as {@link withHeaders} gives them, as the Rust crate's
 * `Request::new` and `header` make one: a `HeaderError` for the first that cannot be written as one
 * header. A package makes every request this way and writes none as a value of its own, so that no
 * header a caller's text is in goes unread.
 */
export declare function httpRequest({ method, url, headers, body, mostBytes, }: RequestParts): HttpRequest;
/**
 * `request` with the header `name`, in any case of ASCII, set to `value` alone, after the headers it
 * keeps, as the Rust crate's `Request::replacing` sets it: a `HeaderError` where it cannot be
 * written as one header, as {@link withHeader} refuses one.
 */
export declare function replacing(request: HttpRequest, name: string, value: SecretText): HttpRequest;
/**
 * The body of `request` as it is sent, a text or bytes, a `Secret` exposed: for the client that
 * sends it, and for nothing else. Either is what `fetch` takes as a body.
 */
export declare function exposedBody(request: HttpRequest): string | Uint8Array<ArrayBuffer> | undefined;
/**
 * Whether `request` may be sent again where it failed in a way that may pass: it is a `GET` or a
 * `HEAD`, which only read, or it was said to be repeatable. A `POST` may make what it asks for, and
 * sent twice it makes two.
 */
export declare function repeats(request: HttpRequest): boolean;
/** What a flow asks for after an answer: a request to send, whose answer goes to the flow, or what it found. */
export type Step<T> = {
    readonly act: 'send';
    readonly request: HttpRequest;
} | {
    readonly act: 'done';
    readonly found: T;
};
/**
 * What a sender is told beside a request, shaped as the second argument of `fetch`, so that a
 * sender built on `fetch` hands it on as it is: the `signal` that gives the request up. A sender
 * that waits, for a turn, a place or a retry, stops waiting once it is aborted, and throws its
 * reason.
 */
export interface Sending {
    readonly signal?: AbortSignal;
}
/**
 * What the caller sends a request with: its own client, which answers with what came back, or
 * throws where nothing did, and gives the request up where the signal `sending` carries is aborted.
 * It sends no request that `unsendable` answers for, as `run` hands it none.
 */
export type Send = (request: HttpRequest, sending?: Sending) => HttpResponse | Promise<HttpResponse>;
/** A conversation with a service: the first request, and what follows each answer. */
export interface Flow<T> {
    /** The first request to send. Calling it again starts the conversation over. */
    start(): HttpRequest;
    /**
     * What follows `response`, the answer to the last request the flow asked for.
     *
     * @throws as the flow says: where the service refuses, or answers what the flow cannot read
     */
    answer(response: HttpResponse): Step<T>;
}
/**
 * What `flow` finds, each request it asks for sent by `send` with `sending`, which gives the
 * conversation up once its signal is aborted: no request is sent after that.
 *
 * @throws as the flow fails, or as `send` does; a `HeaderError` where a request it asks for has a
 *     header that cannot be written as one header, which is not sent; and the signal's reason where
 *     it is aborted before a request is sent
 */
export declare function run<T>(flow: Flow<T>, send: Send, sending?: Sending): Promise<T>;
