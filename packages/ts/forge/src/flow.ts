// The flows that read or make one item, or ask the forge to do one thing, each a `Flow` of the
// http package: it asks for its request to be sent, reads the answer, and sends nothing itself.

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    run,
} from '@nightworksio/lunarlight-http';

import { checked, checkedBody, saidIn, written } from './answer.ts';
import { Dating } from './dated.ts';
import { ForgeError } from './error.ts';
import type { Forge } from './forge.ts';

/** What reads the item a forge answered with, nothing where the answer is not one asked for. */
export type Reader<T> = (forge: Forge, body: string) => T | undefined;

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
        return { act: 'done', found: this.found(response) };
    }

    /**
     * The item `response` holds, or nothing where the forge has none, or shows none to the token:
     * one answer is all a read takes, which a flow that reads an item among its steps takes alone.
     *
     * @internal
     */
    found(response: HttpResponse): T | undefined {
        if (response.status === 404) {
            return undefined;
        }
        return this.#read(this.#forge, checked(this.#forge, response));
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<T | undefined> {
        return run(this, send);
    }

    /** The same read, keeping the `Date` of the answer the item came in beside it. */
    dated(): Dating<T> {
        return new Dating(this);
    }
}

/** The flow that makes one item, and reads it as it was made. */
export class Create<T> implements Flow<T> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;
    readonly #read: Reader<T>;
    readonly #compared: boolean;

    /**
     * The flow that sends `request` and reads what was made by `read`; where it is `compared`, a
     * write the forge compares with what the branch holds, whose conflicts it tells by its own
     * statuses.
     *
     * @internal
     */
    constructor(forge: Forge, request: HttpRequest, read: Reader<T>, compared = false) {
        this.#forge = forge;
        this.#request = request;
        this.#read = read;
        this.#compared = compared;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} where the forge refuses, as it does a repository the token may not write
     *   to with `404` or `403` and a pull request whose branch has one open with `422`, or answers
     *   what is too long or not what it made. A write compared with what the branch holds is
     *   refused as `conflict` or `missing` by the forge's statuses.
     */
    answer(response: HttpResponse): Step<T> {
        const body = this.#compared
            ? written(this.#forge, response)
            : checked(this.#forge, response);
        const made = this.#read(this.#forge, body);
        if (made === undefined) {
            throw new ForgeError('malformed');
        }
        return { act: 'done', found: made };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<T> {
        return run(this, send);
    }
}

/**
 * The flow that asks the forge to do something and reads only whether it did: a run or a job
 * started again, a variable written or removed.
 *
 * Its request is not said to be repeatable: a run started again twice runs twice.
 */
export class Acting implements Flow<undefined> {
    readonly #forge: Forge;
    readonly #request: HttpRequest;

    /**
     * The flow that sends `request` and reads whether the forge did what it asks.
     *
     * @internal
     */
    constructor(forge: Forge, request: HttpRequest) {
        this.#forge = forge;
        this.#request = request;
    }

    start(): HttpRequest {
        return this.#request;
    }

    /**
     * @throws {ForgeError} `missing` where what it names is not there, or the token may not see
     *   it, as each forge answers both with `404`, with what the forge said of it, where it said
     *   anything, which may tell a caller more than the status does of why; and where the forge
     *   refuses otherwise, as any answer is refused. What the forge answered beside a success is
     *   not read.
     */
    answer(response: HttpResponse): Step<undefined> {
        if (response.status === 404) {
            throw new ForgeError('missing', {
                status: response.status,
                answered: saidIn(response),
            });
        }
        checkedBody(this.#forge, response);
        return { act: 'done', found: undefined };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<undefined> {
        return run(this, send);
    }
}
