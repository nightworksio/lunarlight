/**
 * The current instant.
 *
 * Nothing here promises that a later call answers a later instant. A wall clock is set by its host,
 * and a host steps it back. A component that measures how long something took compares two answers
 * and treats a negative difference as none.
 */
export interface Clock {
    now(): Date;
}
/** The host's time. */
export declare const systemClock: Clock;
/**
 * A clock that stands still until it is set or moved: for a test, which has to know the time its
 * code reads. It tells the time to the millisecond, as a `Date` holds it, and each answer is a
 * `Date` of its own, so that changing one changes no other.
 */
export declare class StoppedClock implements Clock {
    #private;
    /** A clock at `at`. */
    constructor(at: Date);
    now(): Date;
    /** It tells `at` from now on, forwards or back, as a host does that sets its own clock. */
    set(at: Date): void;
    /** It tells the time `milliseconds` later, or earlier where that is below zero. */
    advance(milliseconds: number): void;
}
