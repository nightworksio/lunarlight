/**
 * The longest wait, in milliseconds: 2^53 − 1, some 285,000 years, the most a number holds
 * exactly, so that every language works a wait out alike.
 */
export declare const MOST_WAIT: number;
/** The most failures in a row a wait is asked for: what 32 bits hold, as in Rust. */
export declare const MOST_FAILURES = 4294967295;
/**
 * The share of `whole` milliseconds that `drawn` is of 65,536, rounded down: from nothing for a
 * draw of 0 to just short of all of it for one of 65,535.
 */
export declare function share(whole: number, drawn: number): number;
/**
 * How long to wait before trying again: {@link Backoff.first} after the first failure, doubled
 * after each failure in a row, up to {@link Backoff.longest}, in milliseconds.
 *
 * A success starts the waits from the first again, so a client that was served for an hour and
 * failed waits as little as one that never failed. One that keeps failing asks less and less often.
 *
 * With {@link Backoff.jitter}, each wait falls between half of it and all of it, so clients that
 * failed together do not all try again at once. Where it falls is worked out in whole milliseconds
 * from a draw of 16 bits, so every language waits alike for the same draw:
 *
 * ```text
 * wait  = first × 2^failures, held to longest, in whole milliseconds
 * half  = wait ÷ 2, rounded down
 * moved = half + half × draw ÷ 65,536, rounded down
 * ```
 *
 * Where no draw can be made, the wait is not moved.
 */
export declare class Backoff {
    /**
     * A second at first, a minute at most, jittered: a client that lost its connection is back
     * within a second, and a service that is down is asked once a minute by each client, spread
     * across the minute.
     */
    static readonly STANDARD: Backoff;
    /** The wait after the first failure, in milliseconds. */
    readonly first: number;
    /** The longest wait, in milliseconds. One shorter than the first is taken as the first. */
    readonly longest: number;
    /** Whether each wait falls between half of it and all of it. */
    readonly jitter: boolean;
    /**
     * Waits from `first` to `longest`, jittered only where `jitter` asks for it: a wait that is
     * moved is one the caller chose to move, so one that names no jitter is taken as it was worked
     * out, in every language alike.
     *
     * A `RangeError` where `first` or `longest` is not a whole number from 0 to {@link MOST_WAIT}.
     */
    constructor(first: number, longest: number, jitter?: boolean);
    /**
     * The wait, in milliseconds, after `failures` failures in a row, less one: 0 for the first,
     * moved by `drawn` as the rule above works it out.
     */
    wait(failures: number, drawn?: number): number;
}
/**
 * How far, as a share of it, a wait is moved at random, shorter or longer: a tenth moves a wait of
 * a second to anywhere from 900 to 1,100 milliseconds.
 *
 * Many clients that failed at the same moment, because the service they share went down, would
 * otherwise all ask again at the same moment, and again after the same doubled wait, each time all
 * at once. Moved apart at random, they reach the service spread out as it comes back.
 *
 * It is for a wait the client chose. One the service named, in `Retry-After` or anywhere else, is
 * best waited as it is: shorter would ask before the service said to, and the service has already
 * spread its clients as it chose.
 *
 * The move is worked out in whole milliseconds from a draw of 16 bits, so every language moves a
 * wait alike for the same draw:
 *
 * ```text
 * spread = wait × percent ÷ 100, rounded down
 * moved  = wait − spread + (2 × spread × draw) ÷ 65,536, rounded down
 * ```
 *
 * The moved wait is at least `wait − spread` and less than `wait + spread`, and on average `wait`.
 */
export declare class Jitter {
    #private;
    /**
     * A tenth of the wait either way: enough to spread clients that failed together, and too
     * little to change how long a run waits in all.
     */
    static readonly TENTH: Jitter;
    private constructor();
    /**
     * `percent` of the wait either way, where that is a whole number from none to all of it: a
     * wait is never moved to below nothing. Nothing otherwise.
     */
    static percent(percent: number): Jitter | undefined;
    /** The share of the wait it moves it by, in percent. */
    get(): number;
    /** `wait` milliseconds, moved as `drawn` says, and held to {@link MOST_WAIT}. */
    spread(wait: number, drawn: number): number;
}
/** `wait`, where it is a whole number of milliseconds from 0 to {@link MOST_WAIT}. */
export declare function checked(wait: number, what: string): number;
/** `drawn`, where it is a whole number from 0 to 65,535. */
export declare function checkedDraw(drawn: number): void;
