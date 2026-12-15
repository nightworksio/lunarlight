// A read that keeps the `Date` its answer was written at beside the item, for a caller that holds
// a lease by the forge's own clock.

import {
    type Flow,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Step,
    headerOf,
    httpDate,
    run,
} from '@nightworksio/lunarlight-http';

import type { Get } from './flow.ts';
import { Moment } from './moment.ts';

/** An item read, and when the forge wrote the answer it came in, as that answer's `Date` names it. */
export class Dated<T> {
    /** The item. */
    readonly item: T;
    readonly #date: Moment | undefined;

    /** @internal */
    constructor(item: T, date: Moment | undefined) {
        this.item = item;
        this.#date = date;
    }

    /**
     * When the forge wrote the answer, by its own clock, as the answer's `Date` names it, where it
     * names one that is read as RFC 9110 writes one: a caller that holds a lease by an item's time,
     * as a variable written as a lock is, measures it against this and not its own clock, which may
     * drift from the forge's.
     */
    date(): Moment | undefined {
        return this.#date;
    }
}

/**
 * The flow of a read that keeps its answer's `Date`, as `Get.dated` makes it: the item with when the
 * forge wrote it, or nothing where the forge has none, or shows none to the token.
 */
export class Dating<T> implements Flow<Dated<T> | undefined> {
    readonly #get: Get<T>;

    /** @internal */
    constructor(get: Get<T>) {
        this.#get = get;
    }

    start(): HttpRequest {
        return this.#get.start();
    }

    /** @throws {ForgeError} as `Get`'s answer does */
    answer(response: HttpResponse): Step<Dated<T> | undefined> {
        const step = this.#get.answer(response);
        if (step.act === 'send' || step.found === undefined) {
            return step.act === 'send' ? step : { act: 'done', found: undefined };
        }
        return { act: 'done', found: new Dated(step.found, dateOf(response)) };
    }

    /** What the flow finds, each request sent by `send`, as `run` of the http package finds it. */
    run(send: Send): Promise<Dated<T> | undefined> {
        return run(this, send);
    }
}

/** When `response` was sent, as its `Date` names it. */
function dateOf(response: HttpResponse): Moment | undefined {
    const written = headerOf(response, 'date');
    const seconds = written === undefined ? undefined : httpDate(written);
    return seconds === undefined ? undefined : Moment.at(BigInt(seconds) * 1_000_000_000n);
}
