// A sender that sends no more than so many requests at once.

import type { HttpRequest, HttpResponse, Send } from '@nightworksio/lunarlight-http';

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
 * A promise cannot be given up, so a request that waits for a place waits until it has one, where
 * the Rust crate's gives its place in the queue up once it is dropped.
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

    /** What `request` came to, sent once it has a place. */
    readonly send: (request: HttpRequest) => Promise<HttpResponse> = async (
        request: HttpRequest,
    ): Promise<HttpResponse> => {
        await this.#enter();
        try {
            return await this.#send(request);
        } finally {
            this.#leave();
        }
    };

    /** Waits for a place, which is had once this settles. */
    #enter(): Promise<void> {
        if (this.#inside < this.#most) {
            this.#inside++;
            return Promise.resolve();
        }
        return new Promise((resolve) => {
            this.#waiting.push(resolve);
        });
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
