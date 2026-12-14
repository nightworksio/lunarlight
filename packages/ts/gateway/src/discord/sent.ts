// The frames a connection sent within Discord's rate limit, apart from the session so that a test
// holds how many it keeps to the limit, which no answer of the session shows.

import { later } from '../time.ts';
import { MOST_SENT, RATE_WINDOW } from './protocol.ts';

/**
 * When each frame a connection sent within the window was sent, oldest first, and never more of
 * them than the limit: a frame the session sends itself goes whatever the limit, as a beat Discord
 * asks for does, so only the newest are kept, however often Discord asks.
 */
export class Sent {
    #at: number[] = [];

    /** How many frames it counts. */
    get size(): number {
        return this.#at.length;
    }

    /** Counts a frame sent at `at`, after the others, forgetting the oldest where it holds the limit. */
    add(at: number): void {
        if (this.#at.length >= MOST_SENT) {
            this.#at.shift();
        }
        this.#at.push(at);
    }

    /**
     * How many milliseconds after `at` the window has room for a frame of the caller's, with
     * `reserved` frames held back for the session's own, or nothing where it has room now.
     */
    wait(at: number, reserved: number): number | undefined {
        this.#at = this.#at.filter((sent) => later(sent, RATE_WINDOW) > at);
        const over = this.#at.length + reserved - MOST_SENT;
        if (over < 0) {
            return undefined;
        }
        // The frames held back are fewer than the limit, so the frame whose leaving makes room was
        // sent, and it leaves the window after `at`, as the window holds it still.
        const [leaving] = this.#at.slice(over) as [number, ...number[]];
        return later(leaving, RATE_WINDOW) - at;
    }
}
