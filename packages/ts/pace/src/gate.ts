// A gate that lets so many through at once, the rest waiting their turn in the order they came.

/**
 * A gate that lets so many through at once, the rest waiting their turn in the order they came:
 * with room for one, a lock held across an `await`.
 *
 * A place that is given back is handed to the first that waits, so a newcomer goes ahead of nobody.
 * Nothing here reads the time, so it needs neither a clock nor a timer. It is what `AtOnce`
 * holds, and public, so that work other than a request takes its turns through this one rather than
 * writing another.
 *
 * ```ts
 * const gate = new Gate(1);
 * const inside = await gate.enter();
 * // What enters next waits until `inside` leaves.
 * inside.leave();
 * const again = await gate.enter();
 * again.leave();
 * ```
 */
export class Gate {
    readonly #most: number;
    #inside = 0;
    readonly #waiting: (() => void)[] = [];

    /** A gate that lets `most` through at once; a `RangeError` where `most` is not a count of one or more. */
    constructor(most: number) {
        if (!Number.isSafeInteger(most) || most < 1) {
            throw new RangeError(`the room at a gate is a count of one or more, not ${most}`);
        }
        this.#most = most;
    }

    /** How many are inside. */
    get inside(): number {
        return this.#inside;
    }

    /** How many wait. */
    get waiting(): number {
        return this.#waiting.length;
    }

    /**
     * Waits for room, and holds it until the {@link Inside} this settles with leaves.
     *
     * @throws the reason of `signal` where it is aborted before there is room, having given its
     *     place in the queue up, as the Rust crate's does once it is dropped; one with no signal
     *     waits until it has room
     */
    async enter(signal?: AbortSignal): Promise<Inside> {
        signal?.throwIfAborted();
        if (this.#inside < this.#most) {
            this.#inside++;
            return new Inside(this.#leave);
        }
        // Settles with whether room was had: a wait given up has none to give back, and throws the
        // reason of its signal below, as `throwIfAborted` gives it.
        const placed = await new Promise<boolean>((resolve) => {
            const entered = (): void => {
                signal?.removeEventListener('abort', gaveUp);
                resolve(true);
            };
            const gaveUp = (): void => {
                // Still queued: room is handed to it by taking it off the queue first, and
                // `entered` stops this from being called before anything else happens.
                this.#waiting.splice(this.#waiting.indexOf(entered), 1);
                resolve(false);
            };
            this.#waiting.push(entered);
            // A signal is aborted once, and room had takes this off first.
            signal?.addEventListener('abort', gaveUp);
        });
        if (!placed) {
            signal?.throwIfAborted();
        }
        return new Inside(this.#leave);
    }

    /** Gives room back: to the first that waits, where one does. */
    readonly #leave = (): void => {
        const next = this.#waiting.shift();
        if (next === undefined) {
            this.#inside--;
        } else {
            next();
        }
    };
}

/** Room held at a {@link Gate}, given back once it leaves. */
export class Inside {
    #leave: (() => void) | undefined;

    /** Room that `leave` gives back. */
    constructor(leave: () => void) {
        this.#leave = leave;
    }

    /** Gives the room back. Leaving again gives nothing more back. */
    leave(): void {
        const leave = this.#leave;
        this.#leave = undefined;
        leave?.();
    }
}
