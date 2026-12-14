// A sender that sends no more than so many requests at once.

import type { HttpRequest, HttpResponse, Send, Sending } from '@nightworksio/lunarlight-http';

/**
 * Any sender, sending at most so many requests at once, the rest waiting their turn in the order
 * they came. Its {@link AtOnce.send} is a sender itself.
 *
 * A `Rate` says how often a request may start, and this how many may be under way: a service that
 * answers slowly is asked no more of at once for being slow, and a run that fans out over a list
 * holds as many connections as it was allowed and no more. A request holds its place from when it
 * is sent until it is answered or fails, and a place that is given back is handed to the first that
 * waits, so a newcomer goes ahead of nobody. Nothing here reads the time, so it needs neither a
 * clock nor a timer.
 *
 * A request whose signal is aborted, before it is sent or while it waits for a place, throws the
 * signal's reason and gives its place in the queue up, as the Rust crate's does once it is dropped;
 * one sent with no signal waits until it has a place.
 */
export class AtOnce {
    readonly #send: Send;
    readonly #most: number;
    #inside = 0;
    readonly #waiting: (() => void)[] = [];

    /** `send`, sending at most `most` requests at once; a `RangeError` where `most` is not a count of one or more. */
    constructor(send: Send, most: number) {
        if (!Number.isSafeInteger(most) || most < 1) {
            throw new RangeError(
                `the requests under way at once are a count of one or more, not ${most}`,
            );
        }
        this.#send = send;
        this.#most = most;
    }

    /**
     * What `request` came to, sent with `sending` once it has a place.
     *
     * @throws the reason of the signal `sending` carries where it is aborted before the request has
     *     a place; and whatever the sender throws, as it came
     */
    readonly send: (request: HttpRequest, sending?: Sending) => Promise<HttpResponse> = async (
        request: HttpRequest,
        sending?: Sending,
    ): Promise<HttpResponse> => {
        const signal = sending?.signal;
        signal?.throwIfAborted();
        await this.#enter(signal);
        try {
            return await this.#send(request, sending);
        } finally {
            this.#leave();
        }
    };

    /**
     * Waits for a place, which is had once this settles, or rejects with the reason of `signal` once
     * it is aborted, having left the queue.
     */
    async #enter(signal: AbortSignal | undefined): Promise<void> {
        if (this.#inside < this.#most) {
            this.#inside++;
            return;
        }
        // Settles with whether a place was had: a wait given up has none to give back, and throws
        // the reason of its signal below, as `throwIfAborted` gives it.
        const placed = await new Promise<boolean>((resolve) => {
            const entered = (): void => {
                signal?.removeEventListener('abort', gaveUp);
                resolve(true);
            };
            const gaveUp = (): void => {
                // Still queued: a place is handed to it by taking it off the queue first, and
                // `entered` stops this from being called before anything else happens.
                this.#waiting.splice(this.#waiting.indexOf(entered), 1);
                resolve(false);
            };
            this.#waiting.push(entered);
            // A signal is aborted once, and a place had takes this off first.
            signal?.addEventListener('abort', gaveUp);
        });
        if (!placed) {
            signal?.throwIfAborted();
        }
    }

    /** Gives a place back: to the first that waits, where one does. */
    #leave(): void {
        const next = this.#waiting.shift();
        if (next === undefined) {
            this.#inside--;
        } else {
            next();
        }
    }
}
