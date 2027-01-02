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
    readonly #inside = new Set<Place>();
    readonly #waiting: Place[] = [];

    /** A gate that lets `most` through at once; a `RangeError` where `most` is not a count of one or more. */
    constructor(most: number) {
        if (!Number.isSafeInteger(most) || most < 1) {
            throw new RangeError(`the room at a gate is a count of one or more, not ${most}`);
        }
        this.#most = most;
    }

    /** How many are inside. */
    get inside(): number {
        return this.#inside.size;
    }

    /** How many wait. */
    get waiting(): number {
        return this.#waiting.length;
    }

    /**
     * Waits for room, and holds it until the {@link Inside} this settles with leaves.
     *
     * Across the requests of a Worker, room whose request the runtime cut is given to the next: what
     * waits waits for a promise of each that is inside, which the runtime rejects then.
     *
     * @throws the reason of `signal` where it is aborted before there is room, having given its
     *     place in the queue up, as the Rust crate's does once it is dropped; one with no signal
     *     waits until it has room
     */
    async enter(signal?: AbortSignal): Promise<Inside> {
        signal?.throwIfAborted();
        const place = new Place();
        if (this.#inside.size < this.#most) {
            this.#inside.add(place);
        } else {
            this.#waiting.push(place);
            await this.#placed(place, signal);
        }
        return new Inside(() => {
            this.#leave(place);
        });
    }

    /** Waits until `place` is inside, or throws the reason of `signal`, out of the queue. */
    async #placed(place: Place, signal: AbortSignal | undefined): Promise<void> {
        const gaveUp = (): void => {
            // Room is handed over by taking a place off the queue, so one that is off it has room.
            const at = this.#waiting.indexOf(place);
            if (at >= 0) {
                this.#waiting.splice(at, 1);
                place.enter();
            }
        };
        signal?.addEventListener('abort', gaveUp);
        while (this.#waiting.includes(place)) {
            // A Worker ends a request that waits for a promise of its own alone, which only another
            // is to settle, as one that hangs. One made by the other it waits for.
            const ends = [...this.#inside].map((other) =>
                other.left.catch(() => {
                    this.#leave(other);
                }),
            );
            await Promise.race([place.entered, ...ends]);
        }
        signal?.removeEventListener('abort', gaveUp);
        if (!this.#inside.has(place)) {
            signal?.throwIfAborted();
        }
    }

    /** Gives the room of `place` back, where it has any: to the first that waits, where one does. */
    #leave(place: Place): void {
        if (!this.#inside.delete(place)) {
            return;
        }
        const next = this.#waiting.shift();
        if (next !== undefined) {
            this.#inside.add(next);
        }
        // Each that waits waits for it, and looks again whether it is the one that is inside.
        place.leave();
    }
}

/** A place at a {@link Gate}, each promise of it made by the request that asked for it. */
class Place {
    /** Settles once its room is given back. */
    readonly left: Promise<void>;
    /** Settles once it is off the queue. */
    readonly entered: Promise<void>;
    /** Says its room is given back. */
    leave!: () => void;
    /** Says it is off the queue. */
    enter!: () => void;

    constructor() {
        this.left = new Promise((resolve) => {
            this.leave = resolve;
        });
        this.entered = new Promise((resolve) => {
            this.enter = resolve;
        });
    }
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
