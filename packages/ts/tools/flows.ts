// What the tests of a flow, and of what sends one, share, as testkit's `exchange` and
// `ScriptedHttp` are for the crates: a flow driven over answers given in turn, a flow that asks for
// pages in turn, and a sender that answers as it is told, in turn.
//
// Each package's tests wrote the same loop that hands a flow each answer and keeps each request it
// asks for, and the same sender. They are here once.

import type { Flow, HttpError, HttpRequest, HttpResponse, Send, Step } from '../http/src/index.ts';
import { httpRequest } from '../http/src/index.ts';
import { SecretText } from '../secret/src/index.ts';

/** An answer of `status` whose body is `body` written as JSON. */
export function answeredJson(body: unknown, status = 200): HttpResponse {
    return { status, headers: [], body: JSON.stringify(body) };
}

/** What came of a flow driven over answers given in turn, as {@link driven} drives one. */
export interface Driven<T> {
    /** Each request the flow asked for, the first among them, in order. */
    readonly sent: HttpRequest[];
    /**
     * What it found, or what it threw, or nothing where it asked for more than it was answered.
     */
    readonly came?: { readonly found: T } | { readonly failed: unknown };
}

/**
 * `flow` driven by hand, as a client that sends in its own way drives one: started, and handed the
 * next of `answers` for each request it asks for, until it is done, it throws or the answers run
 * out.
 *
 * The answers are an iterator the flow shares, so a test of several flows over one service hands
 * each the same one, and each takes up where the one before it stopped.
 */
export function driven<T>(flow: Flow<T>, answers: Iterator<HttpResponse>): Driven<T> {
    const sent = [flow.start()];
    for (let next = answers.next(); next.done !== true; next = answers.next()) {
        let step: Step<T>;
        try {
            step = flow.answer(next.value);
        } catch (error) {
            return { sent, came: { failed: error } };
        }
        if (step.act === 'done') {
            return { sent, came: { found: step.found } };
        }
        sent.push(step.request);
    }
    return { sent };
}

/**
 * A flow that asks for each of `urls` in turn with `GET`, and finds the status each was answered
 * with: for the test of what wraps a flow, such as a session, which sees each request it asks for
 * and each answer. It never fails of itself; with no URL it asks for the empty one.
 */
export function each(...urls: string[]): Flow<number[]> {
    let found: number[] = [];
    return {
        start: () => {
            found = [];
            return get(urls[0] ?? '');
        },
        answer: (response): Step<number[]> => {
            found.push(response.status);
            const next = urls[found.length];
            return next === undefined
                ? { act: 'done', found }
                : { act: 'send', request: get(next) };
        },
    };
}

/** A `GET` of `url`, written as plain text. */
export function get(url: string): HttpRequest {
    return httpRequest({ method: 'GET', url: SecretText.of(url) });
}

/**
 * A sender that answers each request with the next of what it was told, a response, or an error it
 * throws, and refuses a request it was told nothing for: every request a test sends is one it said
 * would be sent, and {@link Scripted.finish} says every answer it told was asked for.
 */
export class Scripted {
    readonly sent: HttpRequest[] = [];
    readonly #answers: (HttpResponse | HttpError | Error)[];

    constructor(...answers: (HttpResponse | HttpError | Error)[]) {
        this.#answers = answers;
    }

    readonly send: Send = (request) => {
        this.sent.push(request);
        const next = this.#answers.shift();
        if (next === undefined) {
            return Promise.reject(
                new Error(`a request nobody told an answer for: ${request.method}`),
            );
        }
        return next instanceof Error ? Promise.reject(next) : Promise.resolve(next);
    };

    /** Throws where an answer it was told was never asked for. */
    finish(): void {
        if (this.#answers.length > 0) {
            throw new Error(`${this.#answers.length} answers were never asked for`);
        }
    }
}
