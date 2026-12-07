// A conversation with a forge, held as values: each flow asks for each request to be sent, reads
// each answer, and sends nothing itself.

import type { HttpResponse } from '@nightworksio/lunarlight-http';
import type { SecretText } from '@nightworksio/lunarlight-secret';

import { checked } from './answer.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';

/**
 * A request to send. Its headers are `SecretText`, so the token it carries is not shown where the
 * request is printed. The client reads at most `mostBytes` of the answer, and hands over an
 * `HttpResponse` without its body where the answer is longer.
 */
export interface HttpRequest {
    readonly method: 'GET' | 'POST';
    readonly url: string;
    /** Each name and value, in the order they are sent. */
    readonly headers: readonly (readonly [string, SecretText])[];
    /** The JSON sent, where the request sends any. */
    readonly body: string | undefined;
    /** The most bytes of the answer that are read. */
    readonly mostBytes: number;
}

/** The value of the header `name` of `request`, in any case of ASCII, where it is sent. */
export function headerIn(request: HttpRequest, name: string): SecretText | undefined {
    const wanted = name.replace(/[A-Z]+/g, (capitals) => capitals.toLowerCase());
    return request.headers.find(
        ([held]) => held.replace(/[A-Z]+/g, (capitals) => capitals.toLowerCase()) === wanted,
    )?.[1];
}

/**
 * Whether `request` may be sent again where nothing answered it: one that reads, and not one
 * that makes something, which a second time would make twice.
 */
export function repeats(request: HttpRequest): boolean {
    return request.method === 'GET';
}

/** What follows an answer: a request to send, whose answer goes to the flow, or what it found. */
export type Step<T> =
    | { readonly act: 'send'; readonly request: HttpRequest }
    | { readonly act: 'done'; readonly found: T };

/**
 * What the caller sends a request with: its own client, which answers with what came back, or
 * throws `ForgeError.unanswered` where nothing did.
 */
export type Send = (request: HttpRequest) => HttpResponse | Promise<HttpResponse>;

/** A conversation with a forge: the first request, and what follows each answer. */
export interface Flow<T> {
    /** The first request to send. Calling it again starts the conversation over. */
    start(): HttpRequest;
    /**
     * What follows `response`, the answer to the last request the flow asked for.
     *
     * @throws {ForgeError} where the forge refuses, or answers what cannot be read
     */
    answer(response: HttpResponse): Step<T>;
    /** What the flow finds, each request sent by `send`. */
    run(send: Send): Promise<T>;
}

/** What `flow` finds, each request it asks for sent by `send`. */
export async function run<T>(flow: Flow<T>, send: Send): Promise<T> {
    let request = flow.start();
    for (;;) {
        const step = flow.answer(await send(request));
        if (step.act === 'done') {
            return step.found;
        }
        request = step.request;
    }
}

/** What reads the item a forge answered with, nothing where the answer is not one asked for. */
type Reader<T> = (forge: Forge, body: string) => T | undefined;

/**
 * The flow that reads one item: it, or nothing where the forge has none, or shows none to the
 * token.
 */
export class Get<T> implements Flow<T | undefined> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;
    readonly #read: Reader<T>;

    /**
     * The flow that sends `request` and reads its answer by `read`, which says nothing where the
     * answer is not one of the items asked for, as GitHub answers a pull request asked for as an
     * issue.
     *
     * @internal
     */
    constructor(forge: Forge, request: HttpRequest, read: Reader<T>) {
        this.#forge = forge;
        this.#request = request;
        this.#read = read;
    }

    start(): HttpRequest {
        return this.#request;
    }

    answer(response: HttpResponse): Step<T | undefined> {
        if (response.status === 404) {
            return { act: 'done', found: undefined };
        }
        return { act: 'done', found: this.#read(this.#forge, checked(this.#forge, response)) };
    }

    run(send: Send): Promise<T | undefined> {
        return run(this, send);
    }
}

/** The flow that makes one item, and reads it as it was made. */
export class Create<T> implements Flow<T> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;
    readonly #read: Reader<T>;

    /** @internal */
    constructor(forge: Forge, request: HttpRequest, read: Reader<T>) {
        this.#forge = forge;
        this.#request = request;
        this.#read = read;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} where the forge refuses, as it does a repository the token may not write
     *   to with `404` or `403` and a pull request whose branch has one open with `422`, or answers
     *   what is too long or not what it made
     */
    answer(response: HttpResponse): Step<T> {
        const made = this.#read(this.#forge, checked(this.#forge, response));
        if (made === undefined) {
            throw new ForgeError('malformed');
        }
        return { act: 'done', found: made };
    }

    run(send: Send): Promise<T> {
        return run(this, send);
    }
}
