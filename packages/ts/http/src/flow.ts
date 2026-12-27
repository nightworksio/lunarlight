// A conversation with a service as values: each request it needs sent, and what it makes of each
// answer.
//
// A package that talks to a service in more than one request, following a page to the next or a
// challenge to a token, writes the conversation as a `Flow` and sends nothing itself. So the same
// code runs on any client and in any runtime, a recorded one included: `run` sends each request
// through the caller's function, and a caller that sends in its own way calls `start` and then
// `answer` with each response until it is done.

import { byteLength, lower, numbered } from '@nightworksio/lunarlight-bytes';
import {
    type Carried,
    Secret,
    type SecretText,
    inspectedAs,
} from '@nightworksio/lunarlight-secret';

import { unsendable, unwritableText } from './header.ts';
import type { HttpResponse } from './response.ts';
import { shownHeader } from './withheld.ts';

/**
 * The most bytes of a response's body a request reads where nothing says otherwise: 32 MiB, more
 * than any API answers and little enough to hold.
 */
export const MOST_RESPONSE: number = 32 << 20;

/** What a request sends: a text, bytes, or a text that is a secret whole. */
type Sent = string | Uint8Array<ArrayBuffer> | Secret;

/** What a request is made of. */
export interface RequestParts {
    /** What it does to the resource, in upper case: `GET`, `POST`. */
    readonly method: string;
    /** The absolute URL, with each secret in it held as one. */
    readonly url: SecretText;
    /** Each header, in the order it is sent; none where left out. */
    readonly headers?: Iterable<readonly [string, SecretText]> | undefined;
    /** The body, where the request sends one. */
    readonly body?: Sent | undefined;
    /** The most bytes of the answer's body that are read; {@link MOST_RESPONSE} where left out. */
    readonly mostBytes?: number | undefined;
    /** Whether it may be sent again though its method is not `GET` or `HEAD`; not where left out. */
    readonly repeatable?: boolean | undefined;
    /** The bound secrets it is held to beside those it holds; none where left out. */
    readonly carries?: readonly Carried[] | undefined;
}

/**
 * What {@link HttpRequest.with} changes of a request: any part but its headers, which are given
 * through {@link withHeader} and {@link replacing}, so that each is held to the header rule.
 */
export type RequestChanges = Partial<Omit<RequestParts, 'headers'>>;

/**
 * One request, as a value: nothing here sends it, so the caller hands it to its own client and the
 * answer back to the flow that asked for it. Its body is a text, or bytes where it is no text, as
 * the Rust crate's body is bytes; one that carries a credential, as a form with a client's secret
 * does, is a `Secret`: the client reads it through {@link exposedBody}. The client reads at most
 * `mostBytes` of the answer, and hands over an `HttpResponse` without its body where the answer is
 * longer.
 *
 * Its string, its JSON and what Node's inspector prints show its URL without its credentials, as
 * `SecretText.withoutCredentials` does, so a `?token=` given as plain text is not shown either, its
 * headers with their credentials withheld and its body by its length. It keeps them in private
 * fields, so a spread, a `structuredClone` and whatever walks its properties find none of it:
 * {@link HttpRequest.with} is how one is changed.
 */
export class HttpRequest {
    readonly #method: string;
    readonly #url: SecretText;
    readonly #headers: readonly (readonly [string, SecretText])[];
    readonly #body: Sent | undefined;
    readonly #mostBytes: number;
    readonly #repeatable: boolean;
    readonly #carries: readonly Carried[];

    /**
     * The request of `parts`, with `changes` in place of what they name. Its headers are taken as
     * they are given, one that cannot be written among them, which {@link unsendable} then names:
     * {@link httpRequest} refuses it as the request is made.
     */
    constructor(parts: RequestParts, changes: RequestChanges = {}) {
        this.#method = changes.method ?? parts.method;
        this.#url = changes.url ?? parts.url;
        this.#headers = [...(parts.headers ?? [])];
        // A body is taken away by naming none.
        this.#body = 'body' in changes ? changes.body : parts.body;
        this.#mostBytes = changes.mostBytes ?? parts.mostBytes ?? MOST_RESPONSE;
        this.#repeatable = changes.repeatable ?? parts.repeatable ?? false;
        this.#carries = changes.carries ?? parts.carries ?? [];
    }

    /** What it does to the resource, in upper case: `GET`, `POST`. */
    get method(): string {
        return this.#method;
    }

    /**
     * The absolute URL, with each secret in it held as one, as the Rust crate holds it. The client
     * reads it through `expose`.
     */
    get url(): SecretText {
        return this.#url;
    }

    /** Each name and value, in the order they are sent. */
    get headers(): readonly (readonly [string, SecretText])[] {
        return this.#headers;
    }

    /**
     * The body, where the request sends one: a text, bytes where it is no text, such as a sealed
     * push message, or a `Secret` where it carries a credential.
     */
    get body(): Sent | undefined {
        return this.#body;
    }

    /**
     * The most bytes of the answer's body that are read, {@link MOST_RESPONSE} where nothing says
     * otherwise.
     */
    get mostBytes(): number {
        return this.#mostBytes;
    }

    /**
     * Whether sending it again changes nothing that sending it once did not, though its method is
     * not `GET` or `HEAD`: only the caller can say so.
     */
    get repeatable(): boolean {
        return this.#repeatable;
    }

    /**
     * The bound secrets the request is held to beside those its URL, its headers and a body that is
     * a secret hold, each by its name and its hosts alone: those written into a body sealed from a
     * text (`sealedFrom`), whose values are in the body alone, and those of a request this
     * one was redirected from, which whatever follows the redirect puts here, so a secret holds
     * every request its own led to.
     */
    get carries(): readonly Carried[] {
        return this.#carries;
    }

    /** The same request with `changes` in place of what they name. */
    with(changes: RequestChanges): HttpRequest {
        return new HttpRequest(this, changes);
    }

    /** Its method and its URL, without the URL's credentials. */
    toString(): string {
        return `${this.method} ${this.url.withoutCredentials()}`;
    }

    /**
     * What it is, its URL without its credentials, its headers with each credential in them
     * withheld, its body by its length, and each bound secret written into its body by its name and
     * its hosts.
     */
    toJSON(): object {
        return {
            method: this.method,
            url: this.url.withoutCredentials(),
            headers: this.headers.map(([name, value]) => [name, shownHeader(name, value)]),
            body: this.#length(),
            mostBytes: this.mostBytes,
            repeatable: this.repeatable,
            carries: this.carries.map(({ name, bound }) => ({
                name: name ?? null,
                hosts: bound.hosts().map(String),
            })),
        };
    }

    /** The length of its body in bytes, in words. */
    #length(): string {
        const sent = exposedBody(this) ?? '';
        const length = typeof sent === 'string' ? byteLength(sent) : sent.length;
        return numbered(length, 'byte', 'bytes');
    }
}

inspectedAs(HttpRequest, 'HttpRequest', (request) => request.toJSON());

/**
 * The value of the header `name` of `request`, in any case of ASCII, where it is sent: the first
 * where it is sent more than once.
 */
export function headerIn(request: HttpRequest, name: string): SecretText | undefined {
    const wanted = lower(name);
    return request.headers.find(([held]) => lower(held) === wanted)?.[1];
}

/**
 * `request` with the header `name` added after the headers it carries, as the Rust crate's
 * `Request::header` adds it: a `HeaderError` where it cannot be written as one header, as
 * {@link unwritable} says: a name that is no token, or a value that is no field-value.
 */
export function withHeader(request: HttpRequest, name: string, value: SecretText): HttpRequest {
    refuse(name, value);
    return headed(request, [...request.headers, [name, value]]);
}

/**
 * `request` with each of `headers` added after the headers it carries, in their order, each as
 * {@link withHeader} adds one: a `HeaderError` for the first that cannot be written as one header.
 * A package that makes a request gives it every header this way, or one at a time, and never
 * writes one into its headers itself, so that no header a caller's text is in goes unread.
 */
export function withHeaders(
    request: HttpRequest,
    headers: Iterable<readonly [string, SecretText]>,
): HttpRequest {
    let given = request;
    for (const [name, value] of headers) {
        given = withHeader(given, name, value);
    }
    return given;
}

/**
 * The request `parts` make, its headers given as {@link withHeaders} gives them, as the Rust crate's
 * `Request::new` and `header` make one: a `HeaderError` for the first that cannot be written as one
 * header. A package makes every request this way and writes none as a value of its own, so that no
 * header a caller's text is in goes unread.
 */
export function httpRequest(parts: RequestParts): HttpRequest {
    return withHeaders(headed(parts, []), parts.headers ?? []);
}

/**
 * `request` with the header `name`, in any case of ASCII, set to `value` alone, after the headers it
 * keeps, as the Rust crate's `Request::replacing` sets it: a `HeaderError` where it cannot be
 * written as one header, as {@link withHeader} refuses one.
 */
export function replacing(request: HttpRequest, name: string, value: SecretText): HttpRequest {
    refuse(name, value);
    const wanted = lower(name);
    const kept = request.headers.filter(([held]) => lower(held) !== wanted);
    return headed(request, [...kept, [name, value]]);
}

/**
 * The body of `request` as it is sent, a text or bytes, a `Secret` exposed: for the client that
 * sends it, and for nothing else. Either is what `fetch` takes as a body.
 */
export function exposedBody(request: HttpRequest): string | Uint8Array<ArrayBuffer> | undefined {
    const { body } = request;
    return body instanceof Secret ? body.expose() : body;
}

/**
 * Whether `request` may be sent again where it failed in a way that may pass: it is a `GET` or a
 * `HEAD`, which only read, or it was said to be repeatable. A `POST` may make what it asks for, and
 * sent twice it makes two.
 */
export function repeats(request: HttpRequest): boolean {
    return request.method === 'GET' || request.method === 'HEAD' || request.repeatable;
}

/** What a flow asks for after an answer: a request to send, whose answer goes to the flow, or what it found. */
export type Step<T> =
    | { readonly act: 'send'; readonly request: HttpRequest }
    | { readonly act: 'done'; readonly found: T };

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
 * It sends no request that `unsendable` answers for, one with a header that cannot be written or
 * a secret bound to other hosts than its URL's, as `run` hands it none.
 */
export type Send = (
    request: HttpRequest,
    sending?: Sending,
) => HttpResponse | Promise<HttpResponse>;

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
 *     header that cannot be written as one header, and an `HttpError` of kind `refused` where it
 *     carries a secret bound to other hosts than its URL's, neither of which is sent; and the
 *     signal's reason where it is aborted before a request is sent
 */
export async function run<T>(flow: Flow<T>, send: Send, sending?: Sending): Promise<T> {
    let request = flow.start();
    for (;;) {
        const fault = unsendable(request);
        if (fault !== undefined) {
            throw fault;
        }
        sending?.signal?.throwIfAborted();
        const step = flow.answer(await send(request, sending));
        if (step.act === 'done') {
            return step.found;
        }
        request = step.request;
    }
}

/** The request of `parts` with `headers` in place of theirs. */
function headed(
    parts: RequestParts,
    headers: readonly (readonly [string, SecretText])[],
): HttpRequest {
    const { method, url, body, mostBytes, repeatable, carries } = parts;
    return new HttpRequest({ method, url, headers }, { body, mostBytes, repeatable, carries });
}

/** Nothing where the header `name: value` can be written as one header; its fault thrown where not. */
function refuse(name: string, value: SecretText): void {
    const fault = unwritableText(name, value);
    if (fault !== undefined) {
        throw fault;
    }
}
