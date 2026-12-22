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
 * The host's own timer, `setTimeout`, which every runtime a package runs in has, and which takes a
 * wait of less than none as none. A wait longer than `setTimeout` takes is waited in turns of the
 * longest it takes, so it is never cut short.
 */
export declare const systemTimer: Timer;
/**
 * A timer that waits on a {@link StoppedClock}, for a test: each wait moves the clock on by as long
 * as it is, at once, and is kept in {@link StoppedTimer.waits}, so code that waits is tested at the
 * times it reads without waiting at all.
 */
export declare class StoppedTimer implements Timer {
    #private;
    /** A timer that moves `clock` by each wait. */
    constructor(clock: StoppedClock);
    sleep(milliseconds: number): Promise<void>;
    /** Each wait it was asked for, in the order it was asked, as it was asked. */
    waits(): number[];
}
