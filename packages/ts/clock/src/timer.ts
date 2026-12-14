// Waiting for a while, and a timer that waits no real time for a test.

import type { StoppedClock } from './clock.ts';

/**
 * What waits for a while: {@link Timer.sleep} answers once that long has passed, and not before.
 *
 * Apart from the clock, as in the Rust crate, so that a component that only reads the time is
 * handed no timer. A component that waits is handed one, so that a test waits no real time.
 */
export interface Timer {
    /** Answers once `milliseconds` have passed. A wait of none, or less, may answer at once. */
    sleep(milliseconds: number): Promise<void>;
}

/**
 * The longest wait `setTimeout` takes, the most a signed 32-bit number holds: it takes a longer one
 * as none, and answers at once.
 */
const LONGEST_TIMEOUT = 2_147_483_647;

/**
 * The host's own timer, `setTimeout`, which every runtime a package runs in has, and which takes a
 * wait of less than none as none. A wait longer than `setTimeout` takes is waited in turns of the
 * longest it takes, so it is never cut short.
 */
export const systemTimer: Timer = {
    sleep: async (milliseconds) => {
        let left = milliseconds;
        do {
            const turn = Math.min(left, LONGEST_TIMEOUT);
            await new Promise((resolve) => {
                setTimeout(resolve, turn);
            });
            left -= turn;
        } while (left > 0);
    },
};

/**
 * A timer that waits on a {@link StoppedClock}, for a test: each wait moves the clock on by as long
 * as it is, at once, and is kept in {@link StoppedTimer.waits}, so code that waits is tested at the
 * times it reads without waiting at all.
 */
export class StoppedTimer implements Timer {
    readonly #clock: StoppedClock;
    readonly #waits: number[] = [];

    /** A timer that moves `clock` by each wait. */
    constructor(clock: StoppedClock) {
        this.#clock = clock;
    }

    sleep(milliseconds: number): Promise<void> {
        this.#waits.push(milliseconds);
        this.#clock.advance(Math.max(milliseconds, 0));
        return Promise.resolve();
    }

    /** Each wait it was asked for, in the order it was asked, as it was asked. */
    waits(): number[] {
        return [...this.#waits];
    }
}
