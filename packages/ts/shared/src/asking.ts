// Work that is under way once at a time, and shared by whoever asks for it meanwhile.

/** Work under way, and whether it came to its end. */
interface Under<T> {
    readonly promise: Promise<T>;
    ended: boolean;
}

/**
 * Work that is under way once at a time, and shared by whoever asks for it meanwhile.
 *
 * In a Worker each who asks may be a request of its own. One may wait for the promise another made,
 * and the runtime rejects that promise where the request that made it is cut before the work came
 * to its end: nothing else of that request runs, what would have cleared the work away among it. So
 * whoever waits clears it away, and asks anew.
 */
export class Asking<T> {
    #under: Under<T> | undefined;

    /** Whether the work is under way. */
    get under(): boolean {
        return this.#under !== undefined;
    }

    /** Begins `work`, and answers what it comes to. None is under way as this is called. */
    async begin(work: () => Promise<T>): Promise<T> {
        const under: Under<T> = {
            ended: false,
            promise: work().finally(() => {
                under.ended = true;
                this.#under = undefined;
            }),
        };
        this.#under = under;
        return under.promise;
    }

    /**
     * What the work under way comes to, or nothing where none is, or where it will never come to
     * its end.
     *
     * @throws what the work threw
     */
    async ended(): Promise<{ readonly value: T } | undefined> {
        const under = this.#under;
        if (under === undefined) {
            return undefined;
        }
        try {
            return { value: await under.promise };
        } catch (error) {
            if (under.ended) {
                throw error;
            }
            // Another that waited may have asked anew already.
            if (this.#under === under) {
                this.#under = undefined;
            }
            return undefined;
        }
    }
}
