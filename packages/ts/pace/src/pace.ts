// A sender whose requests keep a rate and a budget.

import type { Rate } from '@nightworksio/lunarlight-backoff';
import { byteLength } from '@nightworksio/lunarlight-bytes';
import type { Clock, Timer } from '@nightworksio/lunarlight-clock';
import {
    HttpError,
    type HttpRequest,
    type HttpResponse,
    type Send,
    type Sending,
    unsendable,
} from '@nightworksio/lunarlight-http';

import { Budget, type Spent } from './budget.ts';
import { waited } from './sent.ts';

/** How many bytes `body` is, a text's counted in UTF-8: none, where there is no body. */
function bytesOf(body: HttpResponse['body']): number {
    if (body === null) {
        return 0;
    }
    return typeof body === 'string' ? byteLength(body) : body.length;
}

/**
 * Any sender, sending no faster than a `Rate` and no more than a {@link Budget}. Its
 * {@link Pace.send} is a sender itself, so whatever takes one takes it, and it takes any, a
 * {@link Retrying}'s, an {@link AtOnce}'s and a {@link Breaking}'s among them. The time is read
 * through a `Clock` and waited through a `Timer`, so it runs wherever the application has those two,
 * and a test drives it on a stopped clock without waiting.
 *
 * A request past the budget is not sent. It is an `HttpError` of kind `refused`, whose reason names
 * the limit and nothing of the request; {@link Pace.spent} says which limit, as a {@link Spent}. A
 * request whose headers cannot be written, or that carries a secret bound to other hosts than its
 * URL's, as the http package's `unsendable` names each, is refused as every sender refuses it,
 * before it takes a turn or counts against the budget.
 *
 * Requests take their turns in the order they came: each is given its turn when it is sent, and
 * waits for it. One whose signal is aborted, before it is sent or while it waits, throws the
 * signal's reason and is not counted as sent; its turn is given back where no request has taken one
 * after it, and otherwise left empty, so the rate is never passed. It never went out, and spends
 * nothing a service could have seen; one that went out and was never answered may have been acted
 * on, and is counted. The budget is the pace's own, and it is spent for as long as the pace lives:
 * one pace is one run. A run that is to be polite to each host apart keeps a pace per host, each
 * around a pace that holds the run's budget and no rate, so the budget is spent across all of them.
 */
export class Pace {
    readonly #send: Send;
    readonly #clock: Clock;
    readonly #timer: Timer;
    readonly #rate: Rate;
    readonly #budget: Budget;
    /** The clock's last answer, in milliseconds since 1970, which the next is measured from. */
    #seen: number | undefined;
    /**
     * How much time has passed since the first request, counted forward only. A wall clock is set by
     * its host, and a host steps it back: a step back counts as no time, so it cannot hold a run up
     * for as long as the step was.
     */
    #passed = 0;
    /**
     * When, on that count, the next request's turn is if the bucket held one request. The bucket's
     * level is how far this is ahead of what has passed: written as a time, it needs no refilling.
     */
    #due = 0;
    #sent = 0;
    #read = 0;

    /** `send`, held to `rate` and `budget`, reading the time from `clock` and waiting through `timer`. */
    constructor(
        send: Send,
        clock: Clock,
        timer: Timer,
        rate: Rate,
        budget: Budget = Budget.UNLIMITED,
    ) {
        this.#send = send;
        this.#clock = clock;
        this.#timer = timer;
        this.#rate = rate;
        this.#budget = budget;
    }

    /** How many requests were let through, answered or not. */
    sent(): number {
        return this.#sent;
    }

    /** How many bytes of answers' bodies were read. */
    read(): number {
        return this.#read;
    }

    /** The limit of the budget that is reached, if one is: the next request is refused for it. */
    spent(): Spent | undefined {
        return this.#budget.spent(this.#sent, this.#read);
    }

    /**
     * What `request` came to, sent with `sending` once its turn comes.
     *
     * @throws {HttpError} of kind `refused` where the budget is spent, or where the request carries
     *     a secret bound to other hosts than its URL's; a `HeaderError` where a header cannot be
     *     written; the reason of the signal `sending` carries where it is aborted before
     *     the request is sent; and whatever the sender throws, as it came
     */
    readonly send: (request: HttpRequest, sending?: Sending) => Promise<HttpResponse> = async (
        request: HttpRequest,
        sending?: Sending,
    ): Promise<HttpResponse> => {
        const fault = unsendable(request);
        if (fault !== undefined) {
            throw fault;
        }
        const signal = sending?.signal;
        signal?.throwIfAborted();
        const spent = this.spent();
        if (spent !== undefined) {
            throw new HttpError('refused', request.url, spent.message);
        }
        this.#sent++;
        const [wait, due] = this.#turn(this.#clock.now().getTime());
        if (wait > 0) {
            try {
                await waited(this.#timer, wait, signal);
            } catch (error) {
                this.#sent--;
                if (this.#due === due) {
                    this.#due = due - this.#rate.every;
                }
                throw error;
            }
        }
        const response = await this.#send(request, sending);
        this.#read += bytesOf(response.body);
        return response;
    };

    /**
     * Gives a request sent at `now` its turn, and says how long it waits for it, in milliseconds, and
     * when the next turn is once it has taken this one.
     */
    #turn(now: number): readonly [wait: number, due: number] {
        this.#passed += this.#seen === undefined ? 0 : Math.max(now - this.#seen, 0);
        this.#seen = now;
        // The turn it would have if the bucket held one request: the next free one, or now where the
        // bucket filled up while nobody asked. A fuller bucket lets it go ahead of that by what it
        // holds more.
        const turn = Math.max(this.#due, this.#passed);
        const { every, burst } = this.#rate;
        this.#due = turn + every;
        // A burst of none is taken as one, as the rate says.
        return [Math.max(turn - every * (Math.max(burst, 1) - 1) - this.#passed, 0), this.#due];
    }
}
