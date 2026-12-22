import { Backoff } from '../../backoff/src/index.ts';
/** How long the first retry waits by default, in milliseconds. */
export declare const FIRST_RETRY = 200;
/** How often to try, and how long to wait in between, before a failure is reported. */
export declare class Retry {
    /** How many times to try in total, the first included. */
    readonly attempts: number;
    /**
     * How long each retry waits: the first {@link FIRST_RETRY} where none is given, doubled for
     * each after it, unspread and held to the longest wait a `Backoff` counts. The waits are worked
     * out by the attempt, so they and the attempts cannot drift apart.
     */
    readonly backoff: Backoff;
    constructor(attempts?: number, backoff?: Backoff);
    /**
     * How long to wait before trying again, in milliseconds, where `attempt` is how many have been
     * made: the backoff's wait after `attempt` failures in a row, moved by `drawn` where it is
     * jittered. Nothing once the attempts are spent, when the failure is the answer, and before the
     * first has been made. A draw outside 16 bits is a `RangeError`.
     */
    again(attempt: number, drawn?: number): number | undefined;
    /**
     * How a failure that survived `attempts` reads, as {@link stillFailing} words it; nothing where
     * it gave up before its attempts were spent.
     */
    said(attempts: number): string | undefined;
}
/**
 * How a failure reads that was still there after `attempts` in all, the first among them, so every
 * surface says it the same way.
 *
 * Nothing where it was tried once: claiming persistence for something nobody tried again is an
 * overstatement in the other direction.
 */
export declare function stillFailing(attempts: number): string | undefined;
/**
 * The plural suffix for a count: nothing for one, an `s` for anything else, zero included, as
 * English has it. Here once, because a reader of "1 others" stops trusting the rest of the line.
 */
export declare function s(count: number): string;
